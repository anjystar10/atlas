//! What an attachment is and how Atlas reads it. Every file can be attached.
//!
//! From `desktop/renderer/attachrules.js` and `AttachRules.kt` (cases: `tools/attach-fixtures.json`).

use crate::js;

/// A megabyte.
pub const MB: u64 = 1024 * 1024;
/// Sent inline as base64 up to this size.
pub const INLINE_MAX: u64 = 14 * MB;
/// Gemini Files API: 2 GB a file.
pub const UPLOAD_MAX: u64 = 2048 * MB;
/// Longer text is read in parts.
pub const TEXT_INLINE_CHARS: u64 = 120_000;
/// Stills taken from a video a service can't watch.
pub const FRAMES: u32 = 8;

const IMAGE_EXT: [&str; 9] = ["jpg", "jpeg", "png", "webp", "gif", "heic", "heif", "bmp", "avif"];
const VIDEO_EXT: [&str; 7] = ["mp4", "webm", "mov", "m4v", "3gp", "mkv", "avi"];
const AUDIO_EXT: [&str; 11] = ["mp3", "wav", "m4a", "aac", "ogg", "oga", "opus", "flac", "amr", "weba", ""];
const TEXT_EXT: [&str; 66] = [
    "txt",
    "md",
    "markdown",
    "csv",
    "tsv",
    "json",
    "jsonl",
    "xml",
    "yaml",
    "yml",
    "html",
    "htm",
    "log",
    "ini",
    "toml",
    "cfg",
    "conf",
    "env",
    "properties",
    "gradle",
    "kt",
    "kts",
    "java",
    "py",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "c",
    "h",
    "cpp",
    "hpp",
    "cs",
    "go",
    "rs",
    "rb",
    "php",
    "swift",
    "sh",
    "bash",
    "zsh",
    "ps1",
    "bat",
    "sql",
    "lua",
    "dart",
    "css",
    "scss",
    "svg",
    "tex",
    "srt",
    "vtt",
    "rtf",
    "r",
    "m",
    "scala",
    "pl",
    "vue",
    "svelte",
    "ipynb",
    "",
    "",
    "",
    "",
];
const TEXT_NAMES: [&str; 6] = ["dockerfile", "makefile", "readme", "license", "gemfile", "procfile"];
const TEXT_MIME: [&str; 9] = [
    "application/json",
    "application/xml",
    "application/javascript",
    "application/x-yaml",
    "application/csv",
    "application/x-sh",
    "application/sql",
    "application/rtf",
    "image/svg+xml",
];

fn has(list: &[&str], e: &str) -> bool {
    !e.is_empty() && list.contains(&e)
}

fn base(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or("")
}

/// The extension of a file name, lower case ("" when it has none).
pub fn ext(name: &str) -> String {
    let b = base(name);
    if b.contains('.') { js::lower(b.rsplit('.').next().unwrap_or("")) } else { String::new() }
}

/// image, video, audio, pdf, text, docx, xlsx, pptx, zip or binary.
pub fn kind(name: &str, mime: &str) -> &'static str {
    let e = ext(name);
    let m = js::lower(mime);
    let b = js::lower(base(name));
    if e == "svg" || m == "image/svg+xml" {
        return "text";
    }
    if has(&IMAGE_EXT, &e) || (m.starts_with("image/") && !has(&TEXT_EXT, &e)) {
        return "image";
    }
    if has(&VIDEO_EXT, &e) || m.starts_with("video/") {
        return "video";
    }
    if has(&AUDIO_EXT, &e) || m.starts_with("audio/") {
        return "audio";
    }
    if e == "pdf" || m == "application/pdf" {
        return "pdf";
    }
    if e == "docx" || m.contains("wordprocessingml") {
        return "docx";
    }
    if e == "xlsx" || m.contains("spreadsheetml") {
        return "xlsx";
    }
    if e == "pptx" || m.contains("presentationml") {
        return "pptx";
    }
    if e == "zip" || m == "application/zip" || m == "application/x-zip-compressed" {
        return "zip";
    }
    if has(&TEXT_EXT, &e) || m.starts_with("text/") || TEXT_MIME.contains(&m.as_str()) {
        return "text";
    }
    if e.is_empty() && TEXT_NAMES.contains(&b.as_str()) {
        return "text";
    }
    "binary"
}

/// Whether a kind is read as text (documents included).
pub fn reads_as_text(k: &str) -> bool {
    matches!(k, "text" | "docx" | "xlsx" | "pptx")
}

