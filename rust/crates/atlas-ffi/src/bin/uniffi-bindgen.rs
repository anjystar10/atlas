//! Generates the Kotlin bindings: `cargo run -p atlas-ffi --features bindgen --bin uniffi-bindgen -- generate
//! --library <libatlas_ffi.so> --language kotlin --out-dir <dir>` (Gradle's `uniffiKotlin` task runs it).

fn main() {
    uniffi::uniffi_bindgen_main();
}
