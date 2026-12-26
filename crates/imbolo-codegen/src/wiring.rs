//! Production du câblage à partir du manifeste.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use imbolo_manifest::{
    CodeStyle, Database, FILE_NAME, InterfaceKind, Manifest, Module, TransactionStrategy,
};

use crate::contract::{Contract, Operation};
use crate::deployment::application_name;
use crate::imports::imports;
use crate::module::{self, Input};
use crate::topology::{
    APPLICATION, IDENTITY_MODULE, Process, internal_url_variable, processes, public_url_variable,
};
use crate::{
    CodegenError, administration, certificates, client, deployment, events, navigation,
    permissions,
    project::{self, Project},
};

pub(crate) const HEADER: &str = "Fichier généré par fw, ne pas modifier.";

pub(crate) type Files = BTreeMap<PathBuf, String>;

/// Produit tous les fichiers de câblage, sans rien écrire.
///
/// # Errors
///
/// Renvoie une erreur si un module ou un contrat ne suit pas les conventions.
pub fn generate(root: &Path, manifest: &Manifest) -> Result<Files, CodegenError> {
    let mut contracts = BTreeMap::new();
    for name in manifest
        .modules()
        .values()
        .flat_map(|module| &module.depends_on)
        .chain(
            manifest
                .modules()
                .keys()
                .filter(|name| *name == IDENTITY_MODULE),
        )
    {
        if !contracts.contains_key(name) {
            contracts.insert(name.clone(), Contract::load(root, name)?);
        }
    }
    events::check(root, manifest)?;
    let mut files = Files::new();
    for (name, module) in manifest.modules() {
        if !module.resources.is_empty() {
            let path = PathBuf::from(format!("modules/{name}/src/resources.rs"));
            let style = manifest.architecture().code;
            files.insert(path, resources(root, name, module, style)?);
        }
    }
    for process in processes(manifest) {
        let generator = Generator {
            root,
            manifest,
            contracts: &contracts,
            process: &process,
        };
        generator.write(&mut files)?;
    }
    permissions::generate(root, manifest, &mut files)?;
    if manifest.has_interface(InterfaceKind::Server) {
        files.insert(navigation::PATH.into(), navigation::render(root, manifest)?);
        files.insert(project::PATH.into(), Project::read(root, manifest)?.rust());
    }
    if manifest.client().is_some() {
        client::generate(root, manifest, &mut files)?;
    }
    migrations(root, manifest, &mut files)?;
    certificates::generate(root, &processes(manifest), &mut files)?;
    deployment::generate(root, manifest, &mut files)?;
    for (path, content) in &mut files {
        if path.extension().is_some_and(|extension| extension == "rs") {
            *content = format_rust(root, content)?;
        }
    }
    Ok(files)
}

/// Assemble les ressources d'un module, créées par `fw generate resource`.
fn resources(
    root: &Path,
    module: &str,
    description: &Module,
    style: CodeStyle,
) -> Result<String, CodegenError> {
    let names = &description.resources;
    let is_documents = is_documents(description);
    let connection = if is_documents {
        "Database"
    } else {
        "DatabaseConnection"
    };
    let layout = style.layout();
    let path = |directory: &str| format!("crate::{}", directory.replace('/', "::"));
    let (http, service, storage) = (
        path(layout.http),
        path(layout.service),
        path(layout.storage),
    );
    let mut functions = String::new();
    let mut routes = String::new();
    let mut migrations = String::new();
    let emitting = names
        .iter()
        .map(|name| module::repository_emits(root, module, style, name));
    let emitting = emitting.collect::<Result<Vec<_>, _>>()?;
    for (name, emits) in names.iter().zip(&emitting) {
        let (parameter, argument, events) = if *emits {
            (", events: &Events", ", events", ", events.clone()")
        } else {
            ("", "", "")
        };
        let pages = if navigation::screen(root, module, style, name)?.is_some() {
            format!(".nest({http}::{name}_pages::PATH, {http}::{name}_pages::routes({name}))")
        } else {
            String::new()
        };
        let shared = if pages.is_empty() { "" } else { ".clone()" };
        // Une fonction par ressource : aucune ne s'allonge quand le module grandit.
        let _ = write!(
            functions,
            "\n\nfn {name}_routes(database: &{connection}{parameter}) -> Routes {{\nlet {name} = {service}::{name}::service({storage}::{name}::repository(database.clone(){events}));\nRoutes::new().nest({http}::{name}::PATH, {http}::{name}::routes({name}{shared})){pages}\n}}"
        );
        let _ = write!(routes, ".merge({name}_routes(database{argument}))");
        let _ = write!(migrations, ".chain({storage}::{name}::migrations())");
    }
    let (import, parameter) = if emitting.contains(&true) {
        ("use imbolo_data::events::Events;\n", ", events: &Events")
    } else {
        ("", "")
    };
    let data = if is_documents {
        "use imbolo_data::mongo::{Database, Migrations};"
    } else {
        "use imbolo_data::migration::Migrations;\nuse imbolo_data::sea_orm::DatabaseConnection;"
    };
    Ok(format!(
        "//! Ressources du module, listées dans `fw.toml`. {HEADER}\n\n{import}{data}\nuse imbolo_runtime::access::Routes;\n\npub fn routes(database: &{connection}{parameter}) -> Routes {{ Routes::new(){routes} }}{functions}\n\npub fn migrations() -> Migrations {{ std::iter::empty(){migrations}.collect() }}\n"
    ))
}

