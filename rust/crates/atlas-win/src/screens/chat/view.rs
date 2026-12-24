//! # What each message looks like on screen
//!
//! The conversation comes from the chat service as plain [`Message`]s. This module works out, for each one, what the
//! chat draws (app.js `messageView`): your words in a bubble; Atlas's reply cut into blocks; its steps as at most
//! three receipts plus "and N more"; the small line under it (which brain answered, or what it's doing while it
//! writes); whether the Copy / Remember / Ask Again actions make sense yet; and "Thinking…" while no words have come.
//!
//! It's pure: the same message in the same situation always gives the same [`RowView`], so the screen can compare
//! views and touch only what changed (while a reply streams, that's one block of one message).

use super::blocks::{self, Block};
use crate::services::Message;

/// How many of the newest messages the page shows (store.js `CHAT_SAVED`: what a restart keeps, and what a page
/// that stays fast for days can hold).
pub const SHOWN: usize = 240;

/// How many receipts show before "and N more ›".
pub const RECEIPTS: usize = 3;

/// The situation a message is drawn in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowCtx {
    /// It's the newest message.
    pub last: bool,
    /// Atlas is answering.
    pub busy: bool,
    /// What Atlas is doing right now ("Searching the web"), if the service says.
    pub status: Option<String>,
    /// While the reply flows in: how many bytes of its text are on screen.
    pub shown: Option<usize>,
    /// There's a question at or before this message to ask again.
    pub again: bool,
}

/// One message as drawn.
#[allow(clippy::struct_excessive_bools)] // independent facts about one row, each its own property in the UI
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowView {
    /// Yours.
    pub user: bool,
    /// The words on screen (all of them, or as far as they've flowed in).
    pub text: String,
    /// Atlas's words as blocks.
    pub blocks: Vec<Block>,
    /// The first [`RECEIPTS`] steps.
    pub steps: Vec<String>,
    /// How many steps beyond those.
    pub more_steps: usize,
    /// The line under the reply.
    pub tag: String,
    /// Still being written.
    pub working: bool,
    /// "Thinking" (with moving dots) while there are no words yet.
    pub thinking: String,
    /// The reply is an error, in words.
    pub error: bool,
    /// Ask Again is offered.
    pub again: bool,
}

/// What Atlas is doing, or "Thinking" / "Working" when the service doesn't say.
fn status_or(status: Option<&str>, default: &str) -> String {
    status.filter(|s| !s.trim().is_empty()).unwrap_or(default).to_owned()
}

/// The view of one message (app.js `messageView`).
#[must_use]
pub fn view(m: &Message, ctx: &RowCtx) -> RowView {
    if m.user {
        return RowView {
            user: true,
            text: m.text.clone(),
            again: ctx.again && !m.text.is_empty(),
            ..RowView::default()
        };
    }
    // the reply being written: the newest message while Atlas answers, or while its words are still flowing in
    let working = ctx.last && (ctx.busy || ctx.shown.is_some());
    let text = match ctx.shown {
        Some(n) => m.text[..super::reveal::settle(&m.text, n)].to_owned(),
        None => m.text.clone(),
    };
    let blocks = if working { blocks::parse(&steady(&text)) } else { blocks::parse(&text) };
    let error = m.source == "error";
    let tag = if working && !text.is_empty() {
        format!("{}…", status_or(ctx.status.as_deref(), "Working"))
    } else if error || m.source == "Atlas" || working {
        String::new()
    } else {
        m.source.clone()
    };
    RowView {
        user: false,
        blocks,
        steps: m.steps.iter().take(RECEIPTS).cloned().collect(),
        more_steps: m.steps.len().saturating_sub(RECEIPTS),
        tag,
        working,
        thinking: if text.is_empty() && working { status_or(ctx.status.as_deref(), "Thinking") } else { String::new() },
        error,
        again: ctx.again && !text.is_empty() && !working,
        text,
    }
}

/// The row that stands for Atlas's answer before its first word exists (the service adds the reply's message only
/// when words come; the Electron app adds an empty one at once).
#[must_use]
pub fn thinking(status: Option<&str>) -> RowView {
    RowView { working: true, thinking: status_or(status, "Thinking"), ..RowView::default() }
}

/// A reply still being written, steadied: Markdown left open on its last line is closed for now, so the line
/// doesn't flash its stars before they become bold. Inside an open code fence nothing is touched.
fn steady(text: &str) -> String {
    let (head, last) = text.rsplit_once('\n').map_or(("", text), |(h, l)| (h, l));
    let fences = head.lines().filter(|l| l.trim_start().starts_with("```")).count();
    if fences % 2 == 1 || last.trim_start().starts_with("```") {
        return text.to_owned();
    }
    let closed = blocks::close_open_marks(last);
    if head.is_empty() { closed } else { format!("{head}\n{closed}") }
}

/// Whether each message has a question at or before it (Ask Again sends the latest one up to there).
#[must_use]
pub fn questions(messages: &[Message]) -> Vec<bool> {
    let mut seen = false;
    messages
        .iter()
        .map(|m| {
            seen |= m.user && !m.text.trim().is_empty();
            seen
        })
        .collect()
}

/// The question Ask Again sends for message `i`: the message itself if it's yours, or the newest of yours before it.
#[must_use]
pub fn question_for(messages: &[Message], i: usize) -> Option<String> {
    messages.get(..=i)?.iter().rev().find(|m| m.user && !m.text.trim().is_empty()).map(|m| m.text.clone())
}

