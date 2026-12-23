//! kvlite: a tiny line-protocol key-value server.

pub mod protocol;
pub mod server;
pub mod store;

pub use protocol::{Command, MAX_LINE, Response};
pub use store::Store;

/// Parses and executes one request line.
pub fn handle_line(store: &Store, line: &str) -> Response {
    match Command::parse(line) {
        Ok(cmd) => store.apply(cmd),
        Err(reason) => Response::Error(reason),
    }
}
