//! Run the server first (`cargo run`), then: `cargo run --example client`

use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize)]
struct NewNote<'a> {
    title: &'a str,
    body: &'a str,
    tags: &'a [&'a str],
}

#[derive(Debug, Deserialize)]
struct Note {
    id: u64,
    title: String,
    tags: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<(), reqwest::Error> {
    let base = std::env::var("NOTES_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3000".to_string());

    // One client for the whole program: it pools connections.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;

    let created: Note = client
        .post(format!("{base}/notes"))
        .json(&NewNote {
            title: "Call supplier",
            body: "Ask about bamboo lamps",
            tags: &["purchasing"],
        })
        .send()
        .await?
        .error_for_status()? // turn 4xx/5xx into Err
        .json()
        .await?;
    println!("created #{} {}", created.id, created.title);

    let all: Vec<Note> = client
        .get(format!("{base}/notes"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    println!("{} note(s) on the server:", all.len());
    for note in &all {
        println!("  #{} {} {:?}", note.id, note.title, note.tags);
    }
    Ok(())
}
