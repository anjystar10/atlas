//! # Seeing and using the PC's screen (the PC's equivalent of the phone's AccessibilityService)
//!
//! Today's PC app controls the screen with screenshots and coordinates: `look_at_screen`, then `click(x, y)`,
//! `type_text`, `press_keys`, `scroll`, each one a PowerShell process (desktop/pc.js). This module does the same
//! actions natively, and adds what the phone already has: **reading the window in front as a tree of named
//! controls** (UI Automation), so Atlas can find "the Save button" by name instead of guessing pixels, and act on it
//! directly (press it, type into it, focus it).
//!
//! | | Windows | Linux |
//! |---|---|---|
//! | Read the window in front | UI Automation (the control view: names, roles, places, values) | not yet: the equivalent is AT-SPI over D-Bus (what Orca uses); said plainly in Me → This PC |
//! | Press / type into / focus a control by its number | UI Automation patterns (Invoke, Value, focus) | not yet (needs the tree) |
//! | Click, type, press keys, scroll | `SendInput` | X11: the XTEST extension. Wayland: no (a compositor doesn't let apps make input; the RemoteDesktop portal is the way, later) |
//!
//! **Who decides.** Every action here *changes* something on your screen; reading changes nothing. This module
//! only does what it's told: whether Atlas may (your approval, the autonomy rules) is decided in the core
//! (`atlas-agents`, `atlas-rules`) before anything reaches here, exactly as pc.js's callers decide today
//! (ARCHITECTURE §1: the UI layer decides nothing). [`Action::writes`] says which is which for the tool registry.
//!
//! **A number means what you saw.** An action on a control carries what was shown ([`Target`]: which reading, the
//! number, the name, the role), not just a number. The control is looked up in *that* reading (each reading keeps its
//! own controls; the last [`KEEP_READINGS`] are kept) and checked live against the name and role you saw; anything
//! else is refused ("the screen changed; look again"). So a number can't press a different button, even if another
//! bot has read another window since (REVIEW.md R10-R2; the phone compares labels the same way, `takeDecisions`).
//!
//! **Atlas's own windows are off limits.** Only you answer Atlas (ROADMAP §2 rule 1). A bot that could type into
//! Atlas's chat or press its Approve button could approve itself, so every reading and every action first checks
//! whose window it lands on (the window in front, the window under the point, or the control's own process) and
//! refuses this app's windows and the Electron Atlas's (REVIEW.md R10-R1; the phone's `ownScreenRefusal`), and any
//! window whose owner can't be told. Pressing Atlas's hotkey (Ctrl+Shift+Space) is refused for the same reason. The
//! check is made again right before every event, and [`super::gate`] keeps this app deaf meanwhile, which covers a
//! window of its own that comes up after the check. **What remains:** the Electron Atlas can't be made deaf from
//! here, so if its window comes up in the microseconds between a check and one event, that one event (a character,
//! half a click) can land in it.
//!
//! **Threads.** UI Automation calls into other apps and can wait on them, so it runs on its own thread (COM's
//! multithreaded apartment), started the first time it's needed and asleep on a channel otherwise: nothing runs
//! while Atlas isn't using the screen. Calls block: use them from a worker, never the UI thread.

use std::fmt::Write as _;

use super::gate;

/// A control in the window in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    /// Its number in this reading (what [`Action`]s name).
    pub id: u32,
    /// What it is: "button", "edit", "link", "check box"…
    pub role: String,
    /// Its label (what a screen reader says).
    pub name: String,
    /// The text inside, for text fields and documents (cut to [`VALUE_MAX`] characters).
    pub value: String,
    /// Where it is, in screen pixels: left, top, width, height.
    pub rect: (i32, i32, i32, i32),
    /// Can be used (not greyed out).
    pub enabled: bool,
    /// Has the keyboard focus.
    pub focused: bool,
    /// How deep in the window (0 = the window's own children).
    pub depth: u8,
}

/// The window in front, as controls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// This reading's number: actions name their control through it ([`Target`]).
    pub id: u64,
    /// The window's title.
    pub window: String,
    /// The controls, in reading order (top to bottom of the tree).
    pub controls: Vec<Control>,
    /// More controls than [`MAX_CONTROLS`] or deeper than [`MAX_DEPTH`]: some were left out.
    pub cut: bool,
}

/// A control as it was shown: what an action on a control carries, so it acts on exactly that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The reading it comes from ([`Reading::id`]).
    pub reading: u64,
    /// Its number in that reading.
    pub control: u32,
    /// Its name when it was shown (and approved).
    pub name: String,
    /// Its role when it was shown.
    pub role: String,
}

/// How many readings keep their controls (older ones are refused: "look again").
pub const KEEP_READINGS: usize = 8;

/// Refusal for anything aimed at Atlas itself.
pub const OWN_WINDOW: &str =
    "That's Atlas's own window. Only you answer Atlas, so Atlas doesn't read, click or type there for a bot.";
/// Refusal when it can't be told whose window would get the input: it might be Atlas's.
pub const UNKNOWN_OWNER: &str = "Couldn't tell whose window that is, so nothing was done; look again.";
/// Refusal for Atlas's own hotkey.
pub const OWN_HOTKEY: &str = "That's Atlas's own hotkey (Ctrl+Shift+Space). Only you call Atlas up.";

/// The program names of Atlas's own windows: this app (`atlas.exe`, `atlas` on Linux), the Electron app
/// (`Atlas.exe`) and the installer's launcher ("Atlas Native.exe"). Compared without case.
const ATLAS_PROGRAMS: [&str; 3] = ["atlas.exe", "atlas", "atlas native.exe"];

/// Does a window owned by process `pid`, running the program `program` (file name), belong to Atlas?
#[must_use]
pub fn is_atlas(pid: u32, program: &str) -> bool {
    pid == std::process::id() || ATLAS_PROGRAMS.iter().any(|p| program.eq_ignore_ascii_case(p))
}

/// The check every target passes: a known owner that isn't Atlas.
fn allowed(pid: Option<u32>, program: &str) -> Result<(), String> {
    match pid {
        Some(pid) if is_atlas(pid, program) => Err(OWN_WINDOW.into()),
        Some(_) if !program.is_empty() => Ok(()),
        _ => Err(UNKNOWN_OWNER.into()),
    }
}

/// Is this combination Atlas's own hotkey (both apps use Ctrl+Shift+Space)?
#[must_use]
pub fn is_own_hotkey(c: Combo) -> bool {
    c.ctrl && c.shift && !c.alt && c.key == Some(Key::Named("space"))
}

/// The most controls one reading returns.
pub const MAX_CONTROLS: usize = 400;
/// How deep a reading goes.
pub const MAX_DEPTH: u8 = 14;
/// The most characters of a control's name a reading returns.
pub const NAME_MAX: usize = 200;
/// The most characters of a control's text a reading returns.
pub const VALUE_MAX: usize = 2000;

impl Reading {
    /// The control numbered `control`, as a [`Target`] for an action.
    #[must_use]
    pub fn target(&self, control: u32) -> Option<Target> {
        self.controls.iter().find(|c| c.id == control).map(|c| Target {
            reading: self.id,
            control,
            name: c.name.clone(),
            role: c.role.clone(),
        })
    }

    /// The reading as the model sees it: one line per control.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut out = format!("The window in front (reading {}): \"{}\"\n", self.id, self.window);
        for c in &self.controls {
            let (x, y, w, h) = c.rect;
            let _ = write!(out, "{}[{}] {} \"{}\"", "  ".repeat(usize::from(c.depth)), c.id, c.role, c.name);
            if !c.value.is_empty() {
                let _ = write!(out, " = \"{}\"", c.value.replace('\n', "\\n"));
            }
            let _ = write!(out, " at {x},{y} {w}x{h}");
            if !c.enabled {
                out.push_str(" (disabled)");
            }
            if c.focused {
                out.push_str(" (focused)");
            }
            out.push('\n');
        }
        if self.cut {
            out.push_str("(more controls than shown)\n");
        }
        out
    }
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// The main button.
    Left,
    /// The context-menu button.
    Right,
}

/// Something Atlas does on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Press a control (a button, a menu item, a link): UI Automation's Invoke, or a click on its middle.
    Press(Target),
    /// Put text into a control (replacing what's there).
    SetText(Target, String),
    /// Move the keyboard focus to a control.
    Focus(Target),
    /// Click at a point (screen pixels).
    Click {
        /// Left edge = 0.
        x: i32,
        /// Top edge = 0.
        y: i32,
        /// Which button.
        button: Button,
        /// Double-click.
        double: bool,
    },
    /// Type text where the focus is.
    Type(String),
    /// A key or combination: "enter", "ctrl+s", "ctrl+shift+t", "alt+f4".
    Keys(String),
    /// Scroll where the mouse is: up or down, in notches (1–20).
    Scroll {
        /// Up (true) or down.
        up: bool,
        /// Notches.
        amount: u32,
    },
}

