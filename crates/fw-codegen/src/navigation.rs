//! Menu des pages, déduit des écrans présents dans les modules.

use std::path::Path;

use crate::topology::IDENTITY_MODULE;
use crate::wiring::HEADER;

pub(crate) const PATH: &str = "interface/templates/generated/navigation.html";
const ACCOUNTS: &str = r#"{% if frame.is_signed_in() %}
  <a class="compte" href="/auth/pages/compte"{% if frame.is_current("/auth/pages/compte") %} aria-current="page"{% endif %}>Mon compte</a>
  <form method="post" action="/auth/pages/deconnexion"><button class="bouton bouton-discret" type="submit">Se déconnecter</button></form>
{% else %}
  <a class="compte" href="/auth/pages/connexion"{% if frame.is_current("/auth/pages/connexion") %} aria-current="page"{% endif %}>Se connecter</a>
{% endif %}
"#;

/// Indique si le projet a des pages de connexion.
pub(crate) fn has_accounts(root: &Path) -> bool {
    let pages = format!("modules/{IDENTITY_MODULE}/src/pages.rs");
    root.join(pages).is_file()
}

pub(crate) fn render(root: &Path) -> String {
    let accounts = if has_accounts(root) { ACCOUNTS } else { "" };
    if accounts.is_empty() {
        return format!("{{# {HEADER} #}}\n");
    }
    format!(
        "{{# {HEADER} #}}\n<nav class=\"navigation\" aria-label=\"Menu principal\">\n{accounts}</nav>\n"
    )
}