/// How a `k` file of `size` bytes reaches a service of `style` (gemini, anthropic, openai): native, upload, frames,
/// describe, text, chunks or listing.
#[allow(clippy::match_same_arms)] // one arm per case of the original's chained conditions, in its order
pub fn route(k: &str, size: f64, style: &str, chars: f64) -> &'static str {
    let gemini = style == "gemini";
    let (inline, upload) = (INLINE_MAX as f64, UPLOAD_MAX as f64);
    match k {
        "image" => "native",
        "video" if gemini && size <= inline => "native",
        "video" if gemini && size <= upload => "upload",
        "video" => "frames",
        "audio" if !gemini => "describe",
        "audio" if size <= inline => "native",
        "audio" if size <= upload => "upload",
        "audio" => "describe",
        "pdf" if size <= inline => "native",
        "pdf" if gemini && size <= upload => "upload",
        "pdf" => "describe",
        "text" | "docx" | "xlsx" | "pptx" => {
            if chars <= TEXT_INLINE_CHARS as f64 {
                "text"
            } else {
                "chunks"
            }
        }
        "zip" => "listing",
        _ => "describe",
    }
}

/// One honest line about what Atlas will actually read ("" when it reads the whole thing).
pub fn note(k: &str, r: &str, service: &str) -> String {
    match r {
        "upload" => "Large: it goes up to Gemini for this message (Gemini keeps it 48 hours).".into(),
        "frames" if service == "Gemini" => {
            format!("Over 2 GB: Atlas sees {FRAMES} stills from it, not the motion or sound.")
        }
        "frames" => format!(
            "{service} can't watch video: Atlas sees {FRAMES} stills from it, not the motion or sound. Gemini can watch it whole."
        ),
        "chunks" => "Too long to read at once: Atlas searches it and reads the parts it needs.".into(),
        "listing" => "Atlas sees the list of files inside and can open the readable ones.".into(),
        "describe" if k == "audio" && service == "Gemini" => {
            "Over 2 GB: Atlas sees only its name, size and type.".into()
        }
        "describe" if k == "audio" => {
            format!("Only Gemini can listen to audio: with {service}, Atlas sees only its name, size and type.")
        }
        "describe" if k == "pdf" => format!(
            "Too big for {service} to read whole: Atlas sees its name and size.{}",
            if service == "Gemini" { "" } else { " Gemini can read PDFs up to 2 GB." }
        ),
        "describe" => {
            "Atlas can't open this kind of file: it sees its name, size, type and any readable text inside.".into()
        }
        _ => String::new(),
    }
}

/// "1.5 MB", "12 KB", "300 bytes".
pub fn size_text(b: f64) -> String {
    let mb = MB as f64;
    if b >= 1024.0 * mb {
        format!("{} GB", js::to_fixed(b / (1024.0 * mb), 1))
    } else if b >= mb {
        format!("{} MB", js::to_fixed(b / mb, 1))
    } else if b >= 1024.0 {
        format!("{} KB", js::num_str((b / 1024.0).floor()))
    } else {
        format!("{} bytes", js::num_str(b))
    }
}

/// Readable runs of text inside any bytes (like the `strings` tool): runs of at least `min`, `max` characters in all.
pub fn strings(bytes: &[u8], min: usize, max: usize) -> String {
    let mut out = String::new();
    let mut run = String::new();
    // `out += (out ? ' ' : '') + run.slice(0, max - out.length)`: the room is measured before the space
    let flush = |run: &mut String, out: &mut String| {
        if run.len() >= min && out.len() < max {
            let room = max - out.len();
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&run[..run.len().min(room)]);
        }
        run.clear();
    };
    for &b in bytes {
        if (32..=126).contains(&b) || b == 9 {
            run.push(char::from(b));
        } else {
            flush(&mut run, &mut out);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Where a long text is cut into `size`-unit parts (nudged back to a line break in the last eighth), as UTF-16 offsets.
pub fn chunk_starts(text: &str, size: usize) -> Vec<usize> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = vec![0];
    let mut at = 0;
    while size > 0 && at + size < units.len() {
        let mut next = at + size;
        // only a line break inside the last eighth moves the cut (nl > at + size - size / 8), so look only there:
        // the same cut as lastIndexOf('\n', next - 1), without walking back to the start of a text that has none
        let from = (next - size / 8 + 1).min(next);
        if let Some(nl) = units[from..next].iter().rposition(|&u| u == u16::from(b'\n')) {
            next = from + nl + 1;
        }
        out.push(next);
        at = next;
    }
    out
}
