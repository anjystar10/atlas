//! # The Atlas page: the conversation
//!
//! The Rust half of `ui/screens/chat.slint`. It fills the `ChatData` global from the services and sends what you do
//! back to them (docs/rewrite/phase-7.md "Screens"). Like every screen it decides nothing: the chat service says
//! what the conversation is, whether Atlas is busy and what it's doing; this file only turns that into rows.
//!
//! How a reply streams without a stutter:
//!
//! 1. Every [`Event::Chat`] re-reads the conversation and compares it with what's on screen, message by message
//!    ([`view::view`] gives each one's drawn form). Only rows whose form changed are written to the model, and inside
//!    a row only the blocks that changed (usually the last paragraph), so Slint lays out one text, not the page.
//! 2. The reply being written isn't shown as the words arrive (they come in lumps). Its text flows out a few
//!    characters a frame ([`reveal`]), from a 16 ms timer that only runs while there's text still to show, and not at
//!    all when the window can't be seen or you asked for less motion (then the words just appear).
//! 3. The page follows the newest words smoothly (the Slint side animates the scroll) unless you've scrolled up.
//!
//! The pieces: [`blocks`] (a reply → headings, lists, code, tables…, as md.js), [`shape`] (cards of rows, as
//! uishape.js), [`view`] (a message → what's drawn), [`reveal`] (the pace of the flow), [`stream_mock`] (a stand-in
//! brain that streams, for tests and the frame-time measurement).

#[path = "chat/blocks.rs"]
pub mod blocks;
#[cfg(test)]
#[path = "chat/harness.rs"]
mod harness;
#[path = "chat/reveal.rs"]
pub mod reveal;
#[path = "chat/shape.rs"]
pub mod shape;
#[path = "chat/stream_mock.rs"]
pub mod stream_mock;
#[path = "chat/view.rs"]
pub mod view;

use std::cell::RefCell;
use std::process::Child;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, ModelRc, SharedString, StyledText, Timer, TimerMode, VecModel};

use self::blocks::Block;
use self::view::{RowCtx, RowView};
use crate::services::{Event, Message, Whose};
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, ChatBlock, ChatCells, ChatData, ChatKV, ChatMsg, Motion, Shell};

/// The chat screen, for the shell to attach.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(ChatScreen { state: Rc::new(RefCell::new(State::default())) })
}

/// A row on screen: the message it shows (none for "Thinking…" before the reply exists), the situation it was drawn
/// in, what was drawn, and its blocks' model (kept, so a streaming reply changes one block, not the row).
struct Row {
    msg: Option<Message>,
    ctx: RowCtx,
    view: RowView,
    blocks: Rc<VecModel<ChatBlock>>,
}

/// The reply that is flowing in: which message (counted from the start of the conversation), how many bytes are on
/// screen, and the text they're from.
#[derive(Clone, Debug)]
struct Flow {
    index: usize,
    shown: usize,
    text: String,
}

/// Something you sent that isn't in the conversation yet. A send can be refused (the shell locks sends, approvals and
/// settings while Atlas's own screen control is at work), and a refusal says nothing here: the words simply stay in the
/// ask bar. They're cleared only when they show up in the conversation.
#[derive(Clone, Debug)]
struct Sent {
    text: String,
    /// How many messages there were before.
    before: usize,
    at: Instant,
}

/// How long the same words can't be sent again while the conversation still doesn't have them (a slow service). After
/// that you may well mean it.
const ON_THEIR_WAY: Duration = Duration::from_secs(5);

/// These words are on their way already: the second click of a double click, or a second Enter.
fn on_their_way(sent: Option<&Sent>, text: &str, now: Instant) -> bool {
    sent.is_some_and(|s| s.text == text && now.saturating_duration_since(s.at) < ON_THEIR_WAY)
}

/// Whether the service took what you sent: it's in the conversation now, after what was there before.
fn taken(messages: &[Message], sent: &Sent) -> bool {
    messages.iter().skip(sent.before).any(|m| m.user && m.text.trim() == sent.text)
}

