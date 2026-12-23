//! Imports du câblage, déduits de ce que le code emploie.

/// Texte recherché dans le code, et l'import qu'il demande.
const IMPORTS: [(&str, &str); 16] = [
    ("Router::new", "axum::Router"),
    ("Events::", "fw_data::events::Events"),
    ("Relay::", "fw_data::events::Relay"),
    ("Kind::", "fw_data::Kind"),
    ("Migrator::", "fw_data::migration::Migrator"),
    ("Mailer::", "fw_mail::Mailer"),
    ("dyn Subscriber", "fw_runtime::event::Subscriber"),
    ("client::router", "fw_runtime::page::client"),
    ("Some(Pages", "fw_runtime::page::Pages"),
    ("Site::new", "fw_runtime::page::{Entry, Site}"),
    ("remote::", "fw_runtime::remote"),
    ("Transactions::", "fw_runtime::transaction::Transactions"),
    ("Some(Internal", "fw_runtime::server::Internal"),
    ("server::serve", "fw_runtime::server"),
    ("Languages::new", "fw_runtime::language::Languages"),
    ("Zone::layer", "fw_runtime::time::Zone"),
];

pub(crate) fn imports(body: &str) -> String {
    let standard = if body.contains("Arc") {
        "use std::io;\nuse std::sync::Arc;\n"
    } else {
        "use std::io;\n"
    };
    let needed = IMPORTS.iter().filter(|(text, _)| body.contains(text));
    let needed: String = needed.map(|(_, path)| format!("use {path};\n")).collect();
    format!(
        "\n{standard}\nuse fw_runtime::access::{{Guard, Routes}};\nuse fw_runtime::documentation::Documentation;\nuse fw_runtime::server::{{App, Task}};\n{needed}"
    )
}
