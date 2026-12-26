//! Imports du câblage, déduits de ce que le code emploie.

/// Texte recherché dans le code, et l'import qu'il demande.
const IMPORTS: [(&str, &str); 17] = [
    ("Router::new", "axum::Router"),
    ("Events::", "imbolo_data::events::Events"),
    ("Relay::", "imbolo_data::events::Relay"),
    ("Kind::", "imbolo_data::Kind"),
    ("Migrator::", "imbolo_data::migration::Migrator"),
    ("Mailer::", "imbolo_mail::Mailer"),
    ("dyn Subscriber", "imbolo_runtime::event::Subscriber"),
    ("client::router", "imbolo_runtime::page::client"),
    ("Some(Pages", "imbolo_runtime::page::Pages"),
    // Absent tant qu'aucune ressource n'a de page.
    ("Entry {", "imbolo_runtime::page::Entry"),
    ("Site::new", "imbolo_runtime::page::Site"),
    ("remote::", "imbolo_runtime::remote"),
    (
        "Transactions::",
        "imbolo_runtime::transaction::Transactions",
    ),
    ("Some(Internal", "imbolo_runtime::server::Internal"),
    ("server::serve", "imbolo_runtime::server"),
    ("Languages::new", "imbolo_runtime::language::Languages"),
    ("Zone::layer", "imbolo_runtime::time::Zone"),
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
        "\n{standard}\nuse imbolo_runtime::access::{{Guard, Routes}};\nuse imbolo_runtime::documentation::Documentation;\nuse imbolo_runtime::server::{{App, Task}};\n{needed}"
    )
}