#[derive(Default)]
struct State {
    sent: Option<Sent>,
    /// Remember was asked for when the Log had this many entries; "Remembered." waits until it has more.
    remembering: Option<usize>,
    model: Rc<VecModel<ChatMsg>>,
    rows: Vec<Row>,
    /// How many messages come before the first one on screen.
    offset: usize,
    /// The whole conversation as last read.
    messages: Vec<Message>,
    busy: bool,
    status: Option<String>,
    flow: Option<Flow>,
    timer: Option<Timer>,
    last_tick: Option<Instant>,
    /// Browsers opened for links, until they've handed over (reaped on the next open, so none lingers).
    opened: Vec<Child>,
}

struct ChatScreen {
    state: Rc<RefCell<State>>,
}

impl Screen for ChatScreen {
    fn id(&self) -> &'static str {
        "chat"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let data = ui.global::<ChatData>();
        data.set_messages(ModelRc::from(self.state.borrow().model.clone()));
        let s = &ctx.services;

        let (chat, state, weak) = (s.chat.clone(), Rc::downgrade(&self.state), ui.as_weak());
        data.on_send(move |text, how| {
            // asked about the words as the box holds them
            let whose = weak.upgrade().map(|ui| crate::steady::whose(&ui, "ask", &text, &how)).unwrap_or_default();
            let text = text.trim().to_owned();
            if text.is_empty() {
                return;
            }
            let Some(st) = state.upgrade() else { return };
            let now = Instant::now();
            if on_their_way(st.borrow().sent.as_ref(), &text, now) {
                return;
            }
            // the ask bar lets go of the words when the conversation has them (`sync`), not before
            st.borrow_mut().sent = Some(Sent { text: text.clone(), before: chat.messages().len(), at: now });
            if !chat.send(&text, whose) {
                st.borrow_mut().sent = None;
            }
        });
        let voice = s.voice.clone();
        data.on_listen(move || voice.listen());
        let voice = s.voice.clone();
        data.on_cancel_listen(move || voice.cancel());
        let chat = s.chat.clone();
        data.on_stop(move || chat.stop());
        let chat = s.chat.clone();
        data.on_new_chat(move || chat.new_chat());

        let (log, weak) = (s.log.clone(), ui.as_weak());
        let state = Rc::downgrade(&self.state);
        data.on_remember(move |i| {
            let Some(text) = row_text(&state, i) else { return };
            // the service tidies it into a memory (wave 2: plainMemory's rules in the core); the screen only asks
            let text: String = text.chars().take(600).collect();
            if text.trim().is_empty() {
                toast(&weak, "Nothing to remember there.");
                return;
            }
            if let Some(st) = state.upgrade() {
                st.borrow_mut().remembering = Some(log.entries().len());
            }
            log.remember(&text);
        });

        let (chat, weak) = (s.chat.clone(), ui.as_weak());
        let state = Rc::downgrade(&self.state);
        data.on_ask_again(move |i| {
            let Some(st) = state.upgrade() else { return };
            let question = {
                let st = st.borrow();
                let Ok(i) = usize::try_from(i) else { return };
                view::question_for(&st.messages, st.offset + i)
            };
            let Some(question) = question else { return };
            if chat.busy() {
                toast(&weak, "Atlas is still answering.");
                return;
            }
            // your words of before, but a button sends them: never a yes
            chat.send(&question, Whose::Unproven);
        });

        let (weak, state) = (ui.as_weak(), Rc::downgrade(&self.state));
        data.on_show_steps(move |i| {
            let (Some(ui), Some(st)) = (weak.upgrade(), state.upgrade()) else { return };
            let steps = usize::try_from(i)
                .ok()
                .and_then(|i| st.borrow().rows.get(i).and_then(|r| r.msg.as_ref()).map(|m| m.steps.clone()))
                .unwrap_or_default();
            let steps: Vec<SharedString> = steps.iter().map(SharedString::from).collect();
            ui.global::<ChatData>().set_all_steps(ModelRc::new(VecModel::from(steps)));
        });

