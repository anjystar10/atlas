//! What Atlas may do inside one of the user's projects (on the laptop) without asking.
//!
//! From `desktop/projectrules.js` (cases: `desktop/test/logic.test.mjs`, repeated in `tests/projects.rs`). Building
//! inside the project's own folder is the point: writing its files and running its build, test and package-manager
//! commands go ahead. Everything that reaches outside it asks first: other folders, global installs, publishing or
//! pushing, system changes, deleting the project, and any command these rules can't read with confidence (chains,
//! redirects, variables, unknown programs). The phone has no copy: this is the laptop's rule, kept for the
//! Windows app (phase 7).

use crate::js::{self, js_re};

js_re!(CHAINS, r"[\r\n`$;|&<>^%!(){}]");

/// A command line split into words the way a shell would for plain words and simple quotes (no expansion); `None`
/// for an unclosed quote.
pub fn words(cmd: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut any = false;
    for ch in cmd.chars() {
        if let Some(qc) = q {
            if ch == qc {
                q = None;
            } else {
                cur.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            q = Some(ch);
            any = true;
            continue;
        }
        if js::is_space(ch) {
            if !cur.is_empty() || any {
                out.push(std::mem::take(&mut cur));
            }
            any = false;
            continue;
        }
        cur.push(ch);
    }
    if q.is_some() {
        return None;
    }
    if !cur.is_empty() || any {
        out.push(cur);
    }
    Some(out)
}

js_re!(WIN_SWITCH, r"^\/[a-z?]{1,2}(:\S*)?$", "i");
js_re!(OPTION_VALUE, r"^--?[\w-]+=");
js_re!(DRIVE, r"^[a-z]:", "i");
js_re!(SEPARATORS, r"[\\/]+");

/// A word that names a place outside the project: an absolute path, a drive, a share, home (~), or any ".." step.
pub fn escapes(w: &str) -> bool {
    if js::test(&WIN_SWITCH, w) {
        return false; // a Windows switch like /s, /q, /b (not a path)
    }
    let s = js::replace(&OPTION_VALUE, w, false, "");
    if js::test(&DRIVE, &s) || s.starts_with("\\\\") || s.starts_with('/') || s.starts_with('\\') || s.starts_with('~')
    {
        return true;
    }
    js::split(&SEPARATORS, &s).contains(&"..")
}

js_re!(PROGRAM_EXT, r"\.(exe|cmd|bat|ps1|sh)$");
js_re!(VENV, r"^(\.venv|venv|env)[\\/]+(scripts|bin)[\\/]+", "i");
js_re!(OWN_SCRIPT, r"^\.[\\/]");
js_re!(OWN_TOOLS, r"^(node_modules[\\/]\.bin|bin|scripts?|gradlew)\b", "i");
js_re!(DEPLOYERS, r"^(vercel|netlify|firebase|wrangler|surge|gh-pages|np|release-it|semantic-release|eas)$");
js_re!(ONLY_DOTS_SLASHES, r"^[.\\/*]+$");

/// The program a word names, without folders or .exe/.cmd/.bat (".venv/Scripts/python.exe" → "python").
fn prog_of(w: &str) -> String {
    let last = w.rsplit(['\\', '/']).next().unwrap_or("");
    js::replace(&PROGRAM_EXT, &js::lower(last), false, "")
}

const GLOBAL_FLAGS: [&str; 8] =
    ["-g", "--global", "--location=global", "--user", "--system", "--break-system-packages", "--prefix", "--root"];
const SIMPLE: [&str; 37] = [
    "node", "tsc", "eslint", "prettier", "jest", "vitest", "mocha", "pytest", "ruff", "black", "mypy", "flake8",
    "javac", "java", "deno", "echo", "dir", "ls", "type", "cat", "mkdir", "md", "tree", "where", "which", "gradle",
    "gradlew", "mvnw", "make", "cmake", "ninja", "rustc", "gcc", "g++", "clang", "vite", "next",
];
const SIMPLE_MORE: [&str; 2] = ["tsx", "ts-node"];
const DELETE: [&str; 6] = ["rm", "del", "erase", "rmdir", "rd", "remove-item"];
const SYSTEM: [&str; 31] = [
    "winget",
    "choco",
    "scoop",
    "apt",
    "apt-get",
    "brew",
    "msiexec",
    "reg",
    "regedit",
    "sc",
    "setx",
    "net",
    "netsh",
    "bcdedit",
    "icacls",
    "takeown",
    "format",
    "diskpart",
    "shutdown",
    "powershell",
    "pwsh",
    "cmd",
    "bash",
    "sh",
    "wsl",
    "start",
    "curl",
    "wget",
    "invoke-webrequest",
    "iwr",
    "ssh",
];
const SYSTEM_MORE: [&str; 1] = ["scp"];

const NPM_ACCOUNT: [&str; 16] = [
    "publish",
    "unpublish",
    "deprecate",
    "owner",
    "access",
    "adduser",
    "login",
    "logout",
    "token",
    "team",
    "org",
    "dist-tag",
    "star",
    "link",
    "config",
    "set",
];

const GIT_SAFE: [&str; 29] = [
    "init",
    "add",
    "commit",
    "status",
    "log",
    "diff",
    "show",
    "branch",
    "checkout",
    "switch",
    "restore",
    "stash",
    "tag",
    "rm",
    "mv",
    "clone",
    "pull",
    "fetch",
    "merge",
    "rebase",
    "reset",
    "remote",
    "config",
    "rev-parse",
    "ls-files",
    "describe",
    "blame",
    "shortlog",
    "grep",
];

/// Whether a command needs the user's OK, why, and its approval category (`command`, `publish`, `account`, `delete`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// Why, in words the app can show.
    pub why: String,
    /// The approval category.
    pub category: &'static str,
}

