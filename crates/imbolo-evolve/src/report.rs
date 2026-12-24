//! Présentation d'un plan au développeur.

use std::fmt;

use imbolo_arch::SharedTransaction;

use crate::{Decision, Plan, RemoteCall, Request};

impl fmt::Display for Plan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(out, "Évolution : {}\n\nFichiers", self.request.title())?;
        for (path, action) in self.files() {
            writeln!(out, "  {action:<10} {}", path.display())?;
        }
        match &self.request {
            Request::Extract { module, .. } => self.write_extraction(out, module),
            Request::Modularize => write_correction(
                out,
                "Un module ne pourra plus utiliser un autre module que par son contrat.",
            ),
            Request::EventDriven => self.write_events(out),
            Request::Regroup { module } => self.write_regrouping(out, module),
            Request::Hexagonal => write_correction(
                out,
                "Les fichiers changent de dossier : les branches en cours devront être rebasées.",
            ),
        }
    }
}

impl Plan {
    fn write_extraction(&self, out: &mut fmt::Formatter<'_>, module: &str) -> fmt::Result {
        writeln!(
            out,
            "  Le code de app, modules et contracts reste inchangé.\n\nDonnées\n  Aucune copie. Les données gardées en mémoire ne sont pas transférées.\n\nRisques\n  Les URL /{module} passent par un relais vers le service."
        )?;
        for RemoteCall {
            caller,
            provider,
            operation,
        } in &self.remote_calls
        {
            writeln!(
                out,
                "  {caller} -> {provider}.{operation} devient un appel réseau."
            )?;
        }
        for (emitter, subscriber) in self.remote_events(module) {
            writeln!(
                out,
                "  {emitter} -> {subscriber} : les événements passent par le réseau. En cas de panne, ils attendent dans la base de {emitter}."
            )?;
        }
        for decision in &self.decisions {
            write_decision(out, decision)?;
        }
        Ok(())
    }
}

impl Plan {
    /// Abonnements dont `module` est l'émetteur ou l'abonné.
    fn remote_events<'a>(
        &'a self,
        module: &'a str,
    ) -> impl Iterator<Item = (&'a String, &'a String)> {
        let modules = self.manifest.modules().iter();
        let pairs = modules.flat_map(|(subscriber, content)| {
            let emitters = content.listens_to.iter();
            emitters.map(move |emitter| (emitter, subscriber))
        });
        pairs.filter(move |(emitter, subscriber)| *emitter == module || *subscriber == module)
    }

    fn write_events(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            out,
            "  Le code reste inchangé. Un module peut ensuite en écouter un autre avec « ecoute ».\n\nDonnées\n  Deux tables d'événements s'ajoutent à la base des modules concernés, au premier abonnement.\n\nRisques\n  La donnée d'un abonné est à jour après un court délai."
        )?;
        for (caller, module) in self.manifest.modules() {
            for provider in &module.depends_on {
                writeln!(
                    out,
                    "  {caller} -> {provider} reste un appel direct, à remplacer seulement si sa réponse n'est pas attendue."
                )?;
            }
        }
        Ok(())
    }

    fn write_regrouping(&self, out: &mut fmt::Formatter<'_>, module: &str) -> fmt::Result {
        let has_database = self.manifest.modules()[module].database.is_some();
        let data = if has_database {
            format!(
                "Aucune copie. Donner à l'application la base du service : {}.\n  Une base SQLite est un fichier à copier.",
                imbolo_codegen::database_url_variable(module)
            )
        } else {
            "Aucune base déclarée. Les données gardées en mémoire par le service sont perdues."
                .to_owned()
        };
        writeln!(
            out,
            "  Le code de app, modules et contracts reste inchangé.\n\nDonnées\n  {data}\n\nRisques\n  Une panne de {module} touchera de nouveau toute l'application."
        )?;
        for RemoteCall {
            caller,
            provider,
            operation,
        } in &self.remote_calls
        {
            writeln!(
                out,
                "  {caller} -> {provider}.{operation} redevient un appel local."
            )?;
        }
        Ok(())
    }
}

fn write_correction(out: &mut fmt::Formatter<'_>, risk: &str) -> fmt::Result {
    writeln!(
        out,
        "  Le corps des fonctions garde le même texte, sauf les chemins à corriger.\n\nDonnées\n  Aucun changement.\n\nRisques\n  {risk}"
    )
}

fn write_decision(out: &mut fmt::Formatter<'_>, decision: &Decision) -> fmt::Result {
    let SharedTransaction {
        name,
        owner,
        modules,
        file,
        line,
    } = &decision.transaction;
    writeln!(
        out,
        "\nTransaction coupée : {name} ({}:{line})",
        file.display()
    )?;
    writeln!(out, "  Modules : {owner}, {}", modules.join(", "))?;
    if decision.strategy.is_some() {
        return writeln!(
            out,
            "  Décision : saga, étapes idempotentes annulées par compensation."
        );
    }
    writeln!(out, "  Décision attendue :")?;
    writeln!(
        out,
        "    saga         étapes compensées, avec clés d'idempotence. Disponible."
    )?;
    writeln!(
        out,
        "    outbox       réponse différée : réécrire ce cas d'usage avec un événement."
    )?;
    writeln!(
        out,
        "    idempotence  insuffisante seule : elle ne défait pas une étape réussie."
    )?;
    writeln!(out, "  Choisir avec : --decision {name}=saga")
}
