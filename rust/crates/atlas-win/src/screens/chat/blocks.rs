//! # A reply, cut into the blocks the chat draws
//!
//! Atlas writes its replies in Markdown. The Electron app turns them into HTML (`desktop/renderer/md.js`): headings,
//! lists, quotes, tables, code boxes with a Copy button, rules, and inside every line bold, italics, inline code and
//! links. Before that, a run of times or labels becomes a card of rows (`uishape.js`, here [`super::shape`]).
//!
//! Slint draws text in two ways: `Text` (one style, any line height) and `StyledText` (bold, italics, code and links
//! inside the text, from a subset of Markdown, but no headings, quotes, tables or code blocks). So the reply is cut
//! here, line by line exactly as md.js does it, into [`Block`]s: each block is drawn by its own small component, and
//! the text inside a paragraph, a list item or a table cell stays inline Markdown for `StyledText`.
//!
//! [`inline_source`] prepares that inline Markdown so it means what md.js shows: anything that looks like HTML is
//! shown as typed (md.js escapes it), bare web addresses become links, and a line can never turn into a block on its
//! own (a "1986." at the start of a line stays a year, not a list). The result always parses; the screen falls back to
//! plain text if it somehow doesn't.

use super::shape::{self, Row, Segment};

/// A piece of a reply, drawn by its own component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A paragraph: lines of inline Markdown, joined by `\n` (each line its own line on screen, as md.js's `<br>`).
    Para(String),
    /// A heading, level 2–4 (md.js shifts `#` down one: `#` is drawn as h2).
    Heading {
        /// 2, 3 or 4.
        level: u8,
        /// Inline Markdown.
        text: String,
    },
    /// A list item.
    Item {
        /// "•" or "3.".
        marker: String,
        /// Indented under the previous item.
        sub: bool,
        /// Inline Markdown.
        text: String,
    },
    /// A quoted line.
    Quote(String),
    /// A code block: shown as written, in the monospace font, with a Copy button.
    Code {
        /// The language after the fence ("rust"), or empty.
        lang: String,
        /// The code.
        code: String,
    },
    /// A table: the header and the rows, each a list of cells (inline Markdown).
    Table {
        /// The header's cells.
        head: Vec<String>,
        /// The body's rows.
        rows: Vec<Vec<String>>,
    },
    /// A horizontal rule.
    Rule,
    /// A card of rows (times or labels).
    Rows(Vec<Row>),
}

/// The blocks of a whole reply: first the cards of rows, then Markdown for the prose between them.
#[must_use]
pub fn parse(text: &str) -> Vec<Block> {
    let text = text.replace("\r\n", "\n");
    let mut out = Vec::new();
    for seg in shape::split(&text, 3) {
        match seg {
            Segment::Rows(rows) => out.push(Block::Rows(rows)),
            Segment::Text(t) => markdown(&t, &mut out),
        }
    }
    out
}

/// The blocks of Markdown alone, without cards of rows (the terminal draws replies this way, as hud.js does).
#[must_use]
pub fn parse_markdown(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    markdown(&text.replace("\r\n", "\n"), &mut out);
    out
}

/// Every ASCII punctuation mark escaped: text that must show exactly as typed inside Markdown.
#[must_use]
pub fn escape_all(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `^\s*```\s*([\w+-]*)\s*$`: an opening fence and its language.
fn fence_open(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("```")?;
    let lang = rest.trim();
    lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '+' || c == '-').then(|| lang.to_owned())
}

/// `^\s{0,3}(#{1,6})\s+(.*)$`.
fn heading(line: &str) -> Option<(usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let s = &line[indent..];
    let hashes = s.len() - s.trim_start_matches('#').len();
    let rest = &s[hashes..];
    if !(1..=6).contains(&hashes) || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((hashes, rest.trim_start()))
}