        let state = Rc::downgrade(&self.state);
        data.on_open_link(move |url| {
            if let Some(st) = state.upgrade() {
                open_web_link(&mut st.borrow_mut().opened, &url);
            }
        });
        let weak = ui.as_weak();
        data.on_attach(move || toast(&weak, "Adding files comes to the native app with the next update."));
        let weak = ui.as_weak();
        data.on_camera(move || toast(&weak, "The camera comes to the native app with the next update."));
        let weak = ui.as_weak();
        data.on_copied(move || toast(&weak, "Copied"));
    }

    fn refresh(&self, ui: &AppWindow, ctx: &Ctx, event: &Event) {
        let data = ui.global::<ChatData>();
        let s = &ctx.services;
        let all = matches!(event, Event::All);
        if all || matches!(event, Event::Chat | Event::Busy(_)) {
            sync(&self.state, ui, ctx);
        }
        if matches!(event, Event::Log) {
            let waiting = self.state.borrow().remembering;
            if waiting.is_some_and(|n| s.log.entries().len() > n) {
                self.state.borrow_mut().remembering = None;
                ui.global::<Shell>().invoke_toast("Remembered.".into());
            }
        }
        if all || matches!(event, Event::Jobs) {
            data.set_bots_line(s.bots.summary().unwrap_or_default().into());
        }
        if all || matches!(event, Event::Link) {
            data.set_linked(s.link.linked());
        }
        if let Event::Voice { listening, heard, .. } = event {
            data.set_listening(*listening);
            data.set_heard(heard.as_str().into());
        }
        if all {
            data.set_listening(false);
            let note = if s.chat.brain().is_none() {
                "To think, Atlas needs an AI key (Gemini's is free) or a local model: Me → Brain."
            } else {
                ""
            };
            data.set_note(note.into());
        }
    }
}

/// A short message at the bottom of the window.
fn toast(weak: &slint::Weak<AppWindow>, text: &str) {
    if let Some(ui) = weak.upgrade() {
        ui.global::<Shell>().invoke_toast(text.into());
    }
}

/// The full text of row `i` (what Copy and Remember use).
fn row_text(state: &Weak<RefCell<State>>, i: i32) -> Option<String> {
    let st = state.upgrade()?;
    let st = st.borrow();
    let row = st.rows.get(usize::try_from(i).ok()?)?;
    row.msg.as_ref().map(|m| m.text.clone())
}

/// Opens a web address from a reply in the browser. Only http(s): a reply is text a model wrote, and nothing in it
/// may start a program or open a file on this computer.
pub(crate) fn open_web_link(opened: &mut Vec<Child>, url: &str) {
    let url = url.trim();
    let ok = (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() < 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"');
    if !ok {
        return;
    }
    // browsers that have handed over and exited are reaped here, so none is left as a zombie
    opened.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
    #[cfg(windows)]
    let child = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(not(windows))]
    let child = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Ok(c) = child {
        opened.push(c);
    }
}

/// Whether the reply may flow in (the window can be seen and you haven't asked for less motion).
fn may_flow(ui: &AppWindow) -> bool {
    let m = ui.global::<Motion>();
    m.get_live() && !m.get_reduce()
}

/// Re-reads the conversation and brings the page up to date, touching only what changed.
fn sync(state: &Rc<RefCell<State>>, ui: &AppWindow, ctx: &Ctx) {
    let chat = &ctx.services.chat;
    let (messages, busy, status) = (chat.messages(), chat.busy(), chat.status());
    let data = ui.global::<ChatData>();
    data.set_busy(busy);
    let line = match (&status, busy) {
        (Some(st), true) if !st.trim().is_empty() => format!("{st}…"),
        _ => chat.brain().unwrap_or_else(|| "No brain set up yet · add an AI key in Me".into()),
    };
    data.set_brain_line(line.into());

    let arrived = state.borrow().sent.clone().filter(|sent| taken(&messages, sent));
    if let Some(sent) = arrived {
        state.borrow_mut().sent = None;
        // only the words that were sent: you may have typed on since
        if data.get_draft().trim() == sent.text {
            data.set_draft(SharedString::new());
        }
    }

    let flowing = {
        let mut st = state.borrow_mut();
        st.busy = busy;
        st.status = status;
        follow_reply(&mut st, &messages, busy, may_flow(ui));
        st.messages = messages;
        apply(&mut st);
        st.flow.as_ref().is_some_and(|f| f.shown < f.text.len())
    };
    if flowing {
        start_timer(state, ui);
    }
}

