use std::env;

fn main() {
    // Collect command-line arguments into a vector of strings.
    let args: Vec<String> = env::args().collect();

    // args[0] is the program name; the user's input starts at args[1].
    if args.len() < 2 {
        println!("Usage: {} <your-name>", args[0]);
        return;
    }

    let name = &args[1];
    println!("Hello, {name}! Welcome to Rust.");
}