/// Programme qui applique les migrations de tous les modules, lancé par `fw migrate`.
fn migrations(root: &Path, manifest: &Manifest, files: &mut Files) -> Result<(), CodegenError> {
    let modules = module::with_migrations(root, manifest)?;
    if modules.is_empty() {
        return Ok(());
    }
    let mut cargo = package("migrate");
    let mut list = String::new();
    for name in &modules {
        let _ = writeln!(cargo, "{name}.workspace = true");
        let migrator = migrator(root, manifest, name)?;
        let demo = demo(root, manifest, name)?;
        let command = superuser(root, name)?;
        if !command.is_empty() {
            cargo += "imbolo-auth.workspace = true\n";
        }
        let _ = writeln!(list, "{migrator}{demo}{command},");
    }
    let _ = writeln!(cargo, "{}", data_dependency(manifest, modules.iter()));
    cargo += "tokio.workspace = true\n\n[lints]\nworkspace = true\n";
    let kind = if list.contains("Kind::") {
        "use imbolo_data::Kind;\n"
    } else {
        ""
    };
    let main = format!(
        "//! Migrations de tous les modules. {HEADER}\n\nuse std::process::ExitCode;\n\n{kind}use imbolo_data::migration::{{Migrator, cli}};\n\n#[tokio::main]\nasync fn main() -> ExitCode {{ cli::run(&[{list}]).await }}\n"
    );
    files.insert("generated/migrate/Cargo.toml".into(), cargo);
    files.insert("generated/migrate/src/main.rs".into(), main);
    Ok(())
}

/// Appel qui donne les exemples d'un module, vide s'il n'en a pas.
fn demo(root: &Path, manifest: &Manifest, module: &str) -> Result<String, CodegenError> {
    let Some(inputs) = module::demo(root, module)? else {
        return Ok(String::new());
    };
    let arguments = inputs.iter().map(|input| match input {
        Input::Events => format!("imbolo_data::events::{}", events::emitter(manifest, module)),
        _ => "database".to_owned(),
    });
    let arguments = arguments.collect::<Vec<_>>().join(", ");
    Ok(format!(
        ".with_demo(|database| Box::pin({module}::demo::create({arguments})))"
    ))
}

/// Appel qui crée un administrateur, vide si les comptes ne viennent pas de `imbolo-auth`.
fn superuser(root: &Path, module: &str) -> Result<&'static str, CodegenError> {
    if module != IDENTITY_MODULE || !module::depends_on(root, module, "imbolo-auth")? {
        return Ok("");
    }
    Ok(
        ".with_command(\"superuser\", |database, arguments| Box::pin(imbolo_auth::superuser::run(database, arguments)))",
    )
}

fn is_documents(module: &Module) -> bool {
    module
        .database
        .is_some_and(|database| !database.is_relational())
}

/// Dépendance vers `imbolo-data`, avec le pilote de MongoDB si l'un de ces modules s'en sert.
fn data_dependency<'m>(
    manifest: &Manifest,
    mut modules: impl Iterator<Item = &'m String>,
) -> &'static str {
    if modules.any(|name| is_documents(&manifest.modules()[name])) {
        "imbolo-data = { workspace = true, features = [\"mongodb\"] }"
    } else {
        "imbolo-data.workspace = true"
    }
}

