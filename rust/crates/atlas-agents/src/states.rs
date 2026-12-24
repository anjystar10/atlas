//! The mission journal's rules: the states a mission (or agent) can be in, the moves between them, what happens after
//! a crash, which waiting missions start next, and how long to wait before trying a busy AI service again.
//!
//! Ported from the phone's `BotRules` (`BotJournal.kt`) and the PC's `bots.js`, which agree; the cases are their
//! tests (`BotJournalTest.kt`, `logic.test.mjs`), repeated in this module's tests. docs/AGENT_RUNTIME.md explains the
//! states; the one rule that matters most is [`recover`]: an action that was half-way when Atlas died is **never**
//! replayed on its own (it might have sent the email already); the user checks first.

/// Waiting for a worker.
pub const QUEUED: &str = "queued";
/// A worker is on it.
pub const RUNNING: &str = "running";
/// The AI service was busy or offline; it tries again at `retryAt`.
pub const WAITING_RETRY: &str = "waiting_retry";
/// An action needs the user's OK.
pub const AWAITING_APPROVAL: &str = "awaiting_approval";
/// The bot asked the user something (or its budget for today is used up).
pub const AWAITING_ANSWER: &str = "awaiting_answer";
/// The user paused it.
pub const PAUSED: &str = "paused";
/// Atlas stopped while an action was half-way: the user checks before it carries on.
pub const NEEDS_REVIEW: &str = "needs_review";
/// Done.
pub const COMPLETED: &str = "completed";
/// It couldn't finish.
pub const FAILED: &str = "failed";
/// The user stopped it.
pub const CANCELLED: &str = "cancelled";
/// Handed parts to agents or helper bots and waits for their reports (holds no working slot).
pub const WAITING_HELPERS: &str = "waiting_helpers";

/// Every state, in the order the apps list them.
pub const ALL: [&str; 11] = [
    QUEUED,
    RUNNING,
    WAITING_RETRY,
    AWAITING_APPROVAL,
    AWAITING_ANSWER,
    PAUSED,
    NEEDS_REVIEW,
    COMPLETED,
    FAILED,
    CANCELLED,
    WAITING_HELPERS,
];

/// The states a mission never leaves.
pub const FINAL: [&str; 3] = [COMPLETED, FAILED, CANCELLED];
/// Waiting on the user: the bot can't go on until they answer.
pub const WAITING_ON_USER: [&str; 3] = [AWAITING_APPROVAL, AWAITING_ANSWER, NEEDS_REVIEW];

/// Whether `s` is a final state.
pub fn is_final(s: &str) -> bool {
    FINAL.contains(&s)
}

/// Whether `s` is a known state.
pub fn is_state(s: &str) -> bool {
    ALL.contains(&s)
}

/// How many missions work at once when the device doesn't say (the phone never more).
pub const MAX_RUNNING: usize = 2;
/// The most bots and agents at once on the PC, whatever the device says (each is a model conversation).
pub const MAX_PARALLEL: usize = 8;
/// The most tool steps one job may take when it has no budget of its own (only without a daily budget).
pub const MAX_TOOL_CALLS: i64 = 300;
/// The most working time one job may take when it has no budget of its own.
pub const MAX_WORK_MS: i64 = 120 * 60_000;
/// After this many rounds the conversation with the model starts afresh from the journal (keeps it small).
pub const ROUNDS_PER_PART: usize = 10;
/// Failures in a row before a mission gives up.
pub const MAX_RETRIES: i64 = 5;
/// How long until a mission whose bot's record isn't there is looked at again, when nothing else happens.
pub const HOLD_MS: i64 = 60_000;
/// Finished missions kept in the journal.
pub const KEEP_FINISHED: usize = 30;
/// A helper's share of calls when its parent hands work to another standing bot.
pub const CHILD_MAX_CALLS: i64 = 30;
/// A helper's share of time.
pub const CHILD_MAX_MS: i64 = 10 * 60_000;
/// On the phone: after this many steps without finishing, the bot suggests carrying on from the laptop.
pub const BIG_JOB_STEPS: i64 = 40;
/// What the phone says then.
pub const LAPTOP_HINT: &str = "This is a big one: open Atlas on your laptop and I can do it there.";
/// History entries kept per mission.
pub const MAX_HISTORY: usize = 60;
/// Action-log lines ("steps") kept per mission.
pub const MAX_STEPS: usize = 200;
/// Notes kept per mission.
pub const MAX_NOTES: usize = 60;

