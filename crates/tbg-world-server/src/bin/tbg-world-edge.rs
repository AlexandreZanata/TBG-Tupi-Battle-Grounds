//! Persistent public gameplay and account edge for a fenced pair of Linux authorities.

#[cfg(unix)]
#[tokio::main]
async fn main() -> std::io::Result<()> {
    tbg_world_server::edge::run().await
}

#[cfg(not(unix))]
fn main() {
    eprintln!("The dedicated edge requires Unix-domain sockets.");
    std::process::exit(2);
}
