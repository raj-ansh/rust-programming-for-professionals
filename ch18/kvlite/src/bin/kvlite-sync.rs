//! kvlite with blocking I/O and one OS thread per client.

use kvlite::{MAX_LINE, Response, Store, handle_line};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

fn send(out: &mut impl Write, response: &Response) -> io::Result<()> {
    // One write call per response line.
    out.write_all(format!("{response}\n").as_bytes())
}

fn serve(stream: TcpStream, store: Store) -> io::Result<()> {
    let peer = stream.peer_addr()?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    let mut line = String::new();

    loop {
        line.clear();
        // Read at most MAX_LINE + 1 bytes, so a huge line cannot exhaust memory.
        let limit = MAX_LINE as u64 + 1;
        let n = (&mut reader).take(limit).read_line(&mut line)?;
        if n == 0 {
            break; // the client closed the connection
        }
        if n > MAX_LINE {
            send(&mut writer, &Response::Error("line too long".into()))?;
            break;
        }
        let response = handle_line(&store, &line);
        send(&mut writer, &response)?;
        if response == Response::Bye {
            break;
        }
    }
    println!("{peer} disconnected");
    Ok(())
}

fn main() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7878")?;
    println!("kvlite-sync listening on {}", listener.local_addr()?);
    let store = Store::new();

    for stream in listener.incoming() {
        let stream = match stream {
            Ok(s) => s,
            Err(e) => {
                eprintln!("accept failed: {e}"); // keep serving others
                continue;
            }
        };
        let store = store.clone();
        thread::spawn(move || {
            if let Err(e) = serve(stream, store) {
                eprintln!("connection error: {e}");
            }
        });
    }
    Ok(())
}