impl Action {
    /// Whether this changes anything (all actions do; only [`Screen::read`] doesn't). The tool registry marks the
    /// screen tools with it, so the approval rules treat every one of them as a write.
    #[must_use]
    pub fn writes(&self) -> bool {
        true
    }
}

/// Whether screen control works here, in words for Me → This PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abilities {
    /// Reading the window in front (and acting on its controls by number).
    pub read: Result<&'static str, &'static str>,
    /// Clicking, typing, keys, scrolling.
    pub input: Result<&'static str, &'static str>,
}

// ------------------------------------------------------------------ keys (shared, testable anywhere)

/// A key, by what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A named key ("enter", "f5"…), one of [`NAMED_KEYS`].
    Named(&'static str),
    /// A character key ("s", "1", "/").
    Char(char),
}

/// A key with modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Combo {
    /// Ctrl held.
    pub ctrl: bool,
    /// Alt held.
    pub alt: bool,
    /// Shift held.
    pub shift: bool,
    /// The key (None: only modifiers, e.g. "ctrl").
    pub key: Option<Key>,
}

/// The key names pc.js understands (its `KEY` table), the same words here.
pub const NAMED_KEYS: [&str; 26] = [
    "enter",
    "tab",
    "esc",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "space",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
];

/// Reads "ctrl+shift+t" the way pc.js's `sendKeysCombo` does: modifiers ctrl/control, alt, shift; one key; the
/// Windows key refused (pc.js: "use open_app instead"); "return", "escape", "del" as synonyms.
pub fn parse_combo(text: &str) -> Result<Combo, String> {
    let mut c = Combo::default();
    let lower = text.to_lowercase();
    let parts: Vec<&str> = lower.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return Err("Say which keys.".into());
    }
    for p in parts {
        match p {
            "ctrl" | "control" => c.ctrl = true,
            "alt" => c.alt = true,
            "shift" => c.shift = true,
            "win" | "windows" | "meta" | "super" | "cmd" => {
                return Err("The Windows key can't be pressed this way; use open_app instead.".into());
            }
            _ => {
                let key = match p {
                    "return" => Key::Named("enter"),
                    "escape" => Key::Named("esc"),
                    "del" => Key::Named("delete"),
                    _ => {
                        let mut chars = p.chars();
                        let one = chars.next().filter(|_| chars.next().is_none());
                        NAMED_KEYS
                            .iter()
                            .find(|k| **k == p)
                            .map(|k| Key::Named(k))
                            .or(one.map(Key::Char))
                            .ok_or_else(|| format!("Unknown key: {p}"))?
                    }
                };
                if c.key.replace(key).is_some() {
                    return Err("Only one key at a time (with ctrl, alt or shift).".into());
                }
            }
        }
    }
    Ok(c)
}

/// UI Automation's control type number as a word (the reading's "role").
#[must_use]
pub fn role_name(control_type: i32) -> &'static str {
    const ROLES: [&str; 41] = [
        "button",
        "calendar",
        "check box",
        "combo box",
        "edit",
        "link",
        "image",
        "list item",
        "list",
        "menu",
        "menu bar",
        "menu item",
        "progress bar",
        "radio button",
        "scroll bar",
        "slider",
        "spinner",
        "status bar",
        "tab",
        "tab item",
        "text",
        "tool bar",
        "tooltip",
        "tree",
        "tree item",
        "custom",
        "group",
        "thumb",
        "data grid",
        "data item",
        "document",
        "split button",
        "window",
        "pane",
        "header",
        "header item",
        "table",
        "title bar",
        "separator",
        "semantic zoom",
        "app bar",
    ];
    usize::try_from(control_type - 50_000).ok().and_then(|i| ROLES.get(i)).copied().unwrap_or("control")
}

/// Does a control that was read as (`name`, `role`) still look the same? (Acting on a stale number is refused.)
#[must_use]
pub fn same_control(read: (&str, &str), now: (&str, &str)) -> bool {
    read == now
}

/// At most `max` characters.
#[cfg_attr(not(windows), allow(dead_code))]
fn cut(s: &str, max: usize) -> String {
    s.char_indices().nth(max).map_or_else(|| s.to_owned(), |(i, _)| s[..i].to_owned())
}

/// How many characters are typed in one go.
const PIECE: usize = 20;

/// Screen control. Cheap to create; the OS side starts on first use.
#[derive(Default)]
pub struct Screen {
    inner: imp::Screen,
}

impl Screen {
    /// What works here.
    #[must_use]
    pub fn abilities() -> Abilities {
        imp::abilities()
    }

    /// Reads the window in front. Blocks (it asks another app): call from a worker thread.
    pub fn read(&self) -> Result<Reading, String> {
        self.inner.read()
    }

    /// Does one action. Blocks: call from a worker thread. Returns what happened, in words for the model.
    pub fn act(&self, action: &Action) -> Result<String, String> {
        match action {
            Action::Click { x, y, .. } if !imp::on_screen(*x, *y) => {
                return Err(format!("{x},{y} isn't on the screen."));
            }
            Action::Scroll { amount, .. } if !(1..=20).contains(amount) => return Err("Scroll 1 to 20 notches.".into()),
            Action::Keys(k) if is_own_hotkey(parse_combo(k)?) => return Err(OWN_HOTKEY.into()),
            _ => {}
        }
        // Atlas's approvals and hotkey are locked while the gate is held and until everything sent has drained
        let run = gate::Run::start();
        let Action::Type(text) = action else { return self.inner.act(action, &run.hold()?) };
        // long text in short pieces, the gate open in between: you can answer Atlas meanwhile
        let chars: Vec<char> = text.chars().collect();
        for (i, piece) in chars.chunks(PIECE).enumerate() {
            if i > 0 {
                run.breathe();
            }
            self.inner
                .act(&Action::Type(piece.iter().collect()), &run.hold()?)
                .map_err(|e| if i > 0 { format!("{e} (The text is partly typed.)") } else { e })?;
        }
        Ok("Typed it.".into())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // COM (UI Automation) and SendInput: every unsafe block is one documented Win32/COM call
mod imp {
    use std::collections::VecDeque;
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationElement, IUIAutomationInvokePattern,
        IUIAutomationTextPattern, IUIAutomationTreeWalker, IUIAutomationValuePattern, UIA_BoundingRectanglePropertyId,
        UIA_ControlTypePropertyId, UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_HasKeyboardFocusPropertyId,
        UIA_InvokePatternId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_NamePropertyId, UIA_TextPatternId,
        UIA_ValuePatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
        VK_ESCAPE, VK_F1, VK_HOME, VK_LEFT, VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE,
        VK_TAB, VK_UP, VkKeyScanW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowTextW, GetWindowThreadProcessId,
        SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetCursorPos, WindowFromPoint,
    };
    use windows::core::BSTR;

    use super::super::gate::{self, Held};
    use super::super::process::program_of;
    use super::{Abilities, Action, Button, Combo, Control, Key, Reading, Target, allowed};

    /// Refuses when the window belongs to Atlas (this process, or a program named like Atlas).
    fn refuse_atlas(hwnd: HWND) -> Result<(), String> {
        let mut pid = 0u32;
        // SAFETY: plain call with an out-parameter that outlives it
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        allowed(Some(pid).filter(|p| *p != 0), &program_of(pid))
    }

    /// The window that gets the keyboard mustn't be Atlas's.
    fn check_front() -> Result<(), String> {
        // SAFETY: no arguments
        refuse_atlas(unsafe { GetForegroundWindow() })
    }

    /// The window under a point mustn't be Atlas's.
    fn check_point(x: i32, y: i32) -> Result<(), String> {
        // SAFETY: plain call
        refuse_atlas(unsafe { WindowFromPoint(POINT { x, y }) })
    }

    /// One reading's controls, in number order.
    type Controls = Vec<IUIAutomationElement>;

    /// The UI Automation thread's state: the automation object and the last few readings' controls.
    struct State {
        uia: IUIAutomation,
        walker: IUIAutomationTreeWalker,
        cache: IUIAutomationCacheRequest,
        readings: VecDeque<(u64, Controls)>,
        next: u64,
    }

    type Job = Box<dyn FnOnce(&mut Result<State, String>) + Send>;

    #[derive(Default)]
    pub struct Screen {
        jobs: OnceLock<Mutex<Sender<Job>>>,
    }

    impl Screen {
        /// Runs `f` on the UI Automation thread and waits for its answer.
        fn on_thread<R: Send + 'static>(
            &self,
            f: impl FnOnce(&mut State) -> Result<R, String> + Send + 'static,
        ) -> Result<R, String> {
            let jobs = self.jobs.get_or_init(|| {
                let (tx, rx) = channel::<Job>();
                let _ = std::thread::Builder::new().name("atlas-uia".into()).spawn(move || {
                    let mut state = start();
                    // asleep in recv until Atlas asks something; ends when the Screen is dropped
                    while let Ok(job) = rx.recv() {
                        job(&mut state);
                    }
                });
                Mutex::new(tx)
            });
            let (reply, answer) = channel();
            let job: Job = Box::new(move |state| {
                let r = match state {
                    Ok(s) => f(s),
                    Err(e) => Err(e.clone()),
                };
                let _ = reply.send(r);
            });
            jobs.lock()
                .map_err(|_| "Screen control stopped".to_owned())?
                .send(job)
                .map_err(|_| "Screen control stopped".to_owned())?;
            answer.recv().map_err(|_| "Screen control stopped".to_owned())?
        }

        pub fn read(&self) -> Result<Reading, String> {
            self.on_thread(read)
        }

        pub fn act(&self, action: &Action, held: &Held) -> Result<String, String> {
            match action.clone() {
                // these go to one control of another program, whatever comes in front; the click that stands in for a
                // missing Invoke is checked like any click
                Action::Press(t) => match self.on_thread(move |s| press(s, &t))? {
                    Pressed::Done => Ok("Pressed it.".into()),
                    Pressed::ClickAt(x, y) => click(x, y, Button::Left, false, held).map(|_| "Clicked it.".into()),
                },
                Action::SetText(t, text) => self.on_thread(move |s| set_text(s, &t, &text)),
                Action::Focus(t) => self.on_thread(move |s| {
                    let el = current(s, &t)?;
                    unsafe { el.SetFocus() }.map_err(|e| format!("Couldn't focus it ({})", e.message()))?;
                    Ok("Focused it.".into())
                }),
                Action::Click { x, y, button, double } => click(x, y, button, double, held),
                Action::Type(text) => type_text(&text, held),
                Action::Keys(k) => keys(super::parse_combo(&k)?, held).map(|()| format!("Pressed {k}.")),
                Action::Scroll { up, amount } => scroll(up, amount, held),
            }
        }
    }