/// `^\s*([-*_])(\s*\1){2,}\s*$`.
fn rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next() else { return false };
    matches!(first, '-' | '*' | '_') && marks.clone().count() >= 2 && marks.all(|c| c == first)
}

/// `^(\s*)[-*•+]\s+(.*)$`: an unordered item, with its indent.
fn bullet(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start();
    let indent = line.len() - t.len();
    let rest = t.strip_prefix(['-', '*', '•', '+'])?;
    rest.starts_with(char::is_whitespace).then(|| (indent, rest.trim_start()))
}

/// `^(\s*)(\d{1,3})[.)]\s+(.*)$`: an ordered item, with its number.
fn numbered(line: &str) -> Option<(u32, &str)> {
    let t = line.trim_start();
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=3).contains(&digits) {
        return None;
    }
    let rest = t[digits..].strip_prefix(['.', ')'])?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((t[..digits].parse().ok()?, rest.trim_start()))
}

/// A table's divider line: `^\s*\|?\s*:?-{2,}`.
fn divider(line: &str) -> bool {
    let t = line.trim_start();
    let t = t.strip_prefix('|').unwrap_or(t).trim_start();
    let t = t.strip_prefix(':').unwrap_or(t);
    t.starts_with("--")
}

fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(|c| inline_source(c.trim())).collect()
}

#[derive(PartialEq)]
enum List {
    None,
    Bullets,
    Numbers(u32),
}

/// md.js `renderMarkdown`, as blocks.
fn markdown(src: &str, out: &mut Vec<Block>) {
    let lines: Vec<&str> = src.split('\n').collect();
    let mut para: Vec<String> = Vec::new();
    let mut list = List::None;
    let flush = |para: &mut Vec<String>, out: &mut Vec<Block>| {
        if !para.is_empty() {
            out.push(Block::Para(para.join("\n")));
            para.clear();
        }
    };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(lang) = fence_open(line) {
            flush(&mut para, out);
            list = List::None;
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && lines[i].trim() != "```" {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push(Block::Code { lang, code: code.join("\n") });
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut para, out);
            list = List::None;
            i += 1;
            continue;
        }
        if let Some((hashes, text)) = heading(line) {
            flush(&mut para, out);
            list = List::None;
            let level = u8::try_from((hashes + 1).min(4)).unwrap_or(4);
            out.push(Block::Heading { level, text: inline_source(text.trim_end().trim_end_matches('#').trim_end()) });
            i += 1;
            continue;
        }
        if rule(line) {
            flush(&mut para, out);
            list = List::None;
            out.push(Block::Rule);
            i += 1;
            continue;
        }
        if let Some(q) = line.trim_start().strip_prefix('>') {
            flush(&mut para, out);
            list = List::None;
            out.push(Block::Quote(inline_source(q.strip_prefix(' ').unwrap_or(q))));
            i += 1;
            continue;
        }
        if line.trim_start().starts_with('|') && lines.get(i + 1).is_some_and(|l| divider(l)) {
            flush(&mut para, out);
            list = List::None;
            let head = cells(line);
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                rows.push(cells(lines[i]));
                i += 1;
            }
            out.push(Block::Table { head, rows });
            continue;
        }
        if let Some((indent, text)) = bullet(line) {
            flush(&mut para, out);
            list = List::Bullets;
            out.push(Block::Item { marker: "•".into(), sub: indent >= 2, text: inline_source(text) });
            i += 1;
            continue;
        }
        if let Some((n, text)) = numbered(line) {
            flush(&mut para, out);
            // a list goes on counting from where it started, whatever the next lines' own numbers say
            let n = match list {
                List::Numbers(prev) => prev + 1,
                _ => n,
            };
            list = List::Numbers(n);
            out.push(Block::Item { marker: format!("{n}."), sub: false, text: inline_source(text) });
            i += 1;
            continue;
        }
        list = List::None;
        para.push(inline_source(line.trim()));
        i += 1;
    }
    flush(&mut para, out);
}

