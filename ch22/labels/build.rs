fn main() {
    // Compile csrc/labels.c into a static library and link it.
    cc::Build::new()
        .file("csrc/labels.c")
        .warnings(true)
        .compile("labels");
    println!("cargo::rerun-if-changed=csrc/labels.c");
}