    /// How a control was pressed.
    enum Pressed {
        Done,
        /// It has no Invoke (some custom controls): click its middle instead.
        ClickAt(i32, i32),
    }

    pub fn abilities() -> Abilities {
        Abilities {
            read: Ok("UI Automation: the window in front, by name"),
            input: Ok("mouse and keyboard (SendInput)"),
        }
    }

    fn start() -> Result<State, String> {
        let fail = |e: windows::core::Error| format!("UI Automation isn't available ({})", e.message());
        // SAFETY: once, on this thread, before any COM call; COM stays initialised for the thread's life
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().map_err(fail)?;
        // SAFETY: plain COM object creation
        let uia: IUIAutomation =
            unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.map_err(fail)?;
        // SAFETY: method calls on a live COM object
        let (walker, cache) =
            unsafe { (uia.ControlViewWalker().map_err(fail)?, uia.CreateCacheRequest().map_err(fail)?) };
        for p in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_HasKeyboardFocusPropertyId,
            UIA_IsOffscreenPropertyId,
        ] {
            // SAFETY: as above
            unsafe { cache.AddProperty(p) }.map_err(fail)?;
        }
        Ok(State { uia, walker, cache, readings: VecDeque::new(), next: 1 })
    }

    fn read(s: &mut State) -> Result<Reading, String> {
        // SAFETY: no arguments; returns the window in front (or a null handle)
        let hwnd: HWND = unsafe { GetForegroundWindow() };
        if hwnd.is_invalid() {
            return Err("No window is in front.".into());
        }
        refuse_atlas(hwnd)?;
        let mut title = [0u16; 512];
        // SAFETY: writes at most title.len() characters into our buffer
        let n = unsafe { GetWindowTextW(hwnd, &mut title) };
        let window = String::from_utf16_lossy(&title[..usize::try_from(n).unwrap_or(0).min(title.len())]);
        // SAFETY: a COM call with a window handle the OS just gave us
        let root = unsafe { s.uia.ElementFromHandle(hwnd) }
            .map_err(|e| format!("Couldn't read that window ({})", e.message()))?;
        let mut reading = Reading { id: s.next, window, controls: Vec::new(), cut: false };
        s.next += 1;
        let mut controls = Controls::new();
        walk(s, &root, 0, &mut reading, &mut controls);
        s.readings.push_back((reading.id, controls));
        while s.readings.len() > super::KEEP_READINGS {
            s.readings.pop_front();
        }
        Ok(reading)
    }

    /// Depth first over the control view, from the cache (one round trip per element, not per property).
    fn walk(s: &State, parent: &IUIAutomationElement, depth: u8, out: &mut Reading, controls: &mut Controls) {
        if depth >= super::MAX_DEPTH {
            out.cut = true;
            return;
        }
        // SAFETY: COM calls on live objects owned by this thread
        let mut child = unsafe { s.walker.GetFirstChildElementBuildCache(parent, &s.cache) }.ok();
        while let Some(el) = child {
            if out.controls.len() >= super::MAX_CONTROLS {
                out.cut = true;
                return;
            }
            // SAFETY: cached property reads on a live element
            let offscreen = unsafe { el.CachedIsOffscreen() }.is_ok_and(windows::core::BOOL::as_bool);
            if !offscreen {
                let (name, ctype, rect, enabled, focused) = unsafe {
                    (
                        el.CachedName().map(|b| b.to_string()).unwrap_or_default(),
                        el.CachedControlType().map_or(0, |t| t.0),
                        el.CachedBoundingRectangle().unwrap_or_default(),
                        el.CachedIsEnabled().is_ok_and(windows::core::BOOL::as_bool),
                        el.CachedHasKeyboardFocus().is_ok_and(windows::core::BOOL::as_bool),
                    )
                };
                let role = super::role_name(ctype).to_owned();
                let value = if ctype == UIA_EditControlTypeId.0 || ctype == UIA_DocumentControlTypeId.0 {
                    text_of(&el)
                } else {
                    String::new()
                };
                let id = u32::try_from(out.controls.len() + 1).unwrap_or(u32::MAX);
                out.controls.push(Control {
                    id,
                    role,
                    name: super::cut(&name, super::NAME_MAX),
                    value,
                    rect: (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top),
                    enabled,
                    focused,
                    depth,
                });
                controls.push(el.clone());
                walk(s, &el, depth + 1, out, controls);
            }
            // SAFETY: as above
            child = unsafe { s.walker.GetNextSiblingElementBuildCache(&el, &s.cache) }.ok();
        }
    }

    /// A text field's or document's text (Value pattern, else Text pattern), cut short.
    fn text_of(el: &IUIAutomationElement) -> String {
        // SAFETY: pattern queries on a live element; both may fail (no such pattern), which means no text
        unsafe {
            if let Ok(v) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                && let Ok(t) = v.CurrentValue()
            {
                return super::cut(&t.to_string(), super::VALUE_MAX);
            }
            if let Ok(t) = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                && let Ok(r) = t.DocumentRange()
                && let Ok(text) = r.GetText(i32::try_from(super::VALUE_MAX).unwrap_or(2000))
            {
                return text.to_string();
            }
        }
        String::new()
    }

    /// The control `t` names, looked up in the reading it was shown in, if it is still what was shown (same name and
    /// role, live) and isn't Atlas's own.
    fn current(s: &State, t: &Target) -> Result<IUIAutomationElement, String> {
        let el = s
            .readings
            .iter()
            .find(|(id, _)| *id == t.reading)
            .and_then(|(_, c)| c.get(usize::try_from(t.control).ok()?.checked_sub(1)?))
            .ok_or_else(|| format!("Control {} isn't in a recent reading; look at the screen again.", t.control))?;
        let gone = || format!("The screen changed since control {} was read; look again.", t.control);
        // SAFETY: live (current, not cached) reads: the control as it is now
        let (name, role, pid) = unsafe {
            (
                el.CurrentName().map_err(|_| gone())?.to_string(),
                el.CurrentControlType().map_err(|_| gone())?.0,
                el.CurrentProcessId().map_err(|_| gone())?.cast_unsigned(),
            )
        };
        allowed(Some(pid).filter(|p| *p != 0), &program_of(pid))?;
        if super::same_control((&t.name, &t.role), (&super::cut(&name, super::NAME_MAX), super::role_name(role))) {
            Ok(el.clone())
        } else {
            Err(gone())
        }
    }

    fn press(s: &State, t: &Target) -> Result<Pressed, String> {
        let el = current(s, t)?;
        // SAFETY: pattern query and call on a live element
        if let Ok(p) = unsafe { el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) } {
            unsafe { p.Invoke() }.map_err(|e| format!("Pressing it failed ({})", e.message()))?;
            return Ok(Pressed::Done);
        }
        let r = unsafe { el.CurrentBoundingRectangle() }
            .map_err(|e| format!("Couldn't find where it is ({})", e.message()))?;
        if r.right <= r.left || r.bottom <= r.top {
            return Err("It isn't on the screen to click.".into());
        }
        Ok(Pressed::ClickAt(i32::midpoint(r.left, r.right), i32::midpoint(r.top, r.bottom)))
    }

    fn set_text(s: &State, t: &Target, text: &str) -> Result<String, String> {
        let el = current(s, t)?;
        // SAFETY: pattern query and call on a live element; the BSTR lives across the call
        let p = unsafe { el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }
            .map_err(|_| "That control doesn't take text; focus it and type instead.".to_owned())?;
        unsafe { p.SetValue(&BSTR::from(text)) }.map_err(|e| format!("Couldn't put the text in ({})", e.message()))?;
        Ok("Put the text in.".into())
    }

    pub fn on_screen(x: i32, y: i32) -> bool {
        // SAFETY: plain metric queries
        let (left, top, width, height) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        x >= left && y >= top && x < left + width && y < top + height
    }

    fn send(inputs: &[INPUT]) -> Result<(), String> {
        // SAFETY: a slice of fully initialised INPUTs and their size
        let sent = unsafe { SendInput(inputs, i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(40)) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            // blocked by UIPI: the window in front runs as administrator and Atlas doesn't
            Err("Windows blocked the input (the window in front may be running as administrator).".into())
        }
    }

    fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: data.cast_unsigned(),
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: gate::MARK,
                },
            },
        }
    }

    fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: gate::MARK },
            },
        }
    }

    fn click(x: i32, y: i32, button: Button, double: bool, held: &Held) -> Result<String, String> {
        check_point(x, y)?;
        held.check()?;
        // SAFETY: plain call; coordinates are physical pixels (the app is per-monitor DPI aware)
        unsafe { SetCursorPos(x, y) }.map_err(|e| format!("Couldn't move the mouse ({})", e.message()))?;
        let (down, up) = match button {
            Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        };
        for _ in 0..if double { 2 } else { 1 } {
            // again right before the press: what matters is what is there now
            check_point(x, y)?;
            held.check()?;
            send(&[mouse(down, 0), mouse(up, 0)])?;
        }
        Ok(format!("Clicked at {x},{y}."))
    }

    fn scroll(up: bool, amount: u32, held: &Held) -> Result<String, String> {
        // the wheel goes to the window under the mouse
        let mut at = POINT::default();
        // SAFETY: an out-parameter that outlives the call
        unsafe { GetCursorPos(&raw mut at) }.map_err(|e| format!("Couldn't find the mouse ({})", e.message()))?;
        let notches = i32::try_from(amount).unwrap_or(1);
        check_point(at.x, at.y)?;
        held.check()?;
        send(&[mouse(MOUSEEVENTF_WHEEL, if up { 120 } else { -120 } * notches)])?;
        Ok(format!("Scrolled {}.", if up { "up" } else { "down" }))
    }

    /// Text as Unicode key events (any character, emoji and diacritics included); a line break is Enter. One
    /// character at a time, each after its own check, so a text can't run on into Atlas.
    fn type_text(text: &str, held: &Held) -> Result<String, String> {
        for ch in text.chars().filter(|c| *c != '\r') {
            let mut inputs = Vec::with_capacity(4);
            if ch == '\n' {
                inputs.push(key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0)));
                inputs.push(key(VK_RETURN, 0, KEYEVENTF_KEYUP));
            } else {
                for &u in ch.encode_utf16(&mut [0u16; 2]).iter() {
                    inputs.push(key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE));
                    inputs.push(key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
            check_front()?;
            held.check()?;
            send(&inputs)?;
        }
        Ok("Typed it.".into())
    }

    /// Clicks and types with no check of whose window it is: Atlas's window came up right after the check.
    #[cfg(test)]
    pub fn unchecked_input(x: i32, y: i32, _held: &Held) {
        // SAFETY: plain call
        let _ = unsafe { SetCursorPos(x, y) };
        let _ = send(&[mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0)]);
        let _ = send(&[key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0)), key(VK_RETURN, 0, KEYEVENTF_KEYUP)]);
    }

    fn named_vk(name: &str) -> Option<VIRTUAL_KEY> {
        Some(match name {
            "enter" => VK_RETURN,
            "tab" => VK_TAB,
            "esc" => VK_ESCAPE,
            "backspace" => VK_BACK,
            "delete" => VK_DELETE,
            "up" => VK_UP,
            "down" => VK_DOWN,
            "left" => VK_LEFT,
            "right" => VK_RIGHT,
            "home" => VK_HOME,
            "end" => VK_END,
            "pageup" => VK_PRIOR,
            "pagedown" => VK_NEXT,
            "space" => VK_SPACE,
            f if f.starts_with('f') => {
                let n: u16 = f[1..].parse().ok().filter(|n| (1..=12).contains(n))?;
                VIRTUAL_KEY(VK_F1.0 + n - 1)
            }
            _ => return None,
        })
    }

    fn keys(c: Combo, held: &Held) -> Result<(), String> {
        let mut mods = Vec::new();
        if c.ctrl {
            mods.push(VK_CONTROL);
        }
        if c.alt {
            mods.push(VK_MENU);
        }
        let mut shift = c.shift;
        let vk = match c.key {
            Some(Key::Named(n)) => Some(named_vk(n).ok_or_else(|| format!("Unknown key: {n}"))?),
            Some(Key::Char(ch)) => {
                let mut u = [0u16; 2];
                let unit = ch.encode_utf16(&mut u)[0];
                // SAFETY: plain call: which key (and shift state) types this character on the current layout
                let scan = unsafe { VkKeyScanW(unit) };
                if scan == -1 {
                    return Err(format!("No key on this keyboard types \"{ch}\"."));
                }
                let [vk, state] = scan.to_le_bytes();
                shift |= state & 1 == 1;
                Some(VIRTUAL_KEY(u16::from(vk)))
            }
            None => None,
        };
        if shift {
            mods.push(VK_SHIFT);
        }
        let mut inputs: Vec<INPUT> = mods.iter().map(|m| key(*m, 0, KEYBD_EVENT_FLAGS(0))).collect();
        if let Some(vk) = vk {
            inputs.push(key(vk, 0, KEYBD_EVENT_FLAGS(0)));
            inputs.push(key(vk, 0, KEYEVENTF_KEYUP));
        }
        inputs.extend(mods.iter().rev().map(|m| key(*m, 0, KEYEVENTF_KEYUP)));
        check_front()?;
        held.check()?;
        send(&inputs)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::sync::Mutex;

    use x11rb::connection::Connection;
    use x11rb::protocol::res::{ClientIdMask, ClientIdSpec, ConnectionExt as _};
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::super::gate::Held;
    use super::super::process::program_of;
    use super::{Abilities, Action, Button, Combo, Key, Reading, UNKNOWN_OWNER, allowed};

    const READ_MISSING: &str =
        "Not on Linux yet: reading the window in front needs AT-SPI (the accessibility bus), coming later";

    /// XTEST's event types (xproto's KeyPress…MotionNotify numbers).
    const KEY_PRESS: u8 = 2;
    const KEY_RELEASE: u8 = 3;
    const BUTTON_PRESS: u8 = 4;
    const BUTTON_RELEASE: u8 = 5;
    const MOTION: u8 = 6;

    #[derive(Default)]
    pub struct Screen {
        x: Mutex<Option<(RustConnection, u32)>>,
    }

    pub fn abilities() -> Abilities {
        let input = if std::env::var_os("DISPLAY").is_none() {
            Err("Not on Wayland: a Wayland desktop doesn't let apps make clicks or key presses (an X11 session does)")
        } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            Ok("mouse and keyboard through XTEST, reaching X11 apps only (this is a Wayland session)")
        } else {
            Ok("mouse and keyboard through XTEST")
        };
        Abilities { read: Err(READ_MISSING), input }
    }

    pub fn on_screen(x: i32, y: i32) -> bool {
        let Ok((conn, screen)) = x11rb::connect(None) else { return false };
        conn.setup()
            .roots
            .get(screen)
            .is_some_and(|s| x >= 0 && y >= 0 && x < i32::from(s.width_in_pixels) && y < i32::from(s.height_in_pixels))
    }

    impl Screen {
        #[allow(clippy::unused_self)] // the same shape as the Windows reader, which keeps state
        pub fn read(&self) -> Result<Reading, String> {
            Err(READ_MISSING.into())
        }

        fn with_x<R>(&self, f: impl FnOnce(&RustConnection, u32) -> Result<R, String>) -> Result<R, String> {
            let mut guard = self.x.lock().map_err(|_| "Screen control stopped".to_owned())?;
            if guard.is_none() {
                abilities().input.map_err(str::to_owned)?;
                let (conn, screen) = x11rb::connect(None).map_err(|e| format!("Couldn't reach the X server ({e})"))?;
                let root = conn.setup().roots.get(screen).map(|s| s.root).ok_or("The X server has no screen")?;
                x11rb::protocol::xtest::get_version(&conn, 2, 2)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .ok_or("This X server can't take made-up input (no XTEST extension)")?;
                *guard = Some((conn, root));
            }
            let (conn, root) = guard.as_ref().ok_or("No X connection")?;
            let r = f(conn, *root);
            let _ = conn.sync();
            r
        }

        pub fn act(&self, action: &Action, held: &Held) -> Result<String, String> {
            match action {
                Action::Press(_) | Action::SetText(..) | Action::Focus(_) => Err(READ_MISSING.into()),
                Action::Click { x, y, button, double } => self.with_x(|c, root| {
                    check_point(c, root, *x, *y)?;
                    held.check()?;
                    fake(c, MOTION, 0, root, *x, *y)?;
                    let b = if *button == Button::Left { 1 } else { 3 };
                    for _ in 0..if *double { 2 } else { 1 } {
                        // again right before the press: what matters is what is there now
                        check_point(c, root, *x, *y)?;
                        held.check()?;
                        fake(c, BUTTON_PRESS, b, root, 0, 0)?;
                        fake(c, BUTTON_RELEASE, b, root, 0, 0)?;
                    }
                    Ok(format!("Clicked at {x},{y}."))
                }),
                Action::Scroll { up, amount } => self.with_x(|c, root| {
                    let b = if *up { 4 } else { 5 };
                    for _ in 0..*amount {
                        check_mouse(c, root)?;
                        held.check()?;
                        fake(c, BUTTON_PRESS, b, root, 0, 0)?;
                        fake(c, BUTTON_RELEASE, b, root, 0, 0)?;
                    }
                    Ok(format!("Scrolled {}.", if *up { "up" } else { "down" }))
                }),
                Action::Type(text) => self.with_x(|c, root| {
                    for ch in text.chars().filter(|c| *c != '\r') {
                        let sym = if ch == '\n' { 0xff0d } else { keysym_of_char(ch) };
                        // before every character: the focus may move to Atlas meanwhile
                        check_front(c, root)?;
                        held.check()?;
                        tap(c, root, sym)?;
                    }
                    Ok("Typed it.".into())
                }),
                Action::Keys(k) => {
                    let combo = super::parse_combo(k)?;
                    self.with_x(|c, root| {
                        check_front(c, root)?;
                        held.check()?;
                        combo_keys(c, root, combo)
                    })
                    .map(|()| format!("Pressed {k}."))
                }
            }
        }
    }

    /// The process that owns window `w`: as the X server knows it (the X-Resource extension; a window can't get this
    /// wrong or leave it out), else as the window says (`_NET_WM_PID`).
    fn pid_of(c: &RustConnection, w: u32) -> Option<u32> {
        let spec = ClientIdSpec { client: w, mask: ClientIdMask::LOCAL_CLIENT_PID };
        let known = c.res_query_client_ids(&[spec]).ok().and_then(|r| r.reply().ok());
        if let Some(pid) = known.and_then(|r| r.ids.first().and_then(|id| id.value.first().copied())) {
            return Some(pid);
        }
        let atom = c.intern_atom(false, b"_NET_WM_PID").ok()?.reply().ok()?.atom;
        c.get_property(false, w, atom, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?.value32()?.next()
    }

    fn check_window(c: &RustConnection, w: u32) -> Result<(), String> {
        let pid = pid_of(c, w);
        allowed(pid, &pid.map(program_of).unwrap_or_default())
    }

    /// The window under a point: every window from the root down to the innermost is asked (a window manager's frame
    /// sits above the app's own window). Over the bare desktop there is none, and nothing to refuse.
    fn check_point(c: &RustConnection, root: u32, x: i32, y: i32) -> Result<(), String> {
        let (x, y) = (i16::try_from(x).unwrap_or(0), i16::try_from(y).unwrap_or(0));
        let mut w = root;
        for _ in 0..32 {
            let under = c.translate_coordinates(root, w, x, y).ok().and_then(|r| r.reply().ok());
            w = under.ok_or(UNKNOWN_OWNER)?.child;
            if w == 0 {
                return Ok(());
            }
            check_window(c, w)?;
        }
        Err(UNKNOWN_OWNER.into())
    }

    fn check_mouse(c: &RustConnection, root: u32) -> Result<(), String> {
        let at = c.query_pointer(root).ok().and_then(|r| r.reply().ok()).ok_or(UNKNOWN_OWNER)?;
        check_point(c, root, i32::from(at.root_x), i32::from(at.root_y))
    }

    /// The window that gets the keyboard, and the windows around it.
    fn check_front(c: &RustConnection, root: u32) -> Result<(), String> {
        let mut w = c.get_input_focus().ok().and_then(|r| r.reply().ok()).ok_or(UNKNOWN_OWNER)?.focus;
        if w == 1 {
            // PointerRoot: the keyboard follows the mouse
            return check_mouse(c, root);
        }
        if w == 0 || w == root {
            return Err("No window has the keyboard; click one first.".into());
        }
        for _ in 0..32 {
            check_window(c, w)?;
            w = c.query_tree(w).ok().and_then(|r| r.reply().ok()).ok_or(UNKNOWN_OWNER)?.parent;
            if w == 0 || w == root {
                return Ok(());
            }
        }
        Err(UNKNOWN_OWNER.into())
    }

    /// A click on a point and Enter with no check of whose window it is: Atlas's window came up right after it.
    #[cfg(test)]
    pub fn unchecked_input(x: i32, y: i32, _held: &Held) {
        let done = Screen::default().with_x(|c, root| {
            fake(c, MOTION, 0, root, x, y)?;
            fake(c, BUTTON_PRESS, 1, root, 0, 0)?;
            fake(c, BUTTON_RELEASE, 1, root, 0, 0)?;
            tap(c, root, 0xff0d)
        });
        assert_eq!(done, Ok(()));
    }

    /// Presses a combination as if you did: no check, no gate (the hotkey's own test).
    #[cfg(test)]
    pub fn unchecked_keys(text: &str) -> Result<(), String> {
        let combo = super::parse_combo(text)?;
        Screen::default().with_x(|c, root| combo_keys(c, root, combo))
    }

    fn fake(c: &RustConnection, kind: u8, detail: u8, root: u32, x: i32, y: i32) -> Result<(), String> {
        let (x, y) = (i16::try_from(x).unwrap_or(0), i16::try_from(y).unwrap_or(0));
        c.xtest_fake_input(kind, detail, 0, root, x, y, 0)
            .map(drop)
            .map_err(|e| format!("The X server refused the input ({e})"))
    }

    /// The X keysym for a character: Latin-1 is its own code, anything else is 0x0100_0000 + the code point.
    pub(super) fn keysym_of_char(ch: char) -> u32 {
        let cp = u32::from(ch);
        if (0x20..=0x7e).contains(&cp) || (0xa0..=0xff).contains(&cp) { cp } else { 0x0100_0000 + cp }
    }

    fn keysym_of_named(name: &str) -> Option<u32> {
        Some(match name {
            "enter" => 0xff0d,
            "tab" => 0xff09,
            "esc" => 0xff1b,
            "backspace" => 0xff08,
            "delete" => 0xffff,
            "home" => 0xff50,
            "left" => 0xff51,
            "up" => 0xff52,
            "right" => 0xff53,
            "down" => 0xff54,
            "pageup" => 0xff55,
            "pagedown" => 0xff56,
            "end" => 0xff57,
            "space" => 0x20,
            f if f.starts_with('f') => 0xffbe + f[1..].parse::<u32>().ok().filter(|n| (1..=12).contains(n))? - 1,
            _ => return None,
        })
    }

    /// The keyboard map: which keycode (and whether with shift) types `sym`; else a spare keycode to borrow.
    struct Map {
        min: u8,
        per: usize,
        syms: Vec<u32>,
    }

    impl Map {
        fn load(c: &RustConnection) -> Result<Self, String> {
            let setup = c.setup();
            let (min, max) = (setup.min_keycode, setup.max_keycode);
            let r = c
                .get_keyboard_mapping(min, max - min + 1)
                .ok()
                .and_then(|x| x.reply().ok())
                .ok_or("Couldn't read the keyboard map")?;
            Ok(Self { min, per: usize::from(r.keysyms_per_keycode).max(1), syms: r.keysyms })
        }

        fn find(&self, sym: u32) -> Option<(u8, bool)> {
            self.syms.chunks(self.per).enumerate().find_map(|(i, s)| {
                let code = self.min.checked_add(u8::try_from(i).ok()?)?;
                match s.iter().position(|x| *x == sym)? {
                    0 => Some((code, false)),
                    1 => Some((code, true)),
                    _ => None,
                }
            })
        }

        fn spare(&self) -> Option<u8> {
            self.syms
                .chunks(self.per)
                .enumerate()
                .rev()
                .find(|(_, s)| s.iter().all(|x| *x == 0))
                .and_then(|(i, _)| self.min.checked_add(u8::try_from(i).ok()?))
        }
    }

    /// Presses and releases the key for `sym` (with shift if the map says so). A character no key types is typed
    /// by giving a spare keycode that keysym for a moment, then putting the map back (what xdotool does).
    ///
    /// Whatever fails on the way, the keys are released and the map is put back before the error is returned, so
    /// nothing stays held or changed for other apps (REVIEW.md R10-R8).
    fn tap(c: &RustConnection, root: u32, sym: u32) -> Result<(), String> {
        let map = Map::load(c)?;
        let shift_code = map.find(0xffe1).map(|(k, _)| k);
        let Some((code, shifted)) = map.find(sym) else {
            let spare = map.spare().ok_or("No free key to type that character with")?;
            let r = c
                .change_keyboard_mapping(1, spare, 1, &[sym])
                .map(drop)
                .map_err(|e| e.to_string())
                .and_then(|()| c.sync().map_err(|e| e.to_string()))
                .and_then(|()| held(c, root, &[], Some(spare)));
            let _ = c.sync();
            let _ = c.change_keyboard_mapping(1, spare, 1, &[0]);
            return r;
        };
        held(c, root, shift_code.filter(|_| shifted).as_slice(), Some(code))
    }

    /// Presses `mods`, taps `code`, and always releases everything it pressed.
    fn held(c: &RustConnection, root: u32, mods: &[u8], code: Option<u8>) -> Result<(), String> {
        with_mods(c, root, mods, || {
            let Some(code) = code else { return Ok(()) };
            let pressed = fake(c, KEY_PRESS, code, root, 0, 0);
            let released = fake(c, KEY_RELEASE, code, root, 0, 0);
            pressed.and(released)
        })
    }

    fn with_mods(
        c: &RustConnection,
        root: u32,
        mods: &[u8],
        inner: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        let mut r = mods.iter().try_for_each(|m| fake(c, KEY_PRESS, *m, root, 0, 0));
        if r.is_ok() {
            r = inner();
        }
        for m in mods.iter().rev() {
            // releasing a key that wasn't pressed does nothing
            let up = fake(c, KEY_RELEASE, *m, root, 0, 0);
            r = r.and(up);
        }
        r
    }

    fn combo_keys(c: &RustConnection, root: u32, combo: Combo) -> Result<(), String> {
        let map = Map::load(c)?;
        let mods: Vec<u8> = [(combo.ctrl, 0xffe3), (combo.alt, 0xffe9), (combo.shift, 0xffe1)]
            .iter()
            .filter(|(on, _)| *on)
            .filter_map(|(_, sym)| map.find(*sym).map(|(k, _)| k))
            .collect();
        let sym = match combo.key {
            Some(Key::Named(n)) => Some(keysym_of_named(n).ok_or_else(|| format!("Unknown key: {n}"))?),
            Some(Key::Char(ch)) => Some(keysym_of_char(ch)),
            None => None,
        };
        with_mods(c, root, &mods, || sym.map_or(Ok(()), |s| tap(c, root, s)))
    }
}