/// Told to a bot that answered in words instead of using a tool.
pub const NUDGE: &str = "(You replied in words without using a tool, so the job isn't finished. If it IS done, call finish with the report. Otherwise do the next step of your plan with your tools.)";

/// A bot that answers in words instead of calling finish: only take that as the end after two reminders, or when the
/// budget is spent.
pub fn text_ends_job(nudges: u32, wrapping: bool) -> bool {
    wrapping || nudges >= 2
}

/// Finishing with plan steps not ticked: remind once (they may be done but unticked), unless the budget is spent.
pub fn remind_open_steps(open: usize, already_nudged: bool, wrapping: bool) -> bool {
    open > 0 && !already_nudged && !wrapping
}

/// The reminder itself.
pub fn open_steps_reminder(open: usize) -> String {
    let (what, them) = if open == 1 { (" of your plan isn't", "it") } else { ("s of your plan aren't", "them") };
    format!(
        "{open} step{what} ticked off. Do {them} now (or update the plan if they're done or no longer needed), then call finish again. If you truly can't, call finish again and say in the report what's left undone and why."
    )
}

/// Moves the rules allow, from each state that has any (final states have none).
fn moves(from: &str) -> &'static [&'static str] {
    match from {
        QUEUED => &[RUNNING, PAUSED, CANCELLED],
        RUNNING => &[
            QUEUED,
            WAITING_RETRY,
            AWAITING_APPROVAL,
            AWAITING_ANSWER,
            PAUSED,
            NEEDS_REVIEW,
            COMPLETED,
            FAILED,
            CANCELLED,
            WAITING_HELPERS,
        ],
        WAITING_HELPERS | AWAITING_APPROVAL | AWAITING_ANSWER => &[QUEUED, PAUSED, CANCELLED],
        WAITING_RETRY => &[QUEUED, RUNNING, PAUSED, FAILED, CANCELLED],
        PAUSED | NEEDS_REVIEW => &[QUEUED, CANCELLED],
        _ => &[],
    }
}

/// Whether a mission may move from `from` to `to`.
pub fn can_move(from: &str, to: &str) -> bool {
    moves(from).contains(&to)
}

/// After Atlas was closed or crashed: a mission that was running goes back in the queue, unless it was in the middle
/// of an action, whose outcome is now unknown: that one waits for the user to check (never replayed on its own).
pub fn recover(state: &str, action_pending: bool) -> &str {
    match state {
        RUNNING if action_pending => NEEDS_REVIEW,
        RUNNING => QUEUED,
        s => s,
    }
}

/// What [`to_start`] needs to know about a mission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting<'a> {
    /// Its id.
    pub id: &'a str,
    /// Its state.
    pub state: &'a str,
    /// When it was made (oldest starts first).
    pub created_at: i64,
    /// When a waiting retry may go again.
    pub retry_at: i64,
}

/// Which waiting missions to start now (oldest first), keeping at most `max` at work.
pub fn to_start<'a>(jobs: &[Waiting<'a>], now: i64, max: usize) -> Vec<&'a str> {
    let busy = jobs.iter().filter(|j| j.state == RUNNING).count();
    let room = max.saturating_sub(busy);
    let mut ready: Vec<&Waiting<'a>> =
        jobs.iter().filter(|j| j.state == QUEUED || (j.state == WAITING_RETRY && j.retry_at <= now)).collect();
    // stable, like both originals' sorts: equal times keep their journal order
    ready.sort_by_key(|j| j.created_at);
    ready.into_iter().take(room).map(|j| j.id).collect()
}