/// Expression qui ouvre la base d'un module.
fn opened(root: &Path, manifest: &Manifest, module: &str) -> Result<String, CodegenError> {
    let migrator = migrator(root, manifest, module)?;
    if is_documents(&manifest.modules()[module]) {
        return Ok(format!(
            "imbolo_data::mongo::open(\"{module}\", {module}::migrations).await?"
        ));
    }
    Ok(format!("imbolo_data::open(&{migrator}).await?"))
}

/// Expression qui décrit la base et les migrations d'un module.
fn migrator(root: &Path, manifest: &Manifest, module: &str) -> Result<String, CodegenError> {
    let database = manifest.modules()[module].database;
    let kind = match database {
        Some(Database::Sqlite) => "Sqlite",
        Some(Database::Postgres) => "Postgres",
        Some(Database::Mysql) => "Mysql",
        Some(Database::Mongodb) => {
            if module::has_tasks(root, module)? {
                return Err(CodegenError::Unsupported {
                    path: FILE_NAME.into(),
                    message: format!(
                        "modules.{module}.database : les tâches demandent une base SQL"
                    ),
                });
            }
            return Ok(format!(
                "Migrator::documents(\"{module}\", {module}::migrations)"
            ));
        }
        None => {
            return Err(CodegenError::Unsupported {
                path: FILE_NAME.into(),
                message: format!("indiquer modules.{module}.database"),
            });
        }
    };
    let migrations = if module::has_migrations(root, module)? {
        format!("{module}::migrations")
    } else {
        "Vec::new".to_owned()
    };
    let events = if events::uses_events(manifest, module) {
        ".with_events()"
    } else {
        ""
    };
    let tasks = if module::has_tasks(root, module)? {
        ".with_tasks()"
    } else {
        ""
    };
    Ok(format!(
        "Migrator::new(\"{module}\", Kind::{kind}, {migrations}){events}{tasks}"
    ))
}

/// Début d'un `Cargo.toml` généré, jusqu'aux dépendances.
pub(crate) fn package(name: &str) -> String {
    format!(
        "# {HEADER}\n[package]\nname = \"{name}\"\nversion.workspace = true\nedition.workspace = true\npublish.workspace = true\n\n[dependencies]\n"
    )
}

/// Code d'un processus et ce dont il a besoin.
#[derive(Default)]
struct Modules {
    text: String,
    uses_transactions: bool,
    uses_database: bool,
    uses_mailer: bool,
}

struct Generator<'a> {
    root: &'a Path,
    manifest: &'a Manifest,
    contracts: &'a BTreeMap<String, Contract>,
    process: &'a Process,
}

