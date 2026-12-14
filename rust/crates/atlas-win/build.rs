//! Compiles the Slint UI (`ui/app.slint`) into Rust at build time, so the app ships no UI files and no interpreter:
//! the `.slint` markup becomes ordinary Rust code, and the fonts and pictures it imports are embedded in the binary.

fn main() {
    // The Skia renderer is the one we ship (ARCHITECTURE.md §4.4); naming the style keeps the widgets' look the same
    // on Windows and Linux instead of following each OS.
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    if let Err(e) = slint_build::compile_with_config("ui/app.slint", config) {
        // build scripts report through cargo's protocol: a panic here is the documented way to fail the build
        panic!("the Slint UI didn't compile: {e}");
    }
}
