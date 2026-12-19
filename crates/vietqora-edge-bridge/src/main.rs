#![forbid(unsafe_code)]

use std::path::PathBuf;
use vietqora_edge_bridge::archive::EdgeArchive;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "edge.sqlite".into());
    let archive = EdgeArchive::open(path)?;
    tracing::info!(
        pending = archive.pending_reports(100)?.len(),
        "VIETQORA Edge Bridge ready"
    );
    tokio::signal::ctrl_c().await?;
    Ok(())
}