impl Generator<'_> {
    fn write(&self, files: &mut Files) -> Result<(), CodegenError> {
        let package = match &self.process.service {
            Some(name) => format!("{name}-service"),
            None => "wiring".to_owned(),
        };
        let directory = Path::new("generated").join(&package);
        let source = directory.join("src");
        for name in self.process.remote_dependencies(self.manifest) {
            let content = client(&name, &self.contracts[&name]);
            files.insert(source.join(format!("{name}_client.rs")), content);
        }
        for name in self.process.exposed(self.manifest) {
            let content = server(&name, &self.contracts[&name]);
            files.insert(source.join(format!("{name}_server.rs")), content);
        }
        let main = if self.process.service.is_some() {
            "main.rs"
        } else {
            "lib.rs"
        };
        let modules = self.modules()?;
        files.insert(source.join(main), self.application(&modules)?);
        if self.has_administration() {
            let text = administration::render(self.root, self.manifest)?;
            files.insert(source.join("administration.rs"), text);
        }
        let cargo = self.cargo(&package, &modules);
        files.insert(directory.join("Cargo.toml"), cargo);
        Ok(())
    }

    /// Modules extraits que l'application principale relaie.
    fn relayed(&self) -> Vec<String> {
        if self.process.service.is_some() {
            return Vec::new();
        }
        processes(self.manifest)
            .into_iter()
            .filter_map(|process| process.service)
            .collect()
    }

    fn cargo(&self, package_name: &str, modules: &Modules) -> String {
        let remote = self.process.remote_dependencies(self.manifest);
        let exposed = self.process.exposed(self.manifest);
        let mut dependencies: BTreeSet<String> = self.process.modules.iter().cloned().collect();
        let receivers = self.process.receivers(self.manifest);
        if !(exposed.is_empty() && receivers.is_empty()) {
            dependencies.insert("axum".to_owned());
        }
        dependencies.extend(
            remote
                .iter()
                .chain(&exposed)
                .map(|name| format!("{name}-contract")),
        );
        if self.manifest.modules().contains_key(IDENTITY_MODULE) {
            dependencies.insert(format!("{IDENTITY_MODULE}-contract"));
        }
        if !remote.is_empty() {
            dependencies.insert("async-trait".to_owned());
        }
        if self.process.service.is_some() {
            dependencies.insert("tokio".to_owned());
        }
        if modules.uses_database {
            dependencies.insert("imbolo-data".to_owned());
        }
        if modules.uses_mailer {
            dependencies.insert("imbolo-mail".to_owned());
        }
        if self.has_pages() {
            dependencies.insert("interface".to_owned());
        }
        if self.has_administration() {
            dependencies.insert("imbolo-admin".to_owned());
        }
        // Un service échange toujours avec l'application, qui relaie ses URL.
        let runtime = if processes(self.manifest).len() > 1 {
            "imbolo-runtime = { workspace = true, features = [\"remote\"] }\n"
        } else {
            "imbolo-runtime.workspace = true\n"
        };
        let mut text = package(package_name);
        for name in dependencies {
            if name == "imbolo-data" {
                let line = data_dependency(self.manifest, self.process.modules.iter());
                let _ = writeln!(text, "{line}");
            } else {
                let _ = writeln!(text, "{name}.workspace = true");
            }
        }
        text + runtime + "\n[lints]\nworkspace = true\n"
    }

    fn application(&self, modules: &Modules) -> Result<String, CodegenError> {
        let remote = self.process.remote_dependencies(self.manifest);
        let exposed = self.process.exposed(self.manifest);
        let mut body = String::new();
        for name in &remote {
            let _ = writeln!(
                body,
                "let {name}_remote = Arc::new({name}_client::Client::from_env()?);"
            );
        }
        if modules.uses_transactions {
            body += "let transactions = Transactions::local();\n";
        }
        if modules.uses_mailer {
            body += "let mailer = Mailer::from_env()?;\n";
        }
        body += &modules.text;
        body += &self.guard(&remote);
        let relays = events::relays(self.manifest, self.process);
        body += &relays.subscribers;
        let mut background = relays.tasks;
        for name in &self.process.modules {
            if module::has_tasks(self.root, name)? {
                let _ = write!(background, "Box::pin({name}.tasks.run()),");
            }
        }
        let _ = writeln!(body, "let background: Vec<Task> = vec![{background}];");
        body += &self.routers(&exposed)?;

        let mut text = format!("//! Câblage des modules selon `fw.toml`. {HEADER}\n\n");
        if self.has_administration() {
            text += "mod administration;\n";
        }
        for name in &remote {
            let _ = writeln!(text, "mod {name}_client;");
        }
        for name in &exposed {
            let _ = writeln!(text, "mod {name}_server;");
        }
        let entry = if self.process.service.is_some() {
            "#[tokio::main]\nasync fn main() -> io::Result<()> { server::serve(application().await?).await }\n\nasync fn"
        } else {
            "/// Assemble l'application.\n///\n/// # Errors\n///\n/// Renvoie une erreur si la configuration des services est incomplète.\n#[allow(clippy::unused_async)]\npub async fn"
        };
        let code = format!("\n{entry} application() -> io::Result<App> {{\n{body}}}\n");
        text += &imports(&code);
        text += &code;
        Ok(text)
    }

    /// Construction des modules, dans l'ordre de leurs dépendances.
    fn modules(&self) -> Result<Modules, CodegenError> {
        let remote = self.process.remote_dependencies(self.manifest);
        let mut modules = Modules::default();
        for name in &self.process.modules {
            let mut arguments = Vec::new();
            let is_heard = events::is_heard(self.manifest, name);
            if is_heard {
                let opened = opened(self.root, self.manifest, name)?;
                modules.uses_database = true;
                let _ = writeln!(modules.text, "let {name}_database = {opened};");
            }
            for input in module::inputs(self.root, name)? {
                arguments.push(match input {
                    Input::Transactions => {
                        modules.uses_transactions = true;
                        self.transactions(name)
                    }
                    Input::Mailer => {
                        modules.uses_mailer = true;
                        "mailer.clone()".to_owned()
                    }
                    Input::Database if is_heard => format!("{name}_database.clone()"),
                    Input::Database => {
                        modules.uses_database = true;
                        opened(self.root, self.manifest, name)?
                    }
                    Input::Events => {
                        modules.uses_database = true;
                        events::emitter(self.manifest, name)
                    }
                    Input::Contract(contract) => {
                        let dependency = self.provider(name, &contract)?;
                        if remote.contains(dependency) {
                            format!("{dependency}_remote.clone()")
                        } else {
                            format!("Arc::clone(&{dependency}.contract)")
                        }
                    }
                });
            }
            let arguments = arguments.join(", ");
            let _ = writeln!(modules.text, "let {name} = {name}::build({arguments});");
        }
        Ok(modules)
    }

    /// Transactions d'un module. Celles déclarées en saga perdent leur isolation.
    fn transactions(&self, module: &str) -> String {
        let sagas = self.manifest.modules()[module].transactions.iter();
        let sagas: Vec<_> = sagas
            .filter(|(_, strategy)| **strategy == TransactionStrategy::Saga)
            .map(|(name, _)| format!("{name:?}"))
            .collect();
        if sagas.is_empty() {
            "transactions.clone()".to_owned()
        } else {
            format!("transactions.with_sagas(&[{}])", sagas.join(", "))
        }
    }

    fn provider(&self, module: &str, contract: &str) -> Result<&String, CodegenError> {
        let mut dependencies = self.manifest.modules()[module].depends_on.iter();
        let provider = dependencies.find(|name| self.contracts[*name].name == contract);
        provider.ok_or_else(|| CodegenError::Unsupported {
            path: PathBuf::from(format!("modules/{module}/src/lib.rs")),
            message: format!("aucun module de depend_de ne fournit le contrat {contract}"),
        })
    }

    /// Vérificateur d'identité, local ou distant. Sans lui, seules les URL publiques répondent.
    fn guard(&self, remote: &[String]) -> String {
        let Some(contract) = self.contracts.get(IDENTITY_MODULE) else {
            return "let guard = Guard::closed();\n".to_owned();
        };
        let trait_name = &contract.name;
        let source = if remote.iter().any(|name| name == IDENTITY_MODULE) {
            format!("{IDENTITY_MODULE}_remote.clone()")
        } else if self
            .process
            .modules
            .iter()
            .any(|name| name == IDENTITY_MODULE)
        {
            format!("Arc::clone(&{IDENTITY_MODULE}.contract)")
        } else {
            return "let guard = Guard::closed();\n".to_owned();
        };
        // Un contrat écrit avant le journal n'a pas cette fonction : `fw doctor` le signale.
        let (journal, writer) = if contract.has_journal() {
            (
                "\nlet journal = Arc::clone(&identity);",
                ".with_journal(move |author, deed| { let journal = Arc::clone(&journal); async move { journal.note(author, deed).await } })",
            )
        } else {
            ("", "")
        };
        format!(
            "let identity: Arc<dyn {IDENTITY_MODULE}_contract::{trait_name}> = {source};{journal}\nlet guard = Guard::new(move |token| {{ let identity = Arc::clone(&identity); async move {{ identity.authenticate(token).await }} }}){writer};\n"
        )
    }

    fn has_pages(&self) -> bool {
        self.manifest.has_interface(InterfaceKind::Server)
    }

    /// Présentation des erreurs, identique dans l'application et dans un service.
    fn pages(&self) -> &'static str {
        if !self.has_pages() {
            "None"
        } else if navigation::has_accounts(self.root) {
            "Some(Pages { error: interface::error, sign_in: Some(\"/auth/pages/connexion\") })"
        } else {
            "Some(Pages { error: interface::error, sign_in: None })"
        }
    }

    /// Le tableau de bord interroge les routes déjà assemblées, services relayés compris.
    fn dashboard(&self) -> Result<Option<String>, CodegenError> {
        if self.process.service.is_some()
            || !self.has_pages()
            || !navigation::has_dashboard(self.root)
        {
            return Ok(None);
        }
        let entries = navigation::entries(self.root, self.manifest)?;
        Ok(Some(format!(
            "let site = Site::new(public.clone(), &[{entries}]);\nlet public = public.merge(interface::dashboard::routes(site).into_router({{guard}}.without_journal()));\n"
        )))
    }

    /// Pages qui réunissent les modules. Le dernier espace reçoit le garde, sans copie inutile.
    fn spaces(&self) -> Result<String, CodegenError> {
        let spaces = [self.dashboard()?, self.administration()?];
        let spaces: Vec<_> = spaces.into_iter().flatten().collect();
        let last = spaces.len().saturating_sub(1);
        let filled = spaces.iter().enumerate().map(|(rank, space)| {
            let guard = if rank < last {
                "guard.clone()"
            } else {
                "guard"
            };
            space.replace("{guard}", guard)
        });
        Ok(filled.collect())
    }

    fn has_administration(&self) -> bool {
        self.process.service.is_none()
            && self.has_pages()
            && administration::is_installed(self.root)
    }

    /// L'espace d'administration appelle les mêmes routes, services relayés compris.
    fn administration(&self) -> Result<Option<String>, CodegenError> {
        if !self.has_administration() {
            return Ok(None);
        }
        let name = application_name(self.root)?;
        Ok(Some(format!(
            "let space = imbolo_admin::router(Site::new(public.clone(), &[]), {name:?}, administration::RESOURCES, interface::administration::settings(), {{guard}});\nlet public = public.merge(space);\n"
        )))
    }

    /// Langues, avec les traductions du projet puis celles de tous les modules : le menu et
    /// le tableau de bord montrent aussi les titres des modules extraits.
    fn languages(&self) -> String {
        let codes = self.manifest.languages();
        if codes.is_empty() {
            return "None".to_owned();
        }
        let mut text = format!("Some(Languages::new(&{codes:?})?");
        let modules = self.manifest.modules().keys();
        let directories = modules.map(|name| format!("modules/{name}/"));
        for directory in [String::new()].into_iter().chain(directories) {
            for code in codes {
                let path = format!("{directory}traductions/{code}.toml");
                if self.root.join(&path).is_file() {
                    let _ = write!(text, ".with({code:?}, include_str!(\"../../../{path}\"))?");
                }
            }
        }
        text + ")"
    }

    /// Fuseau des pages, posé sur toutes les routes, tableau de bord compris.
    fn zone(&self) -> String {
        self.manifest.zone().map_or_else(String::new, |zone| {
            format!("let public = public.layer(Zone::layer({zone:?})?);\n")
        })
    }

    /// Documentation du processus et des services qu'il relaie.
    fn documentation(&self) -> Result<String, CodegenError> {
        let name = application_name(self.root)?;
        let mut text = format!(
            ";\nlet documentation = Documentation::new(routes.document()).titled({name:?}, env!(\"CARGO_PKG_VERSION\"))"
        );
        for name in self.relayed() {
            let _ = write!(text, ".with_service(\"{}\")?", public_url_variable(&name));
        }
        Ok(text)
    }

    fn routers(&self, exposed: &[String]) -> Result<String, CodegenError> {
        let mut text = "let routes = Routes::new()".to_owned();
        let pages = self.pages();
        let languages = self.languages();
        if self.has_pages() && self.process.service.is_none() {
            text += ".merge(interface::routes())";
        }
        for name in &self.process.modules {
            let _ = write!(text, ".nest(\"/{name}\", {name}.routes)");
        }
        text += &self.documentation()?;
        let spaces = self.spaces()?;
        let guard = if spaces.is_empty() {
            "guard"
        } else {
            "guard.clone()"
        };
        let _ = write!(text, ";\nlet public = routes.into_router({guard})");
        for name in self.relayed() {
            let variable = public_url_variable(&name);
            let _ = write!(text, ".merge(remote::proxy({name:?}, \"{variable}\")?)");
        }
        text += ";\n";
        text += &spaces;
        if self.process.service.is_none() && self.manifest.client().is_some() {
            // Les pages du serveur gardent l'adresse `/`.
            let is_home = !self.has_pages();
            let _ = writeln!(
                text,
                "let public = public.merge(client::router({is_home}));"
            );
        }
        text += &self.zone();
        let receivers = self.process.receivers(self.manifest);
        let relay = match self.process.service {
            Some(_) => format!("Some({APPLICATION:?})"),
            None => "None".to_owned(),
        };
        if exposed.is_empty() && receivers.is_empty() {
            return Ok(text
                + &format!(
                    "Ok(App {{ public, relay: {relay}, internal: None, background, documentation, pages: {pages}, languages: {languages} }})\n"
                ));
        }
        text += "let internal = Router::new()";
        for name in exposed {
            let _ = write!(text, ".merge({name}_server::router({name}.contract))");
        }
        for name in receivers {
            let _ = write!(
                text,
                ".merge(remote::events({name:?}, Arc::clone(&{name}_subscriber)))"
            );
        }
        let callers = self.process.callers(self.manifest);
        Ok(text
            + &format!(
                ";\nlet router = remote::protect(internal, remote::Token::from_env()?);\nlet internal = Some(Internal {{ router, callers: &{callers:?} }});\nOk(App {{ public, relay: {relay}, internal, background, documentation, pages: {pages}, languages: {languages} }})\n"
            ))
    }
}

