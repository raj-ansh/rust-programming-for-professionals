# Rust Programming for Professionals: Companion Code

Source code for the book **Rust Programming for Professionals: From Ownership and Traits to Async, Web APIs and Production Systems — A Complete Course and Reference for the Rust 2024 Edition** by Rajkumar Panda.

Every project here matches a listing in the book. Each was built, tested and linted with **Rust 1.100.1** on 64-bit Linux, using edition 2024.

## Requirements

- Rust 1.100 or newer, installed with [rustup](https://rustup.rs) (`rustup update stable`). Some projects declare a lower minimum (`rust-version` in their `Cargo.toml`).
- On Linux, a C toolchain for the linker: `sudo apt install build-essential` (Debian/Ubuntu).
- Extra tools for a few chapters, as the book explains: `sqlx-cli` (Ch 21 and 27), `wasm-pack` (Ch 23), Python with `maturin` and Node.js (Ch 22).

## Running a project

```bash
git clone https://github.com/raj-ansh/rust-programming-for-professionals.git
cd rust-programming-for-professionals/ch18/kvlite
cargo run          # build and run
cargo test         # run the tests
cargo clippy --all-targets -- -D warnings
```

The file paths in the book (for example `kvlite/src/server.rs`) are relative to the chapter folder.

## Contents

| Folder | Chapter | Projects |
|---|---|---|
| [ch01](ch01) | Why Rust? Setting Up a Modern Rust Workstation | `hello-rust`, `tempconv` |
| [ch02](ch02) | Rust Basics: Values, Types, Functions and Control Flow | `shipping` |
| [ch03](ch03) | Modeling Data with Structs, Enums and Pattern Matching | `order-flow` |
| [ch04](ch04) | Collections, Strings and a First Look at Iterators | `logsum` |
| [ch05](ch05) | Ownership: How Rust Manages Memory Without a Garbage Collector | `conn-pool` |
| [ch06](ch06) | Borrowing and Lifetimes | `http-head` |
| [ch07](ch07) | Error Handling That Scales | `config-loader` |
| [ch08](ch08) | Generics and Traits | `generic-repo` |
| [ch09](ch09) | Polymorphism with Trait Objects and the Standard Traits | `pricing-engine` |
| [ch10](ch10) | Closures and Iterators in Depth | `sales-pipeline` |
| [ch11](ch11) | Smart Pointers and Interior Mutability | `category-tree` |
| [ch12](ch12) | Cargo, Modules, Crates and Workspaces | `.cargo`, `csvstat-ws` |
| [ch13](ch13) | Testing, Documentation and Benchmarking | `acme-money` |
| [ch14](ch14) | Advanced Types, Traits and Data Layout | `typed-config` |
| [ch15](ch15) | Metaprogramming with Macros | `fieldnames-ws` |
| [ch16](ch16) | Fearless Concurrency with Threads | `wordindex` |
| [ch17](ch17) | Async Rust with Tokio | `quotes` |
| [ch18](ch18) | Network Programming: Building a TCP Key-Value Server | `kvlite` |
| [ch19](ch19) | Observability: Logging and Tracing | `shop` |
| [ch20](ch20) | Building Web APIs with Axum | `notes-api` |
| [ch21](ch21) | Working with Databases Using SQLx | `notes-db` |
| [ch22](ch22) | Unsafe Rust and Foreign Function Interfaces | `acme-ffi`, `acme_tax`, `labels` |
| [ch23](ch23) | Rust and WebAssembly | `textstats` |
| [ch24](ch24) | Command-Line and Desktop Applications | `stockctl` |
| [ch25](ch25) | Debugging and Profiling | `.vscode`, `report` |
| [ch26](ch26) | Shipping Rust to Production | `notes-api` |
| [ch27](ch27) | Capstone: StockPilot, a Production-Grade Inventory Service | `stockpilot` |

Short examples printed in full in the book that are not part of a project are not repeated here. Type them into a `cargo new` project, or use the [Rust Playground](https://play.rust-lang.org).

## Notes

- The container images (Chapters 26 and 27) and the Tauri example (Chapter 24) were not built during testing; everything else was compiled and run.
- Timings printed in the book are from one machine. Expect different numbers on yours.

## License

The code in this repository is released under the [MIT License](LICENSE): you may use, copy and modify it in your own projects, including commercial ones, as long as the copyright notice is kept.

The book itself (text, figures and cover) is not covered by this license: Copyright © 2026 Rajkumar Panda. All rights reserved.
