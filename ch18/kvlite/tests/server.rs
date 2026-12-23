use kvlite::{Store, server};
use std::net::SocketAddr;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

struct TestServer {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<std::io::Result<()>>,
}

async fn start_server() -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let task = tokio::spawn(server::run(listener, Store::new(), async {
        let _ = stopped.await;
    }));
    TestServer { addr, stop, task }
}

struct Client {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl Client {
    async fn connect(addr: SocketAddr) -> Client {
        let (r, w) = TcpStream::connect(addr).await.unwrap().into_split();
        Client {
            reader: BufReader::new(r),
            writer: w,
        }
    }

    async fn send_raw(&mut self, bytes: &[u8]) {
        self.writer.write_all(bytes).await.unwrap();
    }

    async fn read_reply(&mut self) -> String {
        let mut reply = String::new();
        self.reader.read_line(&mut reply).await.unwrap();
        reply.trim_end().to_string()
    }

    async fn call(&mut self, line: &str) -> String {
        self.send_raw(format!("{line}\n").as_bytes()).await;
        self.read_reply().await
    }
}

#[tokio::test]
async fn set_get_del_round_trip() {
    let server = start_server().await;
    let mut c = Client::connect(server.addr).await;
    assert_eq!(c.call("SET sku:MUG-1 Ceramic mug").await, "OK");
    assert_eq!(c.call("GET sku:MUG-1").await, "VALUE Ceramic mug");
    assert_eq!(c.call("COUNT").await, "COUNT 1");
    assert_eq!(c.call("DEL sku:MUG-1").await, "OK");
    assert_eq!(c.call("GET sku:MUG-1").await, "NOT_FOUND");
    assert_eq!(c.call("QUIT").await, "BYE");
}

#[tokio::test]
async fn clients_share_one_store() {
    let server = start_server().await;
    let mut alice = Client::connect(server.addr).await;
    let mut bob = Client::connect(server.addr).await;
    assert_eq!(alice.call("SET note from-alice").await, "OK");
    assert_eq!(bob.call("GET note").await, "VALUE from-alice");
}

#[tokio::test]
async fn errors_keep_the_connection_open() {
    let server = start_server().await;
    let mut c = Client::connect(server.addr).await;
    assert_eq!(c.call("FLY away").await, "ERR unknown command: FLY");
    assert_eq!(c.call("GET").await, "ERR missing key");
    assert_eq!(c.call("COUNT").await, "COUNT 0"); // still connected
}

#[tokio::test]
async fn oversized_lines_are_rejected() {
    let server = start_server().await;
    let mut c = Client::connect(server.addr).await;
    // Exactly one byte over the limit (6 + 1018 + newline = 1025 bytes).
    // The server reads all of it, so it closes the socket cleanly. Had we
    // sent more, the unread bytes would make the OS reset the connection,
    // and the reset could arrive before our reply was read.
    let line = format!("SET k {}\n", "x".repeat(1_018));
    assert_eq!(line.len(), kvlite::MAX_LINE + 1);
    c.send_raw(line.as_bytes()).await;
    assert_eq!(c.read_reply().await, "ERR line too long");
}

#[tokio::test]
async fn graceful_shutdown_notifies_connected_clients() {
    let server = start_server().await;
    let mut c = Client::connect(server.addr).await;
    assert_eq!(c.call("COUNT").await, "COUNT 0"); // connection is live

    server.stop.send(()).unwrap();
    assert_eq!(c.read_reply().await, "BYE server shutting down");
    server.task.await.unwrap().unwrap(); // run() returned Ok
}