fn client(module: &str, contract: &Contract) -> String {
    let trait_name = &contract.name;
    let variable = internal_url_variable(module);
    let mut text = format!(
        "//! Client du contrat `{module}`. {HEADER}\n\n#[allow(clippy::wildcard_imports)]\nuse {module}_contract::*;\nuse imbolo_runtime::remote::ContractClient;\n\n/// Appelle le module `{module}` exécuté dans un autre processus.\npub struct Client(ContractClient);\n\nimpl Client {{\npub fn from_env() -> std::io::Result<Self> {{ ContractClient::from_env(\"{variable}\").map(Self) }}\n}}\n\n#[async_trait::async_trait]\nimpl {trait_name} for Client {{\n"
    );
    for Operation {
        name,
        parameters,
        output,
    } in &contract.operations
    {
        let signature: String = parameters
            .iter()
            .map(|(p, ty)| format!(", {p}: {ty}"))
            .collect();
        let _ = writeln!(
            text,
            "async fn {name}(&self{signature}) -> imbolo_runtime::Result<{output}> {{ self.0.call(\"{module}/{name}\", &{}).await }}\n",
            tuple(parameters.iter().map(|(parameter, _)| parameter))
        );
    }
    text + "}\n"
}

fn server(module: &str, contract: &Contract) -> String {
    let trait_name = &contract.name;
    let mut routes = String::new();
    let mut handlers = String::new();
    for Operation {
        name,
        parameters,
        output,
    } in &contract.operations
    {
        let _ = write!(routes, ".route(\"/{module}/{name}\", post({name}))");
        let names = tuple(parameters.iter().map(|(parameter, _)| parameter));
        let types = tuple(parameters.iter().map(|(_, ty)| ty));
        let call: Vec<_> = parameters
            .iter()
            .map(|(parameter, _)| parameter.as_str())
            .collect();
        let _ = writeln!(
            handlers,
            "\nasync fn {name}(State(contract): Contract, Json({names}): Json<{types}>) -> imbolo_runtime::Result<Json<{output}>> {{ contract.{name}({}).await.map(Json) }}",
            call.join(", ")
        );
    }
    format!(
        "//! Exposition du contrat `{module}` aux autres services. {HEADER}\n\nuse std::sync::Arc;\n\nuse axum::extract::State;\nuse axum::routing::post;\nuse axum::{{Json, Router}};\n#[allow(clippy::wildcard_imports)]\nuse {module}_contract::*;\n\ntype Contract = State<Arc<dyn {trait_name}>>;\n\npub fn router(contract: Arc<dyn {trait_name}>) -> Router {{ Router::new(){routes}.with_state(contract) }}\n{handlers}"
    )
}

fn tuple<'a>(items: impl Iterator<Item = &'a String>) -> String {
    let items: String = items.map(|item| format!("{item},")).collect();
    format!("({items})")
}

/// Applique la mise en forme du projet, pour que `cargo fmt` n'y change rien.
///
/// # Errors
///
/// Renvoie une erreur si `rustfmt` est absent ou si le code est invalide.
pub fn format_rust(root: &Path, source: &str) -> Result<String, CodegenError> {
    let failed = |error: std::io::Error| CodegenError::Format(error.to_string());
    let mut process = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    if let Some(mut input) = process.stdin.take() {
        input.write_all(source.as_bytes()).map_err(failed)?;
    }
    let output = process.wait_with_output().map_err(failed)?;
    if output.status.success() {
        String::from_utf8(output.stdout).map_err(|error| CodegenError::Format(error.to_string()))
    } else {
        Err(CodegenError::Format(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}
