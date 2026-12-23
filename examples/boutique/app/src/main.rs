//! Application principale. Le câblage dépend de l'architecture, pas ce fichier.

#[path = "generated/wiring.rs"]
mod wiring;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    fw_runtime::server::serve(wiring::router()).await
}
