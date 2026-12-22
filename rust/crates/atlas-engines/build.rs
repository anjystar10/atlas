//! Build plumbing for `atlas-engines` optional C++ bindings.
//!
//! Default builds do nothing (zero C++ toolchain required).
//! When `--features sherpa-onnx` is enabled:
//! - Set `ATLAS_SHERPA_ONNX_NO_LINK=1` to type-check and lint without downloading libraries (linking and running tests requires `ATLAS_SHERPA_ONNX_DIR`).
//! - Otherwise set `ATLAS_SHERPA_ONNX_DIR` to the SHA-256 verified bundle produced by
//!   `rust/crates/atlas-engines/scripts/fetch_sherpa_onnx.py --target <TARGET>`. `build.rs` verifies the
//!   `.atlas-sherpa-verified` stamp file so a hand-extracted directory cannot bypass SHA-256 pinning (`P5-R2`).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const EXPECTED_VERSION: &str = "1.12.23";
const STAMP_FILE: &str = ".atlas-sherpa-verified";

fn expected_sha256(target: &str) -> &'static str {
    match target {
        "aarch64-linux-android" | "x86_64-linux-android" => {
            "74ed3079808f6fda2fe035bf52e22f90c7ff5fc2e7c3dbf4eecd7c9e4df2c07b"
        }
        "x86_64-pc-windows-msvc" | "x86_64-pc-windows-gnu" => {
            "cff9ce91e5dde019d0dd37f7a2fa5b07ded7c920d9c7a78985ca3fa0ede69676"
        }
        "x86_64-unknown-linux-gnu" => "db01ace06659c1adb6706c8bf26d2e51d2af20b87a560d1368458bfdbe3989a9",
        "aarch64-unknown-linux-gnu" => "6cfdc6d905cc2a3d972b433c103c937120f6d555c233f9660b71b63941456311",
        other => panic!("unsupported target for prebuilt sherpa-onnx linking: {other}"),
    }
}

fn verify_stamp(base: &Path, target: &str) {
    let stamp_path = base.join(STAMP_FILE);
    let content = fs::read_to_string(&stamp_path).unwrap_or_else(|e| {
        panic!(
            "missing verification stamp {} ({e}); fetch sherpa-onnx via fetch_sherpa_onnx.py --target {target}",
            stamp_path.display()
        )
    });
    let mut ver = None;
    let mut sha = None;
    for line in content.lines() {
        if let Some(v) = line.strip_prefix("version=") {
            ver = Some(v.trim());
        } else if let Some(s) = line.strip_prefix("sha256=") {
            sha = Some(s.trim());
        }
    }
    let want_sha = expected_sha256(target);
    assert_eq!(
        ver,
        Some(EXPECTED_VERSION),
        "sherpa-onnx stamp version mismatch in {} (expected {EXPECTED_VERSION}, got {ver:?})",
        stamp_path.display()
    );
    assert_eq!(
        sha,
        Some(want_sha),
        "sherpa-onnx stamp sha256 mismatch in {} (expected {want_sha}, got {sha:?})",
        stamp_path.display()
    );
}

fn contains_c_api_lib(dir: &Path) -> bool {
    const CANDIDATE_NAMES: &[&str] =
        &["libsherpa-onnx-c-api.so", "sherpa-onnx-c-api.lib", "sherpa-onnx-c-api.dll", "libsherpa-onnx-c-api.dylib"];
    dir.is_dir() && CANDIDATE_NAMES.iter().any(|name| dir.join(name).is_file())
}

fn resolve_lib_dir(base: &Path, target: &str) -> PathBuf {
    let candidates: Vec<PathBuf> = match target {
        "aarch64-linux-android" => {
            vec![base.join("jniLibs/arm64-v8a"), base.join("arm64-v8a"), base.join("lib"), base.to_path_buf()]
        }
        "x86_64-linux-android" => {
            vec![base.join("jniLibs/x86_64"), base.join("x86_64"), base.join("lib"), base.to_path_buf()]
        }
        _ => vec![base.join("lib"), base.to_path_buf()],
    };
    candidates.into_iter().find(|p| contains_c_api_lib(p)).unwrap_or_else(|| {
        panic!(
            "ATLAS_SHERPA_ONNX_DIR ({}) does not contain a sherpa-onnx C-API library directory for {target}",
            base.display()
        )
    })
}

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
    verify_stamp(&base, &target);
    let lib_dir = resolve_lib_dir(&base, &target);

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=sherpa-onnx-c-api");
    println!("cargo:rustc-link-lib=dylib=onnxruntime");

    match target.as_str() {
        "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu" => {
            println!("cargo:rustc-link-lib=dylib=stdc++");
            println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
        }
        "aarch64-linux-android" | "x86_64-linux-android" | "x86_64-pc-windows-msvc" | "x86_64-pc-windows-gnu" => {
            // Android prebuilt .so files statically link libc++ (only need system libs).
            // Windows MSVC/MinGW import libraries link directly against sherpa-onnx-c-api.dll and onnxruntime.dll.
        }
        other => {
            panic!("unsupported target for prebuilt sherpa-onnx linking: {other}");
        }
    }
}