/// Should running `command` in the project folder ask first? `None`: it goes ahead. `has_venv`: the project has its
/// own Python environment, so pip there stays inside the project.
pub fn check_command(command: &str, has_venv: bool) -> Option<Ask> {
    let ask = |why: &str, category: &'static str| Some(Ask { why: why.to_owned(), category });
    let raw = js::trim(command);
    if raw.is_empty() {
        return ask("an empty command", "command");
    }
    if js::len(raw) > 600 {
        return ask("a very long command", "command");
    }
    if js::test(&CHAINS, raw) {
        return ask("it chains, redirects or substitutes something", "command");
    }
    let Some(w) = words(raw).filter(|w| !w.is_empty()) else { return ask("it couldn't be read clearly", "command") };
    if w.iter().any(|x| escapes(x)) {
        return ask("it points outside the project folder", "command");
    }
    let prog = prog_of(&w[0]);
    let sub = js::lower(w.get(1).map_or("", String::as_str));
    let rest: Vec<String> = w[1..].iter().map(|x| js::lower(x)).collect();
    let has = |x: &str| rest.iter().any(|r| r == x);
    let has_global = rest
        .iter()
        .any(|x| GLOBAL_FLAGS.contains(&x.as_str()) || x.starts_with("--prefix=") || x.starts_with("--root="));
    if ["sudo", "runas", "su", "doas"].contains(&prog.as_str()) {
        return ask("it asks for administrator rights", "account");
    }
    if SYSTEM.contains(&prog.as_str()) || SYSTEM_MORE.contains(&prog.as_str()) {
        return ask("it reaches beyond this project (system, other shells or the network)", "command");
    }
    if DELETE.contains(&prog.as_str()) {
        let targets: Vec<&String> = w[1..].iter().filter(|x| !x.starts_with('-') && !x.starts_with('/')).collect();
        if targets.is_empty()
            || targets
                .iter()
                .any(|t| [".", "./", ".\\", "*", "*.*", "/"].contains(&t.as_str()) || js::test(&ONLY_DOTS_SLASHES, t))
        {
            return ask("it would delete the whole project", "delete");
        }
        return None; // deleting named files inside the project is editing it
    }
    let via_venv = js::test(&VENV, &w[0]);
    match prog.as_str() {
        "npm" | "pnpm" | "yarn" | "bun" => {
            if has_global || sub == "global" {
                return ask("a global install changes the whole PC", "command");
            }
            if NPM_ACCOUNT.contains(&sub.as_str()) {
                return if sub == "publish" {
                    ask("it publishes the package", "publish")
                } else {
                    ask("it changes your account or global settings", "account")
                };
            }
            None
        }
        "npx" | "pnpx" | "bunx" => {
            if has_global {
                return ask("a global install changes the whole PC", "command");
            }
            let tool = prog_of(w.iter().skip(1).find(|x| !x.starts_with('-')).map_or("", String::as_str));
            if js::test(&DEPLOYERS, &tool) {
                return ask("it deploys or publishes", "publish");
            }
            None
        }
        "python" | "python3" | "py" => {
            let m = rest.iter().position(|x| x == "-m");
            let module = m.and_then(|i| rest.get(i + 1)).map(String::as_str);
            if module == Some("pip") {
                let action = m.and_then(|i| rest.get(i + 2)).map(String::as_str);
                if !matches!(action, Some("install" | "uninstall")) {
                    return None; // pip list / show / freeze
                }
                if has_global {
                    return ask("it installs for the whole PC", "command");
                }
                if via_venv {
                    return None;
                }
                return if has_venv {
                    ask(
                        "it installs into the PC's Python, not the project's own environment (use .venv\\Scripts\\python -m pip)",
                        "command",
                    )
                } else {
                    ask(
                        "it installs into the PC-wide Python (make a project environment first: python -m venv .venv)",
                        "command",
                    )
                };
            }
            match module {
                Some("twine") => ask("it publishes the package", "publish"),
                Some("webbrowser" | "http.server") => ask("it opens or serves on the network", "command"),
                _ => None,
            }
        }
        "pip" | "pip3" => {
            if !matches!(sub.as_str(), "install" | "uninstall") {
                return None;
            }
            if has_global {
                return ask("it installs for the whole PC", "command");
            }
            if via_venv {
                None
            } else {
                ask("it installs into the PC-wide Python, not the project's own environment", "command")
            }
        }
        "git" => {
            let gsub = rest.iter().find(|x| !x.starts_with('-')).cloned().unwrap_or_default();
            if has("--global") || has("--system") {
                return ask("it changes your global git settings", "account");
            }
            if ["push", "send-email", "request-pull"].contains(&gsub.as_str()) {
                return ask("it sends your code out (push)", "publish");
            }
            if GIT_SAFE.contains(&gsub.as_str()) {
                return None;
            }
            ask("it's a git command Atlas doesn't know is safe", "command")
        }
        "cargo" => {
            if ["publish", "install", "login", "owner", "yank"].contains(&sub.as_str()) {
                return if sub == "publish" {
                    ask("it publishes the crate", "publish")
                } else {
                    ask("it installs for the whole PC or changes your account", "command")
                };
            }
            None
        }
        "dotnet" => {
            if sub == "tool" && (has("install") || has("update")) && has_global {
                return ask("a global tool install changes the whole PC", "command");
            }
            if sub == "nuget" && has("push") {
                return ask("it publishes the package", "publish");
            }
            if sub == "workload" || sub == "dev-certs" {
                return ask("it changes the PC-wide .NET setup", "command");
            }
            None
        }
        "go" => {
            if sub == "install" {
                return ask("it installs for the whole PC", "command");
            }
            None
        }
        "flutter" | "dart" => {
            if has("publish") {
                return ask("it publishes the package", "publish");
            }
            if sub == "upgrade" || sub == "channel" || sub == "config" || (sub == "pub" && has("global")) {
                return ask("it changes the PC-wide Flutter setup", "command");
            }
            None
        }
        "mvn" => {
            if has("deploy") || has("release:perform") {
                return ask("it deploys or publishes", "publish");
            }
            None
        }
        "code" | "explorer" => None, // opening the project in an editor / the folder
        p => {
            if SIMPLE.contains(&p) || SIMPLE_MORE.contains(&p) || via_venv {
                return None;
            }
            if js::test(&OWN_SCRIPT, &w[0]) || js::test(&OWN_TOOLS, &w[0]) {
                return None; // the project's own scripts
            }
            Some(Ask { why: format!("Atlas doesn't know \"{p}\" is safe"), category: "command" })
        }
    }
}