/// Keeps track of the reply being written: a new one starts with nothing shown; one that changed keeps what still
/// holds; when it may not flow (hidden window, less motion), everything is shown at once.
fn follow_reply(st: &mut State, messages: &[Message], busy: bool, may_flow: bool) {
    let last = messages.len().checked_sub(1);
    let writing = last.filter(|&i| busy && !messages[i].user);
    let flow = st.flow.take();
    st.flow = match (writing, flow) {
        // the same reply, grown (or tidied)
        (Some(i), Some(f)) if f.index == i => {
            let text = messages[i].text.clone();
            Some(Flow { index: i, shown: reveal::rebase(&f.text, &text, f.shown), text })
        }
        // a new reply starts empty and flows
        (Some(i), _) => Some(Flow { index: i, shown: 0, text: messages[i].text.clone() }),
        // Atlas has finished: the words still on their way flow out (the reply is still the last message)
        (None, Some(f)) if !busy && last == Some(f.index) && !messages[f.index].user => {
            let text = messages[f.index].text.clone();
            Some(Flow { index: f.index, shown: reveal::rebase(&f.text, &text, f.shown), text })
        }
        _ => None,
    };
    if !may_flow {
        st.flow = None;
    }
    if st.flow.as_ref().is_some_and(|f| !busy && f.shown >= f.text.len()) {
        st.flow = None;
    }
}

/// The 16 ms frame timer of the flow: runs only while there's text still to show.
fn start_timer(state: &Rc<RefCell<State>>, ui: &AppWindow) {
    let mut st = state.borrow_mut();
    if st.timer.as_ref().is_some_and(Timer::running) {
        return;
    }
    st.last_tick = Some(Instant::now());
    let timer = st.timer.get_or_insert_with(Timer::default);
    let (weak_state, weak_ui) = (Rc::downgrade(state), ui.as_weak());
    timer.start(TimerMode::Repeated, reveal::FRAME, move || {
        let (Some(state), Some(ui)) = (weak_state.upgrade(), weak_ui.upgrade()) else { return };
        tick(&state, &ui);
    });
}

/// One frame of the flow: a few more characters of the reply on screen.
fn tick(state: &Rc<RefCell<State>>, ui: &AppWindow) {
    let mut st = state.borrow_mut();
    let now = Instant::now();
    let dt = st.last_tick.map_or(reveal::FRAME.as_secs_f32(), |t| (now - t).as_secs_f32()).min(0.1);
    st.last_tick = Some(now);
    let live = may_flow(ui);
    let done = match st.flow.as_mut() {
        Some(f) if live => {
            f.shown = reveal::advance(&f.text, f.shown, dt);
            f.shown >= f.text.len()
        }
        Some(f) => {
            f.shown = f.text.len();
            true
        }
        None => true,
    };
    if done && !st.busy {
        st.flow = None;
    }
    apply(&mut st);
    if done
        && let Some(t) = st.timer.as_ref() {
            t.stop();
        }
}

/// Brings the model in line with the conversation, touching only rows (and blocks) whose drawn form changed.
fn apply(st: &mut State) {
    let total = st.messages.len();
    let offset = total.saturating_sub(view::SHOWN);
    let window = &st.messages[offset..];

    // the window moved on (more than SHOWN messages): drop the oldest rows instead of redrawing every row
    if offset > st.offset {
        let k = (offset - st.offset).min(st.rows.len());
        let aligned = st.rows.iter().skip(k).zip(window).all(|(r, m)| r.msg.as_ref().is_none_or(|x| x.text == m.text));
        if aligned {
            for _ in 0..k {
                st.model.remove(0);
            }
            st.rows.drain(..k);
        } else {
            st.model.set_vec(Vec::new());
            st.rows.clear();
        }
    } else if offset < st.offset {
        st.model.set_vec(Vec::new());
        st.rows.clear();
    }
    st.offset = offset;

    let questions = view::questions(window);
    let mut wanted: Vec<(Option<&Message>, RowCtx)> = window
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let shown = st.flow.as_ref().filter(|f| f.index == offset + i).map(|f| f.shown);
            let ctx = RowCtx {
                last: i + 1 == window.len(),
                busy: st.busy,
                status: if i + 1 == window.len() { st.status.clone() } else { None },
                shown,
                again: questions[i],
            };
            (Some(m), ctx)
        })
        .collect();
    // Atlas is answering but no words exist yet: "Thinking…" stands in for the reply
    if st.busy && window.last().is_none_or(|m| m.user) {
        wanted.push((None, RowCtx { last: true, busy: true, status: st.status.clone(), ..RowCtx::default() }));
    }

    for (i, (msg, ctx)) in wanted.into_iter().enumerate() {
        if let Some(row) = st.rows.get(i)
            && row.msg.as_ref() == msg && row.ctx == ctx {
                continue;
            }
        let new_view = msg.map_or_else(|| view::thinking(ctx.status.as_deref()), |m| view::view(m, &ctx));
        if i < st.rows.len() {
            let row = &mut st.rows[i];
            row.msg = msg.cloned();
            row.ctx = ctx;
            if row.view != new_view {
                update_blocks(&row.blocks, &row.view.blocks, &new_view.blocks);
                st.model.set_row_data(i, to_msg(&new_view, &row.blocks));
                row.view = new_view;
            }
        } else {
            let blocks = Rc::new(VecModel::from(convert(&new_view.blocks)));
            st.model.push(to_msg(&new_view, &blocks));
            st.rows.push(Row { msg: msg.cloned(), ctx, view: new_view, blocks });
        }
    }
    let keep = window.len() + usize::from(st.busy && window.last().is_none_or(|m| m.user));
    while st.rows.len() > keep {
        st.rows.pop();
        st.model.remove(st.rows.len());
    }
}

