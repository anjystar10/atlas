//! The audit trail: every action a bot took, on this device (docs/BOTS_V2.md §2.5).
//!
//! The PC's `crew-actions.json`: the last 500 actions across bots, `{at, bot, mission, job, tool, what, calls, dryRun,
//! outcome}`, answering "what did my bots do today?". Not synced (it can name private things); summaries go to each
//! bot's work log instead. The phone keeps no such file in 0.12, so only the PC engine writes it.

use crate::host::Disk;
use serde_json::Value;
use std::sync::Mutex;

/// The file name the PC uses.
pub const FILE: &str = "crew-actions.json";
/// Actions kept.
pub const KEEP: usize = 500;

static WRITING: Mutex<()> = Mutex::new(());

/// Adds one action (the oldest drop off past [`KEEP`]).
pub fn append(disk: &dyn Disk, entry: Value) {
    // one writer at a time, so two agents finishing a step together don't lose one of the lines
    let _g = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // a log that can't be read now isn't an empty one: leave it alone rather than overwrite it
    let Ok(mut list) = try_read(disk) else { return };
    list.push(entry);
    let skip = list.len().saturating_sub(KEEP);
    let text = Value::Array(list[skip..].to_vec()).to_string();
    if let Err(e) = disk.write(FILE, &text) {
        tracing::warn!("bots: couldn't save the action log: {e}");
    }
}

/// Every action kept, oldest first.
pub fn read(disk: &dyn Disk) -> Vec<Value> {
    try_read(disk).unwrap_or_default()
}

fn try_read(disk: &dyn Disk) -> Result<Vec<Value>, String> {
    Ok(disk
        .read(FILE)?
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| if let Value::Array(a) = v { Some(a) } else { None })
        .unwrap_or_default())
}

/// A bot's actions (or everyone's), newest first.
pub fn of_bot(disk: &dyn Disk, bot_id: Option<&str>) -> Vec<Value> {
    let mut v: Vec<Value> = read(disk)
        .into_iter()
        .filter(|a| bot_id.is_none_or(|b| a.get("bot").and_then(Value::as_str) == Some(b)))
        .collect();
    v.reverse();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::MemDisk;
    use serde_json::json;

    #[test]
    fn keeps_the_last_five_hundred() {
        let d = MemDisk::new();
        for i in 0..505 {
            append(&d, json!({ "at": i, "bot": if i % 2 == 0 { "a" } else { "b" } }));
        }
        let all = read(&d);
        assert_eq!(all.len(), KEEP);
        assert_eq!(all[0]["at"], 5);
        let a = of_bot(&d, Some("a"));
        assert_eq!(a[0]["at"], 504, "newest first");
        assert!(a.iter().all(|x| x["bot"] == "a"));
    }
}
