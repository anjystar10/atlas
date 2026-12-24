//! # The terminal's lines, drawn
//!
//! The shell owns the HUD's terminal: the pane, the input, the commands, and the list of lines (`Term.lines`, each a
//! kind and its text). This screen only draws them (docs/rewrite/phase-7.md "The terminal"), the way hud.js does:
//!
//! - `you ›` in amber and `atlas ›` in ice, as part of the line, so a long line wraps back to the left edge;
//! - Atlas's replies as Markdown, one line per paragraph, list item or heading (hud.css shows them inline, in the
//!   terminal's colours: links ice, code lilac), without the chat's cards of rows;
//! - everything else exactly as typed, spaces kept (`/status` and `/bots` line their columns up with spaces).
//!
//! Each line becomes a [`TermRow`] lazily (a `MapModel` over the shell's list): converted when it's first drawn, not
//! when it arrives, and only once while it stays on screen. The shell's 500-line cap applies as it is.

use std::cell::RefCell;
use std::process::Child;
use std::rc::Rc;

use slint::{Color, ComponentHandle, MapModel, ModelRc, StyledText};

use super::chat::blocks::{self, Block};
use crate::services::Event;
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, Hud, Term, TermLine, TermRow, TerminalData, Theme};

/// The terminal screen, for the shell to attach.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(TerminalScreen { wired: RefCell::new(None), opened: Rc::default() })
}

struct TerminalScreen {
    /// The shell's list of lines we're drawing, and the prompt colours the rows were made with.
    wired: RefCell<Option<(ModelRc<TermLine>, Prompts)>>,
    opened: Rc<RefCell<Vec<Child>>>,
}

/// The colours of the two prompts, as `#rrggbb` for the line's markup.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Prompts {
    you: String,
    atlas: String,
}

fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
}

impl Screen for TerminalScreen {
    fn id(&self) -> &'static str {
        "terminal"
    }

    fn attach(&self, ui: &AppWindow, _ctx: &Ctx) {
        let opened = self.opened.clone();
        ui.global::<TerminalData>().on_open_link(move |url| {
            super::chat::open_web_link(&mut opened.borrow_mut(), &url);
        });
        self.wire(ui);
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        if matches!(event, Event::All | Event::Terminal(_) | Event::Chat) {
            self.wire(ui);
        }
    }
}

impl TerminalScreen {
    /// Draws the shell's list of lines (again, if the shell replaced it or the theme's colours changed).
    fn wire(&self, ui: &AppWindow) {
        let lines = ui.global::<Term>().get_lines();
        // `you ›` is in the theme's accent (hud.css --h-alert), `atlas ›` in the HUD's ice
        let prompts =
            Prompts { you: hex(ui.global::<Theme>().get_accent_ink()), atlas: hex(ui.global::<Hud>().get_ice()) };
        if self.wired.borrow().as_ref().is_some_and(|(l, p)| *l == lines && *p == prompts) {
            return;
        }
        let p = prompts.clone();
        let rows = MapModel::new(lines.clone(), move |l: TermLine| row(&l.kind, &l.text, &p));
        ui.global::<TerminalData>().set_rows(ModelRc::new(rows));
        *self.wired.borrow_mut() = Some((lines, prompts));
    }
}

/// One line of the terminal as drawn.
fn row(kind: &str, text: &str, prompts: &Prompts) -> TermRow {
    let src = source(kind, text, prompts);
    let styled = StyledText::from_markdown(&src).unwrap_or_else(|_| StyledText::from_plain_text(text));
    TermRow { kind: kind.into(), text: styled, plain: text.into() }
}

/// Text shown exactly as typed: punctuation escaped, and the spaces that start a line kept (Markdown would drop them;
/// a no-break space it keeps).
fn verbatim(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let body = line.trim_start_matches(' ');
            let lead = line.len() - body.len();
            format!("{}{}", "\u{a0}".repeat(lead), blocks::escape_all(body))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn prompt(word: &str, color: &str) -> String {
    format!("<font color=\"{color}\">{word} ›</font>\u{a0} ")
}

/// The Markdown source of a line.
fn source(kind: &str, text: &str, prompts: &Prompts) -> String {
    match kind {
        "you" => prompt("you", &prompts.you) + &verbatim(text),
        "atlas" => prompt("atlas", &prompts.atlas) + &reply(text),
        _ => verbatim(text),
    }
}

/// A reply in the terminal: each paragraph, item, heading or row of a table on a line of its own; code in lilac.
fn reply(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for b in blocks::parse_markdown(text) {
        match b {
            Block::Para(t) => lines.push(t),
            Block::Heading { text, .. } => lines.push(format!("**{text}**")),
            Block::Item { marker, sub, text } => {
                let indent = if sub { "\u{a0}\u{a0}\u{a0}\u{a0}" } else { "\u{a0}\u{a0}" };
                lines.push(format!("{indent}{} {text}", blocks::escape_all(&marker)));
            }
            Block::Quote(t) => lines.push(format!("│ *{t}*")),
            Block::Code { code, .. } => {
                for l in code.split('\n') {
                    lines.push(format!("<font color=\"#e9d8ff\">{}</font>", verbatim(l)));
                }
            }
            Block::Table { head, rows } => {
                lines.push(head.join(" · "));
                lines.extend(rows.iter().map(|r| r.join(" · ")));
            }
            Block::Rule => lines.push("———".into()),
            Block::Rows(rows) => {
                lines.extend(
                    rows.iter().map(|r| format!("{}: {}", blocks::escape_all(&r.key), blocks::escape_all(&r.value))),
                );
            }
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prompts() -> Prompts {
        Prompts { you: "#efc77c".into(), atlas: "#9fe8ff".into() }
    }

    fn ok(src: &str) -> bool {
        StyledText::from_markdown(src).is_ok()
    }

    #[test]
    fn prompts_are_part_of_the_line() {
        let src = source("you", "what is the state of VR right now", &prompts());
        assert!(src.starts_with("<font color=\"#efc77c\">you ›</font>"));
        assert!(ok(&src), "{src}");
        let reply = source("atlas", "Meta still dominates: the **Quest 3S** at $299.", &prompts());
        assert!(reply.contains("**Quest 3S**"));
        assert!(ok(&reply), "{reply}");
    }

    #[test]
    fn command_output_keeps_its_columns_and_its_characters() {
        let bots =
            "demo-r  RESEARCH // ACTIVE           01:51  Research the state of VR in 2026\n  · step <one> & *two*";
        let src = source("sys", bots, &prompts());
        assert!(ok(&src), "{src}");
        let styled = StyledText::from_markdown(&src).unwrap_or_default();
        assert_eq!(styled, StyledText::from_markdown(&verbatim(bots)).unwrap_or_default());
        assert!(src.contains("\u{a0}\u{a0}· step \\<one\\> \\& \\*two\\*"));
    }

    #[test]
    fn a_reply_with_every_block_parses() {
        let src = source("atlas", super::super::chat::stream_mock::LONG_REPLY, &prompts());
        assert!(ok(&src), "{src}");
        assert!(src.contains("<font color=\"#e9d8ff\">"));
    }
}
