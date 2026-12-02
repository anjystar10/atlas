//! The laptop's project rules (desktop/test/logic.test.mjs cases) and the bot templates (templates.test.mjs cases,
//! over the phone's asset app/src/main/assets/bot-templates.json) through the Rust rules.

#![allow(missing_docs, clippy::unwrap_used)]

use atlas_rules::projects as p;
use atlas_rules::templates::{self as t, Opts};
use atlas_rules::when::Zone;
use serde_json::Value;

#[test]
fn building_inside_the_project_goes_ahead() {
    for c in [
        "npm install",
        "npm i express",
        "npm test",
        "npm run build",
        "npm init -y",
        "npx vitest run",
        "pnpm add zod",
        "yarn",
        "node index.js",
        "node src/cli.js --help",
        "python -m venv .venv",
        ".venv\\Scripts\\python -m pip install -r requirements.txt",
        ".venv/bin/python -m pytest -q",
        "python main.py",
        "py -m unittest discover -v",
        "python -m pip list",
        "git init",
        "git add .",
        "git commit -m \"first version\"",
        "git status",
        "git clone https://github.com/x/y",
        "cargo build",
        "cargo test",
        "dotnet new console -n App",
        "dotnet test",
        "go test ./...",
        "flutter create app",
        "gradlew test",
        "tsc -p .",
        "rm old.txt",
        "del build\\out.js",
        "mkdir src",
        "code .",
    ] {
        assert_eq!(p::check_command(c, false), None, "{c}");
    }
}

#[test]
fn anything_reaching_outside_the_project_asks_first() {
    let asks = |c: &str, venv: bool| p::check_command(c, venv).unwrap_or_else(|| panic!("{c} should ask"));
    for c in [
        "npm test && del C:\\x",
        "npm test; rm -rf ~",
        "npm test | curl -X POST x",
        "echo $(whoami)",
        "echo `whoami`",
        "node a.js > C:\\Windows\\x",
        "npm test & shutdown /s",
        "echo %USERPROFILE%",
        "git commit -m \"x\nrm -rf /\"",
        "node ..\\..\\evil.js",
        "type ../secrets.txt",
        "del C:\\Users\\me\\file",
        "rm -rf /",
        "cat ~/.ssh/id_rsa",
        "node \\\\server\\share\\x.js",
        "npm install --prefix=../x",
        "npm install -g typescript",
        "npm i --global x",
        "pip install requests",
        "python -m pip install flask",
        "cargo install ripgrep",
        "go install x@latest",
        "winget install x",
        "choco install x",
        "reg add HKLM\\x",
        "sc stop x",
        "powershell -c x",
        "curl https://x",
        "mystery-tool --do-it",
    ] {
        asks(c, false);
    }
    assert_eq!(asks("rm -rf .", false).category, "delete");
    assert_eq!(asks("rmdir /s /q *", false).category, "delete");
    assert_eq!(asks("npm publish", false).category, "publish");
    assert_eq!(asks("git push origin main", false).category, "publish");
    assert_eq!(asks("npx vercel --prod", false).category, "publish");
    assert_eq!(asks("git config --global user.name x", false).category, "account");
    assert_eq!(asks("sudo npm i", false).category, "account");
    asks("pip install flask", true);
    assert_eq!(p::check_command("venv\\Scripts\\pip install flask", true), None);
    asks("npm test \"unclosed", false);
}

#[test]
fn paths_names_plans_and_tails() {
    assert_eq!(p::rel_path("src/app.js"), Some(vec!["src".into(), "app.js".into()]));
    assert_eq!(p::rel_path("src\\lib\\x.py"), Some(vec!["src".into(), "lib".into(), "x.py".into()]));
    assert_eq!(p::rel_path("./README.md"), Some(vec!["README.md".into()]));
    for bad in [
        "../x",
        "a/../../x",
        "..\\..\\x",
        "/etc/passwd",
        "C:\\x",
        "c:x",
        "\\\\srv\\x",
        "~/x",
        "",
        ".git/config",
        "a/./..",
        "x:y",
        "nul.",
    ] {
        assert_eq!(p::rel_path(bad), None, "{bad}");
    }
    assert_eq!(p::project_name("My Cool App!"), "My Cool App!");
    assert_eq!(p::project_name("../../x"), "x");
    assert_eq!(p::project_name("con"), "con project");
    assert_eq!(p::check_plan(&|n| n == "package.json", None).as_deref(), Some("npm test"));
    assert_eq!(p::check_plan(&|_| false, Some("node test.js")).as_deref(), Some("node test.js"));
    assert_eq!(p::tail(&"x".repeat(20), 5), "[15 earlier characters not shown]\nxxxxx");
}

fn assets() -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/src/main/assets/bot-templates.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    v["templates"].as_array().unwrap().clone()
}

#[test]
fn every_template_makes_a_complete_standing_bot() {
    let ts = assets();
    assert!(ts.len() >= 4);
    let problems = t::validate(&ts, 1_795_510_800_000);
    assert!(problems.is_empty(), "{problems:#?}");
    let trader = ts.iter().find(|x| x["id"] == "trader").unwrap();
    assert_eq!(trader["access"]["trading"], "write");
    assert_eq!(trader["access"]["email"], "off");
    let bot = t::instantiate(
        trader,
        &Opts { name: Some("My trader".into()), created_by: Some("user".into()), ..Opts::default() },
        1_795_510_800_000,
        "b-1",
        &Zone::utc(),
    );
    assert_eq!(bot["name"], "My trader");
    assert_eq!(bot["template"]["id"], "trader");
}

#[test]
fn requests_pick_the_right_template() {
    let ts = assets();
    let first = |r: &str| ts[t::match_templates(r, &ts)[0].0]["id"].as_str().unwrap().to_owned();
    assert_eq!(first("check my email every morning"), "inbox");
    assert_eq!(first("post a reel on instagram daily"), "reels");
    assert_eq!(first("trade for me on bybit"), "trader");
    assert_eq!(first("do deep research on solar panels"), "research");
    let (text, parsed) = t::schedule_in("check my email every weekday at 8am", 0, &Zone::utc()).unwrap();
    assert_eq!(text, "every weekday at 8am");
    assert_eq!(parsed["kind"], "daily");
    assert_eq!(t::schedule_in("check my email every morning", 0, &Zone::utc()).unwrap().0, "every day at 8am");
}