js_re!(BACKSLASHES, r"\\", "g");
js_re!(BAD_PATH_CHARS, r#"[\x00-\x1f<>:"|?*]"#);
js_re!(ONLY_DOTS_SPACES, r"^[\s.]+$");
js_re!(ENDS_DOT_SPACE, r"[.\s]$");

/// A path inside the project as the bot wrote it ("src/app.js"): its parts, or `None` when it would leave the
/// project (.., absolute, a drive, a share, home) or names something Atlas keeps out of (.git internals).
pub fn rel_path(p: &str) -> Option<Vec<String>> {
    let s = js::replace_all(&BACKSLASHES, js::trim(p), "/");
    if s.is_empty() || js::len(&s) > 400 || escapes(&s) || js::test(&BAD_PATH_CHARS, &s) {
        return None;
    }
    let parts: Vec<String> = s.split('/').filter(|x| !x.is_empty() && *x != ".").map(str::to_owned).collect();
    if parts.is_empty() || parts.iter().any(|x| js::test(&ONLY_DOTS_SPACES, x) || js::test(&ENDS_DOT_SPACE, x)) {
        return None;
    }
    if js::lower(&parts[0]) == ".git" && parts.len() > 1 {
        return None;
    }
    Some(parts)
}

js_re!(NAME_BAD, r#"[<>:"/\\|?*\x00-\x1f]"#, "g");
js_re!(SPACES, r"\s+", "g");
js_re!(EDGE_DOTS, r"^[.\s]+|[.\s]+$", "g");
js_re!(RESERVED, r"^(con|prn|aux|nul|com\d|lpt\d)$", "i");

/// A project's folder name from what the user or bot called it.
pub fn project_name(s: &str) -> String {
    let t = js::replace_all(&SPACES, &js::replace_all(&NAME_BAD, s, " "), " ");
    let t = js::replace_all(&EDGE_DOTS, js::trim(&t), "");
    let t = js::trim(js::take(&t, 60)).to_owned();
    if js::test(&RESERVED, &t) { format!("{t} project") } else { t }
}

/// How to check a project from the files it has (`has`: a name exists); the manifest's own check command wins.
pub fn check_plan(has: &dyn Fn(&str) -> bool, manifest_check: Option<&str>) -> Option<String> {
    if let Some(c) = manifest_check.filter(|c| !c.is_empty()) {
        return Some(c.to_owned());
    }
    if has("package.json") {
        return Some("npm test".into());
    }
    if has("Cargo.toml") {
        return Some("cargo test".into());
    }
    if has("go.mod") {
        return Some("go test ./...".into());
    }
    if has("gradlew") || has("gradlew.bat") {
        return Some("gradlew test".into());
    }
    None // python and the rest: decided by the caller
}

/// The last `max` characters of output, with a note when the start was dropped.
pub fn tail(text: &str, max: usize) -> String {
    let n = js::len(text);
    if n > max {
        format!("[{} earlier characters not shown]\n{}", n - max, js::skip(text, n - max))
    } else {
        text.to_owned()
    }
}
