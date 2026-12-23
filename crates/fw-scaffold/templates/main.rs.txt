//! Application principale. Le câblage dépend de l'architecture, pas ce fichier.

#[tokio::main]
async fn main() -> std::io::Result<()> {
    fw_runtime::server::serve(wiring::application().await?).await
}
