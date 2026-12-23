//! The async server: connection limit, idle timeout, graceful shutdown.

use crate::{MAX_LINE, Response, Store, handle_line};
use std::future::Future;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;

pub const MAX_CONNECTIONS: usize = 1_000;
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(60);

/// Serves clients until `shutdown` completes, then closes every
/// connection politely and waits for them to finish.
pub async fn run(
    listener: TcpListener,
    store: Store,
    shutdown: impl Future<Output = ()>,
) -> io::Result<()> {
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let (stop_tx, stop_rx) = watch::channel(false);
    let mut connections = JoinSet::new();
    let mut shutdown = std::pin::pin!(shutdown);

    loop {
        tokio::select! {
            _ = &mut shutdown => break,

            accepted = listener.accept() => {
                let (mut socket, peer) = match accepted {
                    Ok(pair) => pair,
                    Err(e) => {
                        eprintln!("accept failed: {e}");
                        continue;
                    }
                };
                let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
                    let _ = socket.write_all(b"ERR server busy\n").await;
                    continue; // dropping `socket` closes it
                };
                let store = store.clone();
                let stop = stop_rx.clone();
                connections.spawn(async move {
                    let _slot = slot; // released when the connection ends
                    if let Err(e) = serve(socket, store, stop).await {
                        eprintln!("{peer}: {e}");
                    }
                });
            }

            // Reap finished connection tasks so the set does not grow.
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }

    // Graceful shutdown: stop accepting, notify connections, wait for them.
    drop(listener);
    let _ = stop_tx.send(true);
    while connections.join_next().await.is_some() {}
    Ok(())
}

async fn serve(
    socket: TcpStream,
    store: Store,
    mut stop: watch::Receiver<bool>,
) -> io::Result<()> {
    let (read_half, mut writer) = socket.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();

    loop {
        line.clear();
        // Bind the limited reader to a variable: the `read_line` future
        // borrows it, so it must outlive this statement.
        let mut limited = (&mut reader).take(MAX_LINE as u64 + 1);
        let read_line = limited.read_line(&mut line);

        let n = tokio::select! {
            result = timeout(IDLE_TIMEOUT, read_line) => match result {
                Ok(read) => read?,
                Err(_elapsed) => {
                    writer.write_all(b"ERR idle timeout\n").await?;
                    return Ok(());
                }
            },
            _ = stop.changed() => {
                writer.write_all(b"BYE server shutting down\n").await?;
                return Ok(());
            }
        };

        if n == 0 {
            return Ok(()); // the client closed the connection
        }
        if n > MAX_LINE {
            writer.write_all(b"ERR line too long\n").await?;
            return Ok(());
        }
        let response = handle_line(&store, &line);
        writer.write_all(format!("{response}\n").as_bytes()).await?;
        if response == Response::Bye {
            return Ok(());
        }
    }
}
