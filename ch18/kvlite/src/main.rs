use kvlite::{Store, server};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = std::env::var("KVLITE_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:7878".to_string());
    let listener = TcpListener::bind(&addr).await?;
    println!("kvlite listening on {}", listener.local_addr()?);

    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
        println!("shutdown requested; closing connections");
    };
    server::run(listener, Store::new(), ctrl_c).await?;

    println!("all connections closed, bye");
    Ok(())
}