/// Where code spans are in a line: byte ranges, backticks included (a run of n backticks closed by a run of n).
fn code_spans(s: &str) -> Vec<(usize, usize)> {
    let b = s.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let n = b[i..].iter().take_while(|&&c| c == b'`').count();
        let mut j = i + n;
        let mut closed = None;
        while j < b.len() {
            if b[j] == b'`' {
                let m = b[j..].iter().take_while(|&&c| c == b'`').count();
                if m == n {
                    closed = Some(j + m);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        match closed {
            Some(end) => {
                spans.push((i, end));
                i = end;
            }
            None => i += n,
        }
    }
    spans
}

/// Markdown links already written as `[text](http…)`: byte ranges.
fn link_spans(s: &str, code: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let in_code = |i: usize| code.iter().any(|&(a, b)| i >= a && i < b);
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(off) = s[from..].find("](http") {
        let close = from + off;
        let Some(open) = s[..close].rfind('[') else {
            from = close + 2;
            continue;
        };
        let Some(end) = s[close + 2..].find([')', ' ']).map(|e| close + 2 + e) else { break };
        if s.as_bytes()[end] == b')' && !in_code(open) && !in_code(close) {
            spans.push((open, end + 1));
        }
        from = end;
    }
    spans
}

/// One line of a reply as the inline Markdown `StyledText` reads, meaning what md.js shows.
#[must_use]
pub fn inline_source(line: &str) -> String {
    // leading spaces mean nothing in md.js's HTML, but four of them make a code block in Markdown
    let line = line.trim_start();
    let code = code_spans(line);
    let links = link_spans(line, &code);
    let protected = |i: usize| code.iter().chain(&links).any(|&(a, b)| i >= a && i < b);
    let mut out = String::with_capacity(line.len() + 8);
    // a line never starts a block of its own (md.js would have made it one already, or shows it as text)
    let lead = block_lead(line);
    let mut i = 0;
    while i < line.len() {
        if let Some(&(a, b)) = code.iter().find(|&&(a, _)| a == i).filter(|_| lead != Some(i)) {
            // inside code everything is literal in Markdown too: copy it as it is
            out.push_str(&line[a..b]);
            i = b;
            continue;
        }
        let rest = &line[i..];
        let after_space = i == 0 || line[..i].ends_with(|c: char| c.is_whitespace() || c == '(');
        if after_space && !protected(i) && (rest.starts_with("http://") || rest.starts_with("https://")) {
            // a bare address becomes a link (md.js does the same); punctuation at its end stays outside
            let len = rest.find(|c: char| c.is_whitespace() || c == '<' || c == ')').unwrap_or(rest.len());
            let url = rest[..len].trim_end_matches(['.', ',', ';', ':', '!', '?']);
            out.push('[');
            for c in url.chars() {
                if matches!(c, '*' | '_' | '[' | ']' | '\\' | '`' | '<' | '&' | '~') {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push_str("](");
            for c in url.chars() {
                if matches!(c, '(' | ')' | '\\' | '<' | '>') {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push(')');
            i += url.len();
            continue;
        }
        let Some(c) = rest.chars().next() else { break };
        match c {
            // what would open a block here stays a character
            _ if lead == Some(i) => {
                out.push('\\');
                out.push(c);
            }
            // what HTML, entities and strikethrough would make of these, md.js shows as typed
            '<' | '&' | '~' => {
                out.push('\\');
                out.push(c);
            }
            // an image becomes the link md.js shows
            '!' if rest[1..].starts_with('[') => out.push_str("\\!"),
            _ => out.push(c),
        }
        i += c.len_utf8();
    }
    out
}

/// If the line (already trimmed at the start) would open a block in Markdown, the byte to escape: a heading "# ",
/// a quote ">", a list "- " / "+ " / "* " / "1986. ", a rule or setext line ("***", "==="), a fence ("```", "~~~"),
/// a link definition "[a]: …".
fn block_lead(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let first = *b.first()?;
    let next_blank = |i: usize| b.get(i).is_none_or(u8::is_ascii_whitespace);
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && matches!(b.get(digits), Some(b'.' | b')')) {
        return Some(digits);
    }
    let t = line.trim_end();
    let one_mark = |m: char| t.chars().all(|c| c == m || c == ' ');
    let lead = match first {
        b'#' => next_blank(b.iter().take_while(|&&c| c == b'#').count()),
        b'>' => true,
        b'-' | b'+' | b'*' => next_blank(1) || one_mark(char::from(first)),
        b'=' | b'_' => one_mark(char::from(first)),
        b'`' | b'~' => line.starts_with("```") || line.starts_with("~~~"),
        b'[' => line.find("]:").is_some_and(|p| !line[1..p].contains(']')),
        _ => false,
    };
    lead.then_some(0)
}

/// Markdown left open while a reply is still being written: an unclosed `**` or `` ` `` would show its stars or
/// backtick for a moment and then snap into bold or code. Closing them for the time being keeps the text still.
#[must_use]
pub fn close_open_marks(src: &str) -> String {
    let mut s = src.to_owned();
    let code = code_spans(src);
    let outside = |i: usize| !code.iter().any(|&(a, b)| i >= a && i < b);
    let ticks = src.match_indices('`').filter(|(i, _)| outside(*i)).count();
    if ticks % 2 == 1 {
        s.push('`');
        return s;
    }
    let stars = src.match_indices("**").filter(|(i, _)| outside(*i)).count();
    if stars % 2 == 1 {
        if s.ends_with('*') {
            // "**bold*": the closing pair is on its way
            s.push('*');
        } else {
            s.push_str("**");
        }
    }
    s
}

/// The text a block holds, without Markdown, for the plain-text fallback and for reading aloud.
#[must_use]
pub fn plain(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            '*' | '`' => {}
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled_ok(src: &str) -> bool {
        slint::StyledText::from_markdown(src).is_ok()
    }

    #[test]
    fn a_reply_becomes_md_js_blocks() {
        let reply = "## Plan\nFirst line\nsecond line\n\n- one\n- two\n  - nested\n1. a\n7. b\n> quoted\n---\n```rust\nfn main() {}\n```\n| A | B |\n|---|---|\n| 1 | 2 |";
        let b = parse(reply);
        assert_eq!(b[0], Block::Heading { level: 3, text: "Plan".into() });
        assert_eq!(b[1], Block::Para("First line\nsecond line".into()));
        assert_eq!(b[2], Block::Item { marker: "•".into(), sub: false, text: "one".into() });
        assert_eq!(b[4], Block::Item { marker: "•".into(), sub: true, text: "nested".into() });
        assert_eq!(b[5], Block::Item { marker: "1.".into(), sub: false, text: "a".into() });
        assert_eq!(b[6], Block::Item { marker: "2.".into(), sub: false, text: "b".into() }, "a list counts on");
        assert_eq!(b[7], Block::Quote("quoted".into()));
        assert_eq!(b[8], Block::Rule);
        assert_eq!(b[9], Block::Code { lang: "rust".into(), code: "fn main() {}".into() });
        assert_eq!(
            b[10],
            Block::Table { head: vec!["A".into(), "B".into()], rows: vec![vec!["1".into(), "2".into()]] }
        );
        assert_eq!(b.len(), 11);
    }

    #[test]
    fn a_heading_one_is_drawn_as_two_and_closing_hashes_go() {
        assert_eq!(parse("# Title ##")[0], Block::Heading { level: 2, text: "Title".into() });
        assert_eq!(parse("#### Deep")[0], Block::Heading { level: 4, text: "Deep".into() });
        assert_eq!(parse("#hashtag")[0], Block::Para("#hashtag".into()));
    }

    #[test]
    fn rows_come_first_then_markdown() {
        let b = parse("Your day:\nNow: Code Atlas\n23:23 Gym\n23:30 Stretch\n\n**Done.**");
        assert_eq!(b[0], Block::Para("Your day:".into()));
        assert!(matches!(&b[1], Block::Rows(r) if r.len() == 3 && r[0].tone == "now"));
        assert_eq!(b[2], Block::Para("**Done.**".into()));
    }

    #[test]
    fn html_and_entities_show_as_typed() {
        assert_eq!(inline_source("a <b>bold</b> & c"), "a \\<b>bold\\</b> \\& c");
        assert_eq!(inline_source("`a<b` stays"), "`a<b` stays");
        assert_eq!(inline_source("~~not struck~~"), "\\~\\~not struck\\~\\~");
    }

    #[test]
    fn bare_addresses_become_links_and_written_links_stay() {
        assert_eq!(inline_source("see https://a.com/x_y."), "see [https://a.com/x\\_y](https://a.com/x_y).");
        assert_eq!(inline_source("[docs](https://a.com/d)"), "[docs](https://a.com/d)");
        assert_eq!(inline_source("`https://in.code`"), "`https://in.code`");
        assert_eq!(inline_source("x(https://a.com)"), "x([https://a.com](https://a.com))");
    }

    #[test]
    fn a_line_never_opens_a_block() {
        assert_eq!(inline_source("1986. A good year"), "1986\\. A good year");
        assert_eq!(inline_source("==="), "\\===");
        assert_eq!(inline_source("[a]: b"), "\\[a]: b");
        assert_eq!(inline_source("- x"), "\\- x");
        assert_eq!(inline_source("# x"), "\\# x");
        assert_eq!(inline_source("> x"), "\\> x");
        assert_eq!(inline_source("```"), "\\```");
        assert_eq!(inline_source("**bold** start"), "**bold** start");
        assert_eq!(inline_source("    four spaces"), "four spaces");
        assert_eq!(inline_source("![pic](https://a.com/p.png)"), "\\![pic](https://a.com/p.png)");
    }

    #[test]
    fn everything_parses_as_styled_text() {
        let nasty = [
            "plain",
            "**bold** and *it* and `code` and [l](https://x.y)",
            "a <div> b </u> c <font color=red>x</font>",
            "1986. year",
            "===",
            "--",
            "~~~",
            "[a]: https://x",
            "![img](https://x.y/a.png)",
            "unclosed **bold",
            "``double`` and ` lone",
            "> not a quote here",
            "# not a heading here",
            "- not a list here",
            "| a | b |",
            "back\\slash \\* star",
            "&amp; &lt; &#123;",
            "https://x.y/(paren)_under*star*",
            "emoji 👍🏾 🇳🇬 and Yorùbá ẹ̀ṣọ́",
            "-",
            "+",
            "*",
            "#",
            "> x",
            "    indented",
            "***",
            "- - x",
        ];
        for s in nasty {
            let src = inline_source(s);
            assert!(styled_ok(&src), "{s:?} → {src:?}");
            assert!(styled_ok(&close_open_marks(&src)), "closed {s:?}");
        }
        let reply = nasty.join("\n");
        for b in parse(&reply) {
            if let Block::Para(p) = b {
                assert!(styled_ok(&p), "{p:?}");
            }
        }
    }

    #[test]
    fn marks_left_open_while_writing_are_closed_for_now() {
        assert_eq!(close_open_marks("so **bol"), "so **bol**");
        assert_eq!(close_open_marks("so **bold*"), "so **bold**");
        assert_eq!(close_open_marks("run `cargo"), "run `cargo`");
        assert_eq!(close_open_marks("**done**"), "**done**");
        assert_eq!(close_open_marks("`a**b` x"), "`a**b` x");
    }

    #[test]
    fn plain_text_drops_the_marks() {
        assert_eq!(plain("**a** `b` \\<c"), "a b <c");
    }
}