/// How long to wait before trying again after the `n`th failure in a row: 1, 2, 4, 8, 16 minutes.
pub fn retry_delay(n: i64) -> i64 {
    60_000_i64 << (n - 1).clamp(0, 4)
}

/// A state in plain words, for the screen.
pub fn label(state: &str) -> &str {
    match state {
        QUEUED => "Waiting to start",
        RUNNING => "Working",
        WAITING_RETRY => "Waiting to try again",
        AWAITING_APPROVAL => "Needs your OK",
        AWAITING_ANSWER => "Has a question",
        PAUSED => "Paused",
        NEEDS_REVIEW => "Needs a check",
        COMPLETED => "Done",
        FAILED => "Couldn't finish",
        CANCELLED => "Stopped",
        WAITING_HELPERS => "Waiting for its helpers",
        other => other,
    }
}

/// What [`summary`] needs to know about a mission.
#[derive(Clone, Copy, Debug)]
pub struct Brief<'a> {
    /// Its state.
    pub state: &'a str,
    /// Whether it's an agent or helper (those show inside their mission).
    pub has_parent: bool,
    /// When it last changed.
    pub updated_at: i64,
}

/// "1 working · 1 needs you · 1 done" for the strip on the Atlas tab (done counts only the last day's).
pub fn summary(jobs: &[Brief<'_>], now: i64) -> String {
    let working = jobs
        .iter()
        .filter(|j| !j.has_parent && matches!(j.state, RUNNING | QUEUED | WAITING_RETRY | WAITING_HELPERS))
        .count();
    let waiting = jobs.iter().filter(|j| WAITING_ON_USER.contains(&j.state)).count();
    let paused = jobs.iter().filter(|j| j.state == PAUSED).count();
    let done = jobs.iter().filter(|j| j.state == COMPLETED && now - j.updated_at < 24 * 3_600_000).count();
    let mut parts = Vec::new();
    if working > 0 {
        parts.push(format!("{working} working"));
    }
    if waiting > 0 {
        parts.push(format!("{waiting} need{} you", if waiting == 1 { "s" } else { "" }));
    }
    if paused > 0 {
        parts.push(format!("{paused} paused"));
    }
    if done > 0 {
        parts.push(format!("{done} done"));
    }
    parts.join(" · ")
}

/// The share a helper bot gets when its parent hands it work (`delegate`): half of what the parent has left, within
/// the helper limits. `max_calls` / `max_ms` are the parent's own caps (0: none, so the defaults).
pub fn child_budget(max_calls: i64, tool_calls: i64, max_ms: i64, work_ms: i64) -> (i64, i64) {
    let calls_of = if max_calls > 0 { max_calls } else { MAX_TOOL_CALLS };
    let ms_of = if max_ms > 0 { max_ms } else { MAX_WORK_MS };
    // floor division, as both originals (Kotlin's / on whole numbers, JavaScript's Math.floor)
    let calls = (calls_of - tool_calls).div_euclid(2).clamp(8, CHILD_MAX_CALLS);
    let ms = (ms_of - work_ms).div_euclid(2).clamp(3 * 60_000, CHILD_MAX_MS);
    (calls, ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w<'a>(id: &'a str, state: &'a str, created_at: i64) -> Waiting<'a> {
        Waiting { id, state, created_at, retry_at: 0 }
    }

    #[test]
    fn moves_follow_the_rules() {
        assert!(can_move(QUEUED, RUNNING));
        assert!(can_move(RUNNING, AWAITING_APPROVAL));
        assert!(!can_move(AWAITING_APPROVAL, COMPLETED), "can't jump from waiting for an OK straight to done");
        assert!(can_move(AWAITING_APPROVAL, QUEUED));
        assert!(!can_move(COMPLETED, RUNNING), "a finished job stays finished");
        assert!(!can_move(COMPLETED, CANCELLED));
        assert!(!can_move(PAUSED, RUNNING));
        assert!(can_move(PAUSED, QUEUED) && can_move(PAUSED, CANCELLED));
        assert!(can_move(WAITING_HELPERS, QUEUED) && !can_move(WAITING_HELPERS, RUNNING));
        for f in FINAL {
            for s in ALL {
                assert!(!can_move(f, s));
            }
        }
    }

    #[test]
    fn recovery_never_replays_an_uncertain_action() {
        assert_eq!(recover(RUNNING, true), NEEDS_REVIEW);
        assert_eq!(recover(RUNNING, false), QUEUED);
        for s in ALL.iter().filter(|s| **s != RUNNING) {
            assert_eq!(recover(s, true), *s);
        }
    }

    #[test]
    fn at_most_two_at_once_oldest_first() {
        let jobs = [w("c", QUEUED, 30), w("a", QUEUED, 10), w("b", QUEUED, 20), w("d", PAUSED, 40)];
        assert_eq!(to_start(&jobs, 100, MAX_RUNNING), ["a", "b"]);
        let mut one = jobs.to_vec();
        one.push(w("r", RUNNING, 5));
        assert_eq!(to_start(&one, 100, MAX_RUNNING), ["a"]);
        let retry = [Waiting { id: "w", state: WAITING_RETRY, created_at: 1, retry_at: 500 }];
        assert!(to_start(&retry, 100, MAX_RUNNING).is_empty());
        assert_eq!(to_start(&retry, 600, MAX_RUNNING), ["w"]);
        // the PC's test: c, a, b queued and one running → only a
        let pc = [w("c", QUEUED, 30), w("a", QUEUED, 10), w("b", QUEUED, 20), w("r", RUNNING, 1)];
        assert_eq!(to_start(&pc, 100, MAX_RUNNING), ["a"]);
    }

    #[test]
    fn retry_waits_grow_and_stop() {
        assert_eq!(retry_delay(1), 60_000);
        assert_eq!(retry_delay(2), 120_000);
        assert_eq!(retry_delay(5), 16 * 60_000);
        assert_eq!(retry_delay(9), 16 * 60_000);
        assert_eq!(retry_delay(0), 60_000);
    }

    #[test]
    fn summary_for_the_strip() {
        let now = 10_000_000;
        let b = |state, updated_at| Brief { state, has_parent: false, updated_at };
        assert_eq!(
            summary(&[b(RUNNING, 1), b(AWAITING_APPROVAL, 1), b(COMPLETED, now - 1000)], now),
            "1 working · 1 needs you · 1 done"
        );
        assert_eq!(summary(&[], now), "");
        assert_eq!(summary(&[b(RUNNING, 0), b(COMPLETED, 99)], 100), "1 working · 1 done");
    }

    #[test]
    fn bots_keep_going_until_done() {
        assert!(!text_ends_job(0, false), "a bot that did work and then talks hasn't finished");
        assert!(!text_ends_job(1, false));
        assert!(text_ends_job(2, false));
        assert!(text_ends_job(0, true));
        assert!(remind_open_steps(2, false, false));
        assert!(!remind_open_steps(2, true, false), "only once");
        assert!(!remind_open_steps(0, false, false));
        assert!(!remind_open_steps(3, false, true));
        assert!(open_steps_reminder(1).starts_with("1 step of your plan isn't ticked off. Do it now"));
        assert!(open_steps_reminder(2).starts_with("2 steps of your plan aren't ticked off. Do them now"));
    }

    #[test]
    fn a_helper_gets_half_of_what_is_left() {
        assert_eq!(child_budget(0, 0, 0, 0), (30, 10 * 60_000));
        assert_eq!(child_budget(20, 10, 4 * 60_000, 0), (8, 3 * 60_000));
        assert_eq!(child_budget(40, 10, 0, 0), (15, 10 * 60_000));
        assert_eq!(label(WAITING_HELPERS), "Waiting for its helpers");
    }
}
