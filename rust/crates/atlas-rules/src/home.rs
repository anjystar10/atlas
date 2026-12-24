//! # What Home puts first
//!
//! The first page since 0.12.5 is a greeting and a short list: what waits for you, then what is due, then what got
//! finished (`homelist.js`). What waits for you is never left out, however much there is. `tools/mind-fixtures.json`
//! (`home`) holds this and the PC's JavaScript to the same answers.

use crate::js;

/// The most of a request a card shows before Allow has to show it whole (`allowsize.js`).
pub const SHOWN: usize = 100;
/// How long the list is, unless more than that waits for you.
pub const MAX: usize = 4;

const DAY: f64 = 86_400_000.0;

/// Where a job stands, as far as Home cares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It waits for your OK on `what`; `token` names the request.
    Approval {
        /// What it wants to do.
        what: String,
        /// The request, by its own id: Allow answers this one and no other.
        token: String,
    },
    /// It waits for your answer.
    Question(String),
    /// You should check what it did.
    Check,
    /// Finished.
    Done,
    /// Anything else: not Home's business.
    Other,
}

/// A bot's job.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// Its id.
    pub id: String,
    /// It helps another job: not one of its own.
    pub helper: bool,
    /// The bot's name; empty: "A bot".
    pub who: String,
    /// What it is for.
    pub goal: String,
    /// Where it stands.
    pub stand: Stand,
    /// When it last changed, in milliseconds.
    pub updated_at: f64,
}

/// A reminder or task that is still open.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    /// Its id.
    pub id: String,
    /// What it is.
    pub title: String,
    /// When it starts, in milliseconds; `None`: no time.
    pub start_at: Option<f64>,
}

/// What a line of Home is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Waits for your OK.
    Approval,
    /// Waits for your answer.
    Question,
    /// Needs you to check it.
    Check,
    /// Its time has passed.
    Late,
    /// Within a day.
    Due,
    /// Got finished.
    Done,
}

impl Kind {
    /// The PC's word for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approval => "approval",
            Self::Question => "question",
            Self::Check => "check",
            Self::Late => "late",
            Self::Due => "due",
            Self::Done => "done",
        }
    }

    /// It needs you: the only lines that may be gold.
    #[must_use]
    pub fn needs_you(self) -> bool {
        matches!(self, Self::Approval | Self::Question | Self::Check)
    }
}

/// A line of Home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What it is.
    pub kind: Kind,
    /// The job's or the task's id.
    pub id: String,
    /// What to show, cut to [`SHOWN`].
    pub title: String,
    /// Who, or when.
    pub note: String,
    /// For an approval: the request.
    pub token: String,
    /// The title isn't all of it: Allow has to show it whole first.
    pub cut: bool,
}

fn clean(s: &str) -> String {
    s.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Cut to [`SHOWN`], with a mark; and whether it was.
fn clip(s: &str) -> (String, bool) {
    let t = clean(s);
    if js::len(&t) <= SHOWN {
        return (t, false);
    }
    (format!("{}…", js::take(&t, SHOWN - 1).trim_end_matches(js::is_space)), true)
}

/// Home's list at `now`. `when`: a time, in words. What waits for you is always there; the rest fills up to `max`.
#[must_use]
pub fn items(jobs: &[Job], tasks: &[Task], now: f64, max: usize, when: impl Fn(f64) -> String) -> Vec<Item> {
    let top = || jobs.iter().filter(|j| !j.helper);
    let line = |kind, id: &str, words: &str, note: String, token: &str| {
        let (title, cut) = clip(words);
        Item { kind, id: id.to_owned(), title, note, token: token.to_owned(), cut }
    };
    let who = |j: &Job| if j.who.is_empty() { "A bot".to_owned() } else { j.who.clone() };

    let mut waiting: Vec<(&Job, Item)> = top()
        .filter_map(|j| {
            let item = match &j.stand {
                Stand::Approval { what, token } => {
                    line(Kind::Approval, &j.id, what, format!("{} is waiting for your OK", who(j)), token)
                }
                Stand::Question(q) => {
                    let q = if q.is_empty() { "It has a question" } else { q };
                    line(Kind::Question, &j.id, q, format!("{} is asking", who(j)), "")
                }
                Stand::Check => line(Kind::Check, &j.id, &j.goal, format!("{} needs you to check this", who(j)), ""),
                Stand::Done | Stand::Other => return None,
            };
            Some((j, item))
        })
        .collect();
    waiting.sort_by(|a, b| a.0.updated_at.total_cmp(&b.0.updated_at));

    let mut open: Vec<(f64, &Task)> =
        tasks.iter().filter_map(|t| Some((t.start_at.filter(|at| at.is_finite() && *at < now + DAY)?, t))).collect();
    open.sort_by(|a, b| a.0.total_cmp(&b.0));
    let open = open
        .into_iter()
        .map(|(at, t)| line(if at <= now { Kind::Late } else { Kind::Due }, &t.id, &t.title, when(at), ""));

    let mut done: Vec<&Job> = top().filter(|j| j.stand == Stand::Done && now - j.updated_at < DAY / 2.0).collect();
    done.sort_by(|a, b| b.updated_at.total_cmp(&a.updated_at));
    let done = done.into_iter().map(|j| line(Kind::Done, &j.id, &j.goal, format!("{} finished", who(j)), ""));

    let room = max.saturating_sub(waiting.len());
    waiting.into_iter().map(|(_, i)| i).chain(open.chain(done).take(room)).collect()
}

/// The line under the greeting: how many there are, in words.
#[must_use]
pub fn count_line(n: usize) -> String {
    const WORDS: [&str; 7] = [
        "Nothing needs you.",
        "One thing.",
        "Two things.",
        "Three things.",
        "Four things.",
        "Five things.",
        "Six things.",
    ];
    WORDS.get(n).map_or_else(|| format!("{n} things."), |w| (*w).to_owned())
}