#[cfg(all(test, not(windows)))]
pub(crate) use imp::unchecked_keys;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_combos_read_like_pc_js() {
        assert_eq!(
            parse_combo("ctrl+shift+t").unwrap(),
            Combo { ctrl: true, shift: true, alt: false, key: Some(Key::Char('t')) }
        );
        assert_eq!(
            parse_combo("Control + S").unwrap(),
            Combo { ctrl: true, key: Some(Key::Char('s')), ..Combo::default() }
        );
        assert_eq!(
            parse_combo("alt+f4").unwrap(),
            Combo { alt: true, key: Some(Key::Named("f4")), ..Combo::default() }
        );
        assert_eq!(parse_combo("Return").unwrap().key, Some(Key::Named("enter")));
        assert_eq!(parse_combo("escape").unwrap().key, Some(Key::Named("esc")));
        assert_eq!(parse_combo("del").unwrap().key, Some(Key::Named("delete")));
        assert_eq!(parse_combo("ctrl").unwrap(), Combo { ctrl: true, ..Combo::default() });
        assert!(parse_combo("win+r").unwrap_err().contains("open_app"));
        assert!(parse_combo("ctrl+banana").unwrap_err().contains("Unknown key"));
        assert!(parse_combo("a+b").is_err());
        assert!(parse_combo("").is_err());
        assert!(parse_combo("+").is_err());
    }

    #[test]
    fn roles_have_words() {
        assert_eq!(role_name(50_000), "button");
        assert_eq!(role_name(50_004), "edit");
        assert_eq!(role_name(50_030), "document");
        assert_eq!(role_name(50_040), "app bar");
        assert_eq!(role_name(50_041), "control");
        assert_eq!(role_name(0), "control");
        assert_eq!(role_name(-5), "control");
    }

    #[test]
    fn a_reading_reads_as_lines() {
        let r = Reading {
            id: 3,
            window: "Untitled - Notepad".into(),
            controls: vec![
                Control {
                    id: 1,
                    role: "document".into(),
                    name: "Text editor".into(),
                    value: "hi\nthere".into(),
                    rect: (0, 40, 800, 600),
                    enabled: true,
                    focused: true,
                    depth: 0,
                },
                Control {
                    id: 2,
                    role: "button".into(),
                    name: "Save".into(),
                    value: String::new(),
                    rect: (10, 5, 60, 24),
                    enabled: false,
                    focused: false,
                    depth: 1,
                },
            ],
            cut: true,
        };
        let d = r.describe();
        assert!(d.contains("[1] document \"Text editor\" = \"hi\\nthere\" at 0,40 800x600 (focused)"));
        assert!(d.contains("  [2] button \"Save\" at 10,5 60x24 (disabled)"));
        assert!(d.ends_with("(more controls than shown)\n"));
    }

    #[test]
    fn every_action_is_a_write() {
        assert!(Action::Type("x".into()).writes());
        assert!(Action::Press(target(1)).writes());
    }

    fn target(control: u32) -> Target {
        Target { reading: 1, control, name: "Save".into(), role: "button".into() }
    }

    #[test]
    fn atlas_is_recognised_by_process_and_by_program() {
        assert!(is_atlas(std::process::id(), "anything.exe"));
        // the Electron Atlas, a second Atlas Native, the installer's launcher
        for p in ["Atlas.exe", "atlas.exe", "ATLAS.EXE", "atlas", "Atlas Native.exe"] {
            assert!(is_atlas(0, p), "{p}");
        }
        assert_eq!(allowed(Some(0), "Atlas.exe"), Err(OWN_WINDOW.into()));
        assert_eq!(allowed(Some(0), "notepad.exe"), Ok(()));
        // whose window it is can't be told: it might be Atlas's
        for unknown in [allowed(None, ""), allowed(None, "notepad.exe"), allowed(Some(0), "")] {
            assert_eq!(unknown, Err(UNKNOWN_OWNER.into()));
        }
        for p in ["notepad.exe", "atlasvpn.exe", "", "firefox"] {
            assert!(!is_atlas(0, p), "{p}");
        }
    }

    #[test]
    fn atlas_own_hotkey_is_refused_before_any_key_is_pressed() {
        for k in ["ctrl+shift+space", "Shift + Control + Space"] {
            assert_eq!(Screen::default().act(&Action::Keys(k.into())), Err(OWN_HOTKEY.into()));
        }
        for k in ["ctrl+space", "ctrl+shift+t", "ctrl+alt+shift+space"] {
            assert!(!is_own_hotkey(parse_combo(k).unwrap()), "{k}");
        }
    }

    /// Runs only as the other program in the X11 tests: a window at 100,100 that isn't Atlas's, for half a minute.
    #[cfg(not(windows))]
    #[test]
    #[ignore = "started by the X11 tests"]
    fn another_programs_x11_window() {
        let Some(file) = std::env::var_os("ATLAS_TEST_WINDOW") else { return };
        let x = X11::new();
        let w = x.window(0);
        std::fs::write(file, w.to_string()).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(30));
    }

    #[cfg(not(windows))]
    struct X11 {
        c: x11rb::rust_connection::RustConnection,
        root: u32,
    }

    #[cfg(not(windows))]
    impl X11 {
        fn new() -> Self {
            use x11rb::connection::Connection as _;
            let (c, n) = x11rb::connect(None).unwrap();
            let root = c.setup().roots[n].root;
            Self { c, root }
        }

        /// A window at 100,100, 200 by 200.
        fn window(&self, events: u32) -> u32 {
            use x11rb::connection::Connection as _;
            use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, EventMask, WindowClass};
            use x11rb::wrapper::ConnectionExt as _;
            let w = self.c.generate_id().unwrap();
            let aux = CreateWindowAux::new().override_redirect(1).event_mask(EventMask::from(events));
            self.c.create_window(0, w, self.root, 100, 100, 200, 200, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
            self.c.map_window(w).unwrap();
            self.c.sync().unwrap();
            w
        }

        /// Brings a window up with the keyboard.
        fn front(&self, w: u32) {
            use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _, InputFocus, StackMode};
            use x11rb::wrapper::ConnectionExt as _;
            let up = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
            self.c.configure_window(w, &up).unwrap();
            self.c.set_input_focus(InputFocus::PARENT, w, 0u32).unwrap();
            self.c.sync().unwrap();
        }

        /// The window of another program (this test binary again, as its own process).
        #[allow(clippy::zombie_processes)] // each test kills and waits for it
        fn other_program() -> (std::process::Child, u32) {
            let file = std::env::temp_dir().join(format!("atlas-other-window-{}", std::process::id()));
            let _ = std::fs::remove_file(&file);
            let name = "platform::screen::tests::another_programs_x11_window";
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([name, "--exact", "--ignored"])
                .env("ATLAS_TEST_WINDOW", &file)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            for _ in 0..200 {
                if let Some(w) = std::fs::read_to_string(&file).ok().and_then(|t| t.parse().ok()) {
                    let _ = std::fs::remove_file(&file);
                    return (child, w);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            panic!("the other program's window never came");
        }
    }

    #[cfg(not(windows))]
    fn everything_at(x: i32) -> [Action; 4] {
        [
            Action::Click { x, y: 150, button: Button::Left, double: false },
            Action::Scroll { up: true, amount: 1 },
            Action::Type("yes".into()),
            Action::Keys("enter".into()),
        ]
    }

    /// A window of this very process, focused, with nothing on it that says whose it is (no `_NET_WM_PID`): nothing
    /// may be typed, pressed, clicked or scrolled in it, nor in a window inside it.
    #[cfg(not(windows))]
    #[test]
    #[ignore = "needs an X server; CI runs it under Xvfb"]
    fn atlas_own_x11_window_is_off_limits() {
        use x11rb::protocol::xproto::ConnectionExt as _;
        use x11rb::wrapper::ConnectionExt as _;
        let _turn = gate::test_turn();
        let x = X11::new();
        let screen = Screen::default();
        let ours = x.window(0);
        let inside = x.window(0);
        x.c.reparent_window(inside, ours, 0, 0).unwrap();
        x.c.warp_pointer(0u32, x.root, 0, 0, 0, 0, 150, 150).unwrap();
        x.c.sync().unwrap();
        for w in [ours, inside] {
            x.front(w);
            for a in &everything_at(150) {
                assert_eq!(screen.act(a), Err(OWN_WINDOW.into()), "{a:?}");
            }
        }
        let (mut other, theirs) = X11::other_program();
        x.front(theirs);
        for a in &everything_at(150) {
            assert!(screen.act(a).is_ok(), "{a:?}: {:?}", screen.act(a));
        }
        let _ = other.kill();
        let _ = other.wait();
    }

    /// What an Atlas window does with input: a thread that reads its events as the UI thread does, sometimes late,
    /// and asks the gate about each. Returns (reached the window, let through).
    #[cfg(not(windows))]
    fn atlas_window_thread(
        w: std::sync::mpsc::Sender<u32>,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> std::thread::JoinHandle<(u32, u32)> {
        use std::sync::atomic::Ordering;
        use std::time::Duration;
        use x11rb::connection::Connection as _;
        use x11rb::protocol::Event;
        use x11rb::protocol::xproto::EventMask;
        std::thread::spawn(move || {
            let x = X11::new();
            w.send(x.window((EventMask::KEY_PRESS | EventMask::BUTTON_PRESS).into())).unwrap();
            gate::set_ui(|| true); // it goes round by itself all the time
            let (mut reached, mut accepted, mut round) = (0, 0, 0u32);
            while !stop.load(Ordering::Relaxed) {
                round += 1;
                gate::round_began();
                while let Some(e) = x.c.poll_for_event().unwrap() {
                    if matches!(e, Event::KeyPress(_) | Event::ButtonPress(_)) {
                        reached += 1;
                        accepted += u32::from(!gate::locked());
                    }
                }
                // the worst moment to be slow: input read, the pass not yet over
                std::thread::sleep(Duration::from_millis(if round % 7 == 0 { 300 } else { 1 }));
                gate::round_ended();
            }
            (reached, accepted)
        })
    }

    /// REVIEW.md R10-R11: Atlas's window and another program's change places all the time while a bot clicks and
    /// types. The check alone lets some of it land in Atlas's window; the window must accept none of it.
    #[cfg(not(windows))]
    #[test]
    #[ignore = "needs an X server; CI runs it under Xvfb"]
    fn nothing_lands_when_atlas_comes_up_between_the_check_and_the_input() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::{Duration, Instant};
        let _turn = gate::test_turn();
        let (mut other, theirs) = X11::other_program();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let atlas = atlas_window_thread(tx, stop.clone());
        let ours = rx.recv().unwrap();
        let swapper = std::thread::spawn({
            let stop = stop.clone();
            move || {
                let x = X11::new();
                while !stop.load(Ordering::Relaxed) {
                    x.front(ours);
                    std::thread::sleep(Duration::from_micros(700));
                    x.front(theirs);
                    std::thread::sleep(Duration::from_micros(700));
                }
            }
        });
        let screen = Screen::default();
        let (started, mut done) = (Instant::now(), 0);
        while started.elapsed() < Duration::from_secs(20) {
            for a in &everything_at(150) {
                done += u32::from(screen.act(a).is_ok());
            }
            // let the gate open between bursts, or it would simply be shut all the time
            while gate::closed() {
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(u64::from(done % 5) * 60));
        }
        stop_swapping(&stop, swapper);
        let _ = (other.kill(), other.wait());
        let (reached, accepted) = atlas.join().unwrap();
        println!("{done} actions went through; {reached} events reached Atlas's window; it accepted {accepted}");
        assert!(done > 0 && reached > 0, "the race never happened, so this proves nothing");
        assert_eq!(accepted, 0);
    }

    #[cfg(not(windows))]
    fn stop_swapping(stop: &std::sync::atomic::AtomicBool, swapper: std::thread::JoinHandle<()>) {
        // long enough for the window's thread to read everything
        std::thread::sleep(std::time::Duration::from_millis(700));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        swapper.join().unwrap();
    }

    /// Stop, pressed while a bot types a long text elsewhere, ends the typing within a second, and in between pieces
    /// approvals work.
    #[cfg(not(windows))]
    #[test]
    #[ignore = "needs an X server; CI runs it under Xvfb"]
    fn stop_ends_long_typing_and_you_can_answer_meanwhile() {
        use std::time::{Duration, Instant};
        let _turn = gate::test_turn();
        let (mut other, theirs) = X11::other_program();
        X11::new().front(theirs);
        let typing =
            std::thread::spawn(|| (Screen::default().act(&Action::Type("a long text ".repeat(200))), Instant::now()));
        let (started, mut open) = (Instant::now(), 0);
        while started.elapsed() < Duration::from_secs(3) {
            open += u32::from(!gate::locked());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(open > 50, "approvals were locked nearly all the time ({open} of 600 looks)");
        let pressed = Instant::now();
        gate::stop();
        let (result, ended) = typing.join().unwrap();
        let _ = (other.kill(), other.wait());
        assert!(result.unwrap_err().starts_with("Stopped."));
        println!("stopped after {:?}", ended - pressed);
        assert!(ended - pressed < Duration::from_secs(1));
    }

    /// The certain case: input aimed straight at Atlas's window, as if the check had passed just before it came up.
    /// None is accepted, and your own input right afterwards is.
    #[cfg(not(windows))]
    #[test]
    #[ignore = "needs an X server; CI runs it under Xvfb"]
    fn atlas_x11_window_ignores_a_bots_input_and_hears_you_again() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Duration;
        let _turn = gate::test_turn();
        let run = |bot: bool| {
            let stop = Arc::new(AtomicBool::new(false));
            let (tx, rx) = std::sync::mpsc::channel();
            let atlas = atlas_window_thread(tx, stop.clone());
            X11::new().front(rx.recv().unwrap());
            let held = gate::Run::start().hold().unwrap();
            if bot {
                imp::unchecked_input(150, 150, &held);
                drop(held);
            } else {
                // you, after a bot has finished
                drop(held);
                while gate::closed() {
                    std::thread::sleep(Duration::from_millis(10));
                }
                unchecked_keys("enter").unwrap();
            }
            std::thread::sleep(Duration::from_millis(800));
            stop.store(true, Ordering::Relaxed);
            atlas.join().unwrap()
        };
        assert_eq!(run(true), (2, 0));
        assert_eq!(run(false), (1, 1));
    }

    /// The same on Windows: a topmost window of this process under the point (a click, the wheel), then in front
    /// (typing, keys, reading) when Windows lets the test bring it there.
    #[cfg(windows)]
    #[test]
    #[ignore = "opens a window; CI runs it"]
    #[allow(unsafe_code)] // a plain Win32 window for the test
    fn atlas_own_window_is_off_limits() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetForegroundWindow, SetCursorPos, SetForegroundWindow, WS_EX_TOPMOST,
            WS_POPUP, WS_VISIBLE,
        };
        use windows::core::w;
        // "Edit" is a window class Windows itself provides, so none has to be registered
        let style = WS_POPUP | WS_VISIBLE;
        // SAFETY: a system class, no menu, no parent, no module needed
        let hwnd = unsafe {
            CreateWindowExW(WS_EX_TOPMOST, w!("Edit"), w!("t"), style, 100, 100, 300, 300, None, None, None, None)
        }
        .unwrap();
        let _turn = gate::test_turn();
        let screen = Screen::default();
        let click = Action::Click { x: 200, y: 200, button: Button::Left, double: false };
        assert_eq!(screen.act(&click), Err(OWN_WINDOW.into()));
        // SAFETY: plain calls with our own window
        let front = unsafe {
            let _ = SetCursorPos(200, 200);
            let _ = SetForegroundWindow(hwnd);
            GetForegroundWindow() == hwnd
        };
        assert_eq!(screen.act(&Action::Scroll { up: true, amount: 1 }), Err(OWN_WINDOW.into()));
        println!("our window in front: {front}");
        if front {
            assert_eq!(screen.act(&Action::Type("yes".into())), Err(OWN_WINDOW.into()));
            assert_eq!(screen.act(&Action::Keys("enter".into())), Err(OWN_WINDOW.into()));
            assert_eq!(screen.read(), Err(OWN_WINDOW.into()));
        }
        // SAFETY: our own window, on the thread that made it
        let _ = unsafe { DestroyWindow(hwnd) };
    }

    /// REVIEW.md R10-R11 on Windows: a bot's click and Enter aimed straight at Atlas's window, as if it had come up
    /// right after the check. They arrive, and every message is recognised as made up, even with the gate open (as
    /// input from another program, such as the Electron Atlas's bots, would find it).
    #[cfg(windows)]
    #[test]
    #[ignore = "opens a window; CI runs it"]
    #[allow(unsafe_code)] // a plain Win32 window and its message queue
    fn atlas_window_recognises_a_bots_input() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, SetForegroundWindow,
            WM_CHAR, WM_KEYDOWN, WM_LBUTTONDOWN, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
        };
        use windows::core::w;
        let _turn = gate::test_turn();
        // SAFETY: a system class, no menu, no parent, no module needed; all on this thread
        let hwnd = unsafe {
            let style = WS_POPUP | WS_VISIBLE;
            CreateWindowExW(WS_EX_TOPMOST, w!("Edit"), w!("t"), style, 100, 100, 300, 300, None, None, None, None)
        }
        .unwrap();
        // SAFETY: our own window
        let _ = unsafe { SetForegroundWindow(hwnd) };
        let held = gate::Run::start().hold().unwrap();
        imp::unchecked_input(200, 200, &held);
        assert!(gate::closed());
        drop(held);
        let (mut reached, mut accepted) = (0, 0);
        for _ in 0..100 {
            let mut m = MSG::default();
            // SAFETY: an out-parameter that outlives the calls; messages of this thread
            while unsafe { PeekMessageW(&raw mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                if [WM_LBUTTONDOWN, WM_KEYDOWN, WM_CHAR].contains(&m.message) {
                    reached += 1;
                    accepted += u32::from(!gate::made_up_input());
                }
                // SAFETY: the message just read
                unsafe { DispatchMessageW(&raw const m) };
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // SAFETY: our own window, on the thread that made it
        let _ = unsafe { DestroyWindow(hwnd) };
        println!("{reached} messages reached the window; {accepted} not recognised");
        assert!(reached > 0, "nothing arrived, so this proves nothing");
        assert_eq!(accepted, 0);
        assert!(!gate::closed(), "the gate opened again");
    }

    #[test]
    fn a_changed_control_is_not_the_same_control() {
        assert!(same_control(("Save", "button"), ("Save", "button")));
        assert!(!same_control(("Save", "button"), ("Delete", "button")));
        assert!(!same_control(("Save", "button"), ("Save", "menu item")));
    }

    /// Notepad, read and typed into through UI Automation and SendInput: needs a Windows desktop session (CI).
    #[cfg(windows)]
    #[test]
    #[ignore = "opens Notepad and types into it; CI runs it"]
    fn notepad_is_read_typed_into_and_read_back() {
        use std::time::Duration;
        let mut notepad = std::process::Command::new("notepad.exe").spawn().unwrap();
        let screen = Screen::default();
        // the new window takes a moment to come to the front
        let mut reading = Reading::default();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(250));
            if let Ok(r) = screen.read()
                && r.window.contains("Notepad")
            {
                reading = r;
                break;
            }
        }
        assert!(
            reading.window.contains("Notepad"),
            "Notepad never came to the front: {:?}",
            screen.read().map(|r| r.window)
        );
        println!("{}", reading.describe());
        let editor = reading
            .controls
            .iter()
            .find(|c| c.role == "edit" || c.role == "document")
            .unwrap_or_else(|| panic!("no text area in {}", reading.describe()));
        let area = reading.target(editor.id).unwrap();
        screen.act(&Action::Focus(area.clone())).unwrap();
        let text = "Atlas typed this: Ẹ ṣé, 👍🏾 & (1+1)=2";
        screen.act(&Action::Type(text.into())).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let after = screen.read().unwrap();
        let typed = after.controls.iter().find(|c| c.role == editor.role).map(|c| c.value.clone()).unwrap_or_default();
        assert!(typed.contains(text), "read back {typed:?}");
        // a key combination: select all, then type over it
        screen.act(&Action::Keys("ctrl+a".into())).unwrap();
        screen.act(&Action::Type("replaced".into())).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let after = screen.read().unwrap();
        let typed = after.controls.iter().find(|c| c.role == editor.role).map(|c| c.value.clone()).unwrap_or_default();
        assert!(typed.starts_with("replaced"), "read back {typed:?}");
        // what was approved is what counts: another name, a number nobody read, a reading long gone are all refused
        assert!(screen.act(&Action::Focus(Target { name: "Delete".into(), ..area.clone() })).is_err());
        assert!(screen.act(&Action::Press(Target { control: 9999, ..area.clone() })).is_err());
        assert!(screen.act(&Action::Focus(area.clone())).is_ok(), "an earlier reading still means its own control");
        for _ in 0..KEEP_READINGS {
            screen.read().unwrap();
        }
        assert!(screen.act(&Action::Focus(area)).is_err(), "a reading that is no longer kept");
        let _ = notepad.kill();
        let _ = notepad.wait();
    }

    #[cfg(not(windows))]
    #[test]
    fn x11_keysyms_for_characters() {
        assert_eq!(imp::keysym_of_char('a'), 0x61);
        assert_eq!(imp::keysym_of_char('é'), 0xe9);
        assert_eq!(imp::keysym_of_char('ẹ'), 0x0100_1eb9);
        assert_eq!(imp::keysym_of_char('👍'), 0x0101_f44d);
    }
}
