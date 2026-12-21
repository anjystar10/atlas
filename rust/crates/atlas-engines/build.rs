//! Build plumbing for `atlas-engines` optional C++ bindings.
//!
//! Default builds do nothing (zero C++ toolchain required).
//! When `--features sherpa-onnx` is enabled:
//! - Set `ATLAS_SHERPA_ONNX_NO_LINK=1` to type-check and lint the FFI module without downloading prebuilt libraries.
//! - Otherwise set `ATLAS_SHERPA_ONNX_DIR` to the extracted prebuilt `sherpa-onnx` bundle produced by
//!   `rust/crates/atlas-engines/scripts/fetch_sherpa_onnx.py --target <TARGET>`.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=ATLAS_SHERPA_ONNX_DIR");
    println!("cargo:rerun-if-env-changed=ATLAS_SHERPA_ONNX_NO_LINK");

    if env::var_os("CARGO_FEATURE_SHERPA_ONNX").is_none() {
        return;
    }

    if env::var("ATLAS_SHERPA_ONNX_NO_LINK").as_deref() == Ok("1") {
        return;
    }

    let target = env::var("TARGET").unwrap_or_default();
    let Some(dir_raw) = env::var_os("ATLAS_SHERPA_ONNX_DIR") else {
        panic!(
            "feature `sherpa-onnx` requires ATLAS_SHERPA_ONNX_DIR pointing at the prebuilt bundle for {target} \
             (run `python rust/crates/atlas-engines/scripts/fetch_sherpa_onnx.py --target {target}`, \
             or set ATLAS_SHERPA_ONNX_NO_LINK=1 for compile-only checking)"
        );
    };

    let base = PathBuf::from(dir_raw);
    let lib_dir = if base.join("lib").is_dir() { base.join("lib") } else { base.clone() };
    assert!(
        lib_dir.is_dir(),
        "ATLAS_SHERPA_ONNX_DIR ({}) does not contain a valid library directory for {target}",
        base.display()
    );

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=sherpa-onnx-c-api");
    println!("cargo:rustc-link-lib=dylib=onnxruntime");

    match target.as_str() {
        "aarch64-linux-android" | "x86_64-linux-android" => {
            println!("cargo:rustc-link-lib=dylib=c++_shared");
        }
        "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu" => {
            println!("cargo:rustc-link-lib=dylib=stdc++");
            println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
        }
        "x86_64-pc-windows-msvc" | "x86_64-pc-windows-gnu" => {
            // MSVC/MinGW import libraries link directly against sherpa-onnx-c-api.dll and onnxruntime.dll.
        }
        other => {
            panic!("unsupported target for prebuilt sherpa-onnx linking: {other}");
        }
    }
}