/// Changes a message's blocks in place: only those that differ are rewritten (and re-laid out).
fn update_blocks(model: &VecModel<ChatBlock>, old: &[Block], new: &[Block]) {
    let gaps = view::gaps(new);
    let old_gaps = view::gaps(old);
    for (i, b) in new.iter().enumerate() {
        if i < old.len() {
            if old[i] != *b || old_gaps.get(i) != gaps.get(i) {
                model.set_row_data(i, to_block(b, gaps[i]));
            }
        } else {
            model.push(to_block(b, gaps[i]));
        }
    }
    for i in (new.len()..old.len()).rev() {
        model.remove(i);
    }
}

fn convert(blocks: &[Block]) -> Vec<ChatBlock> {
    let gaps = view::gaps(blocks);
    blocks.iter().zip(gaps).map(|(b, g)| to_block(b, g)).collect()
}

fn strings(v: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// Inline Markdown as styled text; if it ever fails to parse, the same words plain.
fn styled(src: &str) -> StyledText {
    StyledText::from_markdown(src).unwrap_or_else(|_| StyledText::from_plain_text(&blocks::plain(src)))
}

fn to_block(b: &Block, gap: f32) -> ChatBlock {
    let mut out = ChatBlock { gap, ..ChatBlock::default() };
    match b {
        Block::Para(t) => {
            out.kind = "p".into();
            out.text = styled(t);
            out.plain = blocks::plain(t).into();
        }
        Block::Heading { level, text } => {
            out.kind = "h".into();
            out.level = i32::from(*level);
            out.text = styled(text);
            out.plain = blocks::plain(text).into();
        }
        Block::Item { marker, sub, text } => {
            out.kind = "li".into();
            out.marker = marker.into();
            out.sub = *sub;
            out.text = styled(text);
            out.plain = blocks::plain(text).into();
        }
        Block::Quote(t) => {
            out.kind = "quote".into();
            out.plain = blocks::plain(t).into();
        }
        Block::Code { lang, code } => {
            out.kind = "code".into();
            out.lang = lang.into();
            out.plain = code.into();
        }
        Block::Table { head, rows } => {
            out.kind = "table".into();
            out.head = ModelRc::new(VecModel::from(head.iter().map(|c| styled(c)).collect::<Vec<_>>()));
            let body: Vec<ChatCells> = rows
                .iter()
                .map(|r| {
                    // a short row is padded so every row has a cell under each heading
                    let cells: Vec<StyledText> =
                        (0..head.len()).map(|i| r.get(i).map_or_else(StyledText::default, |c| styled(c))).collect();
                    ChatCells { cells: ModelRc::new(VecModel::from(cells)) }
                })
                .collect();
            out.body = ModelRc::new(VecModel::from(body));
            out.widths = ModelRc::new(VecModel::from(view::widths(head, rows)));
        }
        Block::Rule => out.kind = "hr".into(),
        Block::Rows(rows) => {
            out.kind = "rows".into();
            let rows: Vec<ChatKV> = rows
                .iter()
                .map(|r| ChatKV { key: r.key.as_str().into(), value: r.value.as_str().into(), tone: r.tone.into() })
                .collect();
            out.rows = ModelRc::new(VecModel::from(rows));
        }
    }
    out
}

fn to_msg(v: &RowView, blocks: &Rc<VecModel<ChatBlock>>) -> ChatMsg {
    ChatMsg {
        user: v.user,
        text: v.text.as_str().into(),
        blocks: ModelRc::from(blocks.clone()),
        steps: strings(&v.steps),
        more_steps: i32::try_from(v.more_steps).unwrap_or(i32::MAX),
        tag: v.tag.as_str().into(),
        working: v.working,
        thinking: v.thinking.as_str().into(),
        error: v.error,
        again: v.again,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    /// The methods a `guarded!` block marks `asks`, with the condition if there is one, in order.
    pub(crate) fn asks(source: &str) -> Vec<String> {
        source
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix("asks "))
            .filter_map(|l| l.split_once("fn "))
            .map(|(when, rest)| format!("{} {}", rest.split('(').next().unwrap_or(""), when.trim()).trim().to_owned())
            .collect()
    }

    use super::*;
    use crate::mock::{MockAtlas, Scenario};
    use crate::services::Hub;

    fn msg(user: bool, text: &str) -> Message {
        Message { user, text: text.into(), source: "Gemini".into(), steps: vec![] }
    }

    /// The state after a sync, without a window: the same steps `sync` takes.
    fn sync_state(st: &mut State, messages: Vec<Message>, busy: bool, flow: bool) {
        st.busy = busy;
        follow_reply(st, &messages, busy, flow);
        st.messages = messages;
        apply(st);
    }

    fn texts(st: &State) -> Vec<String> {
        (0..st.model.row_count()).filter_map(|i| st.model.row_data(i)).map(|m| m.text.to_string()).collect()
    }

    #[test]
    fn a_streamed_reply_changes_only_its_own_last_block() {
        let mut st = State::default();
        let mut msgs = vec![msg(true, "plan my week"), msg(false, "")];
        sync_state(&mut st, msgs.clone(), true, false);
        assert_eq!(st.model.row_count(), 2);
        let first_blocks = st.rows[0].blocks.clone();
        msgs[1].text = "## The days\nNow: one".into();
        sync_state(&mut st, msgs.clone(), true, false);
        let blocks = st.rows[1].blocks.clone();
        assert_eq!(blocks.row_count(), 2);
        msgs[1].text.push_str(" thing");
        sync_state(&mut st, msgs.clone(), true, false);
        // the same models: nothing was rebuilt, the paragraph was rewritten in place
        assert!(Rc::ptr_eq(&blocks, &st.rows[1].blocks));
        assert!(Rc::ptr_eq(&first_blocks, &st.rows[0].blocks));
        assert_eq!(blocks.row_data(1).map(|b| b.plain.to_string()).as_deref(), Some("Now: one thing"));
        assert_eq!(texts(&st), ["plan my week", "## The days\nNow: one thing"]);
    }

    #[test]
    fn thinking_stands_in_until_the_reply_exists() {
        let mut st = State::default();
        sync_state(&mut st, vec![msg(true, "hello")], true, false);
        assert_eq!(st.model.row_count(), 2);
        assert_eq!(st.model.row_data(1).map(|m| m.thinking.to_string()).as_deref(), Some("Thinking"));
        sync_state(&mut st, vec![msg(true, "hello"), msg(false, "Hi")], true, false);
        assert_eq!(st.model.row_count(), 2);
        sync_state(&mut st, vec![msg(true, "hello"), msg(false, "Hi")], false, false);
        let last = st.model.row_data(1);
        assert!(last.is_some_and(|m| !m.working && m.thinking.is_empty() && m.tag == "Gemini"));
    }

    #[test]
    fn the_reply_flows_in_and_finishes_after_atlas_does() {
        let mut st = State::default();
        let mut msgs = vec![msg(true, "go"), msg(false, "Hello there, this is a reply.")];
        sync_state(&mut st, msgs.clone(), true, true);
        assert_eq!(st.flow.as_ref().map(|f| f.shown), Some(0));
        assert_eq!(texts(&st)[1], "");
        // frames go by: the text appears a little at a time
        for _ in 0..3 {
            if let Some(f) = st.flow.as_mut() {
                f.shown = reveal::advance(&f.text, f.shown, 0.016);
            }
            apply(&mut st);
        }
        let partial = texts(&st)[1].clone();
        assert!(!partial.is_empty() && partial.len() < msgs[1].text.len(), "{partial:?}");
        // Atlas finishes; the rest keeps flowing and the row still counts as being written
        msgs[1].text.push_str(" More.");
        sync_state(&mut st, msgs.clone(), false, true);
        assert!(st.flow.is_some());
        assert!(st.model.row_data(1).is_some_and(|m| m.working));
        while let Some(f) = st.flow.as_mut() {
            f.shown = reveal::advance(&f.text, f.shown, 0.016);
            if f.shown >= f.text.len() {
                st.flow = None;
            }
            apply(&mut st);
        }
        assert_eq!(texts(&st)[1], msgs[1].text);
        assert!(st.model.row_data(1).is_some_and(|m| !m.working && m.again));
    }

    #[test]
    fn a_hidden_window_shows_the_words_at_once() {
        let mut st = State::default();
        sync_state(&mut st, vec![msg(true, "go"), msg(false, "All of it")], true, false);
        assert!(st.flow.is_none());
        assert_eq!(texts(&st)[1], "All of it");
    }

    #[test]
    fn past_the_window_the_oldest_row_goes_and_the_rest_stay() {
        let mut st = State::default();
        let mut msgs: Vec<Message> = (0..view::SHOWN).map(|i| msg(i % 2 == 0, &format!("m{i}"))).collect();
        sync_state(&mut st, msgs.clone(), false, false);
        let second = st.rows[1].blocks.clone();
        msgs.push(msg(true, "new"));
        sync_state(&mut st, msgs.clone(), false, false);
        assert_eq!(st.model.row_count(), view::SHOWN);
        assert!(Rc::ptr_eq(&second, &st.rows[0].blocks), "the rows moved up, not rebuilt");
        assert_eq!(texts(&st).last().map(String::as_str), Some("new"));
        // a new chat empties the page
        sync_state(&mut st, Vec::new(), false, false);
        assert_eq!(st.model.row_count(), 0);
    }

    #[test]
    fn the_shells_mock_conversation_draws() {
        let mock = MockAtlas::new(Scenario::Conversation, Hub::new());
        let s = mock.services();
        let mut st = State::default();
        sync_state(&mut st, s.chat.messages(), s.chat.busy(), false);
        assert_eq!(st.model.row_count(), 2);
        let reply = st.model.row_data(1);
        assert!(reply.is_some_and(|m| m.steps.row_count() == 3 && m.tag == "Gemini"));
    }

    #[test]
    fn words_leave_the_ask_bar_only_when_the_service_took_them() {
        let old = vec![msg(true, "hello"), msg(false, "Hi")];
        let sent = Sent { text: "hello".into(), before: old.len(), at: Instant::now() };
        assert!(!taken(&old, &sent), "the same words from before don't count");
        let mut now = old.clone();
        now.push(msg(true, "hello"));
        assert!(taken(&now, &sent));
    }

    /// UIA-R2: with a chat that adds the message a moment later, a double click on Send is still one message.
    #[test]
    fn the_same_words_are_not_sent_twice_while_on_their_way() {
        let now = Instant::now();
        let sent = Sent { text: "yes".into(), before: 0, at: now };
        assert!(on_their_way(Some(&sent), "yes", now + Duration::from_millis(150)));
        assert!(!on_their_way(Some(&sent), "no", now), "other words are another message");
        assert!(!on_their_way(None, "yes", now), "refused, or already in the conversation");
        assert!(!on_their_way(Some(&sent), "yes", now + ON_THEIR_WAY), "a service that lost them can be asked again");
    }

    #[test]
    fn only_web_addresses_open() {
        let mut opened = Vec::new();
        for bad in ["file:///etc/passwd", "javascript:alert(1)", "https://a b", "calc.exe", "https://x\"y"] {
            open_web_link(&mut opened, bad);
        }
        assert!(opened.is_empty());
    }
}
