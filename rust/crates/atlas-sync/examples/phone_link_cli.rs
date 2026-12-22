//! The phone's side of Device Link for the two-device test (`desktop/test/two-device-link.test.mjs`): the real
//! `LinkClient` over the real HTTP transport, driven by one JSON command per line on stdin, one JSON answer per line on
//! stdout. Usage: `phone_link_cli BASE_URL CODE DEVICE_ID`.

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::io::{BufRead as _, Write as _};
use std::sync::Arc;

use atlas_core::Secret;
use atlas_sync::cloud::HttpCloud;
use atlas_sync::link::{LinkClient, LinkError};
use serde_json::{Map, Value, json};

fn run(link: &LinkClient, cmd: &Value) -> Result<Value, LinkError> {
    let text = |k: &str| cmd[k].as_str().unwrap_or_default().to_owned();
    let int = |k: &str| cmd[k].as_i64().unwrap_or_default();
    let fields = |k: &str| -> Map<String, Value> { cmd[k].as_object().cloned().unwrap_or_default() };
    Ok(match text("do").as_str() {
        "beat" => Value::Array(
            link.beat(fields("info"))?
                .into_iter()
                .map(|p| json!({"device": p.device, "name": p.name, "platform": p.platform, "online": p.online()}))
                .collect(),
        ),
        "pull" => Value::Array(link.pull(int("wait"))?),
        "cursor" => json!(link.cursor()),
        "send" => link.send(&text("to"), &text("k"), fields("fields"))?,
        "framePut" => link.frame_put(int("seq"), &cmd["frame"]).map(|()| Value::Null)?,
        "frameGet" => link
            .frame_get(&text("device"), int("after"), int("wait"))?
            .map_or(Value::Null, |(s, f)| json!({"seq": s, "frame": f})),
        _ => Value::Null,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [base, code, me] = args.as_slice() else {
        eprintln!("usage: phone_link_cli BASE_URL CODE DEVICE_ID");
        std::process::exit(2);
    };
    let cloud = Arc::new(HttpCloud::with_idle(base, "local-test-key", HttpCloud::LINK_IDLE));
    let link = LinkClient::new(cloud, &Secret::from(code.as_str()), me);
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let cmd: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let answer = match run(&link, &cmd) {
            Ok(v) => json!({"ok": v}),
            Err(f) => json!({"error": f.failure.words()}),
        };
        println!("{answer}");
        let _ = std::io::stdout().flush();
    }
}