/// The space above each block, as the Electron app's CSS margins collapse (the larger of the one above's bottom
/// margin and this one's top margin).
#[must_use]
pub fn gaps(blocks: &[Block]) -> Vec<f32> {
    let kind = |b: &Block| match b {
        Block::Para(_) => (0.0, 12.0),
        Block::Heading { .. } => (20.0, 8.0),
        Block::Item { .. } => (4.0, 4.0),
        Block::Code { .. } => (10.0, 10.0),
        Block::Quote(_) | Block::Table { .. } => (12.0, 12.0),
        Block::Rule => (14.0, 14.0),
        Block::Rows(_) => (10.0, 2.0),
    };
    let item = |b: Option<&Block>| matches!(b, Some(Block::Item { .. }));
    (0..blocks.len())
        .map(|i| {
            if i == 0 {
                return 0.0;
            }
            let (top, _) = kind(&blocks[i]);
            let (_, bottom) = kind(&blocks[i - 1]);
            // a list's own margins (6 above, 10 below) around its items' 4
            let top = if item(blocks.get(i)) && !item(blocks.get(i - 1)) { 6.0 } else { top };
            let bottom = if item(blocks.get(i - 1)) && !item(blocks.get(i)) { 10.0 } else { bottom };
            f32::max(top, bottom)
        })
        .collect()
}

/// Each column's share of a table's width, by its longest cell, within reason. They add up to 1, so the header and
/// every row line up.
#[must_use]
pub fn widths(head: &[String], rows: &[Vec<String>]) -> Vec<f32> {
    let room: Vec<f32> = (0..head.len())
        .map(|c| {
            let longest = std::iter::once(head.get(c))
                .chain(rows.iter().map(|r| r.get(c)))
                .flatten()
                .map(|s| blocks::plain(s).chars().count())
                .max()
                .unwrap_or(0);
            #[allow(clippy::cast_precision_loss)]
            let w = longest.clamp(4, 40) as f32;
            w
        })
        .collect();
    let all: f32 = room.iter().sum();
    room.iter().map(|w| w / all).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas(text: &str) -> Message {
        Message { user: false, text: text.into(), source: "Gemini".into(), steps: vec![] }
    }

    fn you(text: &str) -> Message {
        Message { user: true, text: text.into(), source: String::new(), steps: vec![] }
    }

    #[test]
    fn a_finished_reply_shows_its_source_and_its_actions() {
        let v = view(&atlas("Hello"), &RowCtx { last: true, again: true, ..RowCtx::default() });
        assert_eq!(v.tag, "Gemini");
        assert!(!v.working && v.again && v.thinking.is_empty());
        assert_eq!(v.blocks, vec![Block::Para("Hello".into())]);
    }

    #[test]
    fn a_reply_being_written_says_what_atlas_is_doing_and_offers_nothing_yet() {
        let ctx = RowCtx {
            last: true,
            busy: true,
            status: Some("Searching the web".into()),
            again: true,
            ..RowCtx::default()
        };
        let v = view(&atlas("Half a sen"), &ctx);
        assert_eq!(v.tag, "Searching the web…");
        assert!(v.working && !v.again);
        let empty = view(&atlas(""), &RowCtx { status: None, ..ctx });
        assert_eq!(empty.thinking, "Thinking");
        assert_eq!(empty.tag, "");
    }

    #[test]
    fn only_what_has_flowed_in_is_shown_and_open_bold_is_closed_for_now() {
        let ctx = RowCtx { last: true, busy: true, shown: Some(10), ..RowCtx::default() };
        let v = view(&atlas("It's **really** good"), &ctx);
        assert_eq!(v.text, "It's **rea");
        assert_eq!(v.blocks, vec![Block::Para("It's **rea**".into())]);
        // once Atlas has finished, the rest still flows in, and the row counts as being written until it has
        let after = view(&atlas("It's **really** good"), &RowCtx { busy: false, ..ctx });
        assert!(after.working);
    }

    #[test]
    fn errors_and_atlas_itself_have_no_source_line() {
        let mut e = atlas("I couldn't reach Gemini.");
        e.source = "error".into();
        let v = view(&e, &RowCtx::default());
        assert!(v.error && v.tag.is_empty());
        let mut a = atlas("Done.");
        a.source = "Atlas".into();
        assert!(view(&a, &RowCtx::default()).tag.is_empty());
    }

    #[test]
    fn three_receipts_then_the_rest_counted() {
        let mut m = atlas("Done");
        m.steps = (1..=5).map(|i| format!("Step {i}")).collect();
        let v = view(&m, &RowCtx::default());
        assert_eq!(v.steps.len(), 3);
        assert_eq!(v.more_steps, 2);
    }

    #[test]
    fn ask_again_finds_the_question() {
        let msgs = vec![atlas("Hi, I'm Atlas"), you("what's the time"), atlas("Six"), you("  "), atlas("?")];
        assert_eq!(questions(&msgs), vec![false, true, true, true, true]);
        assert_eq!(question_for(&msgs, 0), None);
        assert_eq!(question_for(&msgs, 2).as_deref(), Some("what's the time"));
        assert_eq!(question_for(&msgs, 4).as_deref(), Some("what's the time"));
        assert_eq!(question_for(&msgs, 9), None);
    }

    #[test]
    fn a_code_fence_being_written_is_left_alone() {
        assert_eq!(steady("```rust\nlet a = `b"), "```rust\nlet a = `b");
        assert_eq!(steady("Run `cargo"), "Run `cargo`");
    }

    #[test]
    fn margins_collapse_as_in_css() {
        let b = blocks::parse("Para\n\n- a\n- b\n\n## Head\nText");
        assert_eq!(gaps(&b), vec![0.0, 12.0, 4.0, 20.0, 8.0]);
    }

    #[test]
    fn columns_get_room_by_their_longest_cell() {
        let w = widths(&["A".into(), "Name".into()], &[vec!["1".into(), "**A much longer cell**".into()]]);
        assert_eq!(w, vec![4.0 / 22.0, 18.0 / 22.0]);
    }
}
