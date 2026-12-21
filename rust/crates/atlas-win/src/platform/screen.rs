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
//! **A number means what you saw.** Control numbers come from the last [`Screen::read`]; acting on one checks first
//! that the control is still there with the same name and role, and refuses ("the screen changed; look again")
//! otherwise, so a stale number can never press a different button.
//!
//! **Threads.** UI Automation calls into other apps and can wait on them, so it runs on its own thread (COM's
//! multithreaded apartment), started the first time it's needed and asleep on a channel otherwise: nothing runs
//! while Atlas isn't using the screen. Calls block: use them from a worker, never the UI thread.

use std::fmt::Write as _;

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
    /// The window's title.
    pub window: String,
    /// The controls, in reading order (top to bottom of the tree).
    pub controls: Vec<Control>,
    /// More controls than [`MAX_CONTROLS`] or deeper than [`MAX_DEPTH`]: some were left out.
    pub cut: bool,
}

/// The most controls one reading returns.
pub const MAX_CONTROLS: usize = 400;
/// How deep a reading goes.
pub const MAX_DEPTH: u8 = 14;
/// The most characters of a control's text a reading returns.
pub const VALUE_MAX: usize = 2000;

impl Reading {
    /// The reading as the model sees it: one line per control.
    #[must_use]
    pub fn describe(&self) -> String {
        let mut out = format!("The window in front: \"{}\"\n", self.window);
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
    Press(u32),
    /// Put text into a control (replacing what's there).
    SetText(u32, String),
    /// Move the keyboard focus to a control.
    Focus(u32),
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
            Action::Keys(k) => {
                parse_combo(k)?;
            }
            _ => {}
        }
        self.inner.act(action)
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // COM (UI Automation) and SendInput: every unsafe block is one documented Win32/COM call
mod imp {
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Mutex, OnceLock};

    use windows::Win32::Foundation::HWND;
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
        GetForegroundWindow, GetSystemMetrics, GetWindowTextW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
        SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetCursorPos,
    };
    use windows::core::BSTR;

    use super::{Abilities, Action, Button, Combo, Control, Key, Reading};

    /// The UI Automation thread's state: the automation object and the last reading's controls.
    struct State {
        uia: IUIAutomation,
        walker: IUIAutomationTreeWalker,
        cache: IUIAutomationCacheRequest,
        last: Vec<(IUIAutomationElement, String, String)>,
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

        pub fn act(&self, action: &Action) -> Result<String, String> {
            let action = action.clone();
            match action {
                Action::Press(id) => self.on_thread(move |s| press(s, id)),
                Action::SetText(id, text) => self.on_thread(move |s| set_text(s, id, &text)),
                Action::Focus(id) => self.on_thread(move |s| {
                    let el = current(s, id)?;
                    unsafe { el.SetFocus() }.map_err(|e| format!("Couldn't focus it ({})", e.message()))?;
                    Ok("Focused it.".into())
                }),
                Action::Click { x, y, button, double } => click(x, y, button, double),
                Action::Type(text) => type_text(&text),
                Action::Keys(k) => keys(super::parse_combo(&k)?).map(|()| format!("Pressed {k}.")),
                Action::Scroll { up, amount } => scroll(up, amount),
            }
        }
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
        Ok(State { uia, walker, cache, last: Vec::new() })
    }

    fn read(s: &mut State) -> Result<Reading, String> {
        // SAFETY: no arguments; returns the window in front (or a null handle)
        let hwnd: HWND = unsafe { GetForegroundWindow() };
        if hwnd.is_invalid() {
            return Err("No window is in front.".into());
        }
        let mut title = [0u16; 512];
        // SAFETY: writes at most title.len() characters into our buffer
        let n = unsafe { GetWindowTextW(hwnd, &mut title) };
        let window = String::from_utf16_lossy(&title[..usize::try_from(n).unwrap_or(0).min(title.len())]);
        // SAFETY: a COM call with a window handle the OS just gave us
        let root = unsafe { s.uia.ElementFromHandle(hwnd) }
            .map_err(|e| format!("Couldn't read that window ({})", e.message()))?;
        let mut reading = Reading { window, controls: Vec::new(), cut: false };
        s.last.clear();
        walk(s, &root, 0, &mut reading);
        Ok(reading)
    }

    /// Depth first over the control view, from the cache (one round trip per element, not per property).
    fn walk(s: &mut State, parent: &IUIAutomationElement, depth: u8, out: &mut Reading) {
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
                    role: role.clone(),
                    name: super::cut(&name, 200),
                    value,
                    rect: (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top),
                    enabled,
                    focused,
                    depth,
                });
                s.last.push((el.clone(), name, role));
                walk(s, &el, depth + 1, out);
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

    /// The control numbered `id` in the last reading, if it still has the same name and role.
    fn current(s: &State, id: u32) -> Result<IUIAutomationElement, String> {
        let (el, name, role) = usize::try_from(id)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| s.last.get(i))
            .ok_or_else(|| format!("There's no control {id}; look at the screen again."))?;
        // SAFETY: live (current, not cached) reads: the control as it is now
        let now = unsafe { (el.CurrentName().map(|b| b.to_string()), el.CurrentControlType().map(|t| t.0)) };
        match now {
            (Ok(n), Ok(t)) if super::same_control((name, role), (&n, super::role_name(t))) => Ok(el.clone()),
            _ => Err(format!("The screen changed since control {id} was read; look again.")),
        }
    }

    fn press(s: &mut State, id: u32) -> Result<String, String> {
        let el = current(s, id)?;
        // SAFETY: pattern query and call on a live element
        if let Ok(p) = unsafe { el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) } {
            unsafe { p.Invoke() }.map_err(|e| format!("Pressing it failed ({})", e.message()))?;
            return Ok("Pressed it.".into());
        }
        // no Invoke (some custom controls): click its middle
        let r = unsafe { el.CurrentBoundingRectangle() }
            .map_err(|e| format!("Couldn't find where it is ({})", e.message()))?;
        if r.right <= r.left || r.bottom <= r.top {
            return Err("It isn't on the screen to click.".into());
        }
        click(i32::midpoint(r.left, r.right), i32::midpoint(r.top, r.bottom), Button::Left, false)
            .map(|_| "Clicked it.".into())
    }

    fn set_text(s: &mut State, id: u32, text: &str) -> Result<String, String> {
        let el = current(s, id)?;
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
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }
    }

    fn click(x: i32, y: i32, button: Button, double: bool) -> Result<String, String> {
        // SAFETY: plain call; coordinates are physical pixels (the app is per-monitor DPI aware)
        unsafe { SetCursorPos(x, y) }.map_err(|e| format!("Couldn't move the mouse ({})", e.message()))?;
        let (down, up) = match button {
            Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        };
        let one = [mouse(down, 0), mouse(up, 0)];
        send(&one)?;
        if double {
            send(&one)?;
        }
        Ok(format!("Clicked at {x},{y}."))
    }

    fn scroll(up: bool, amount: u32) -> Result<String, String> {
        let notches = i32::try_from(amount).unwrap_or(1);
        send(&[mouse(MOUSEEVENTF_WHEEL, if up { 120 } else { -120 } * notches)])?;
        Ok(format!("Scrolled {}.", if up { "up" } else { "down" }))
    }

    /// Text as Unicode key events (any character, emoji and diacritics included); a line break is Enter.
    fn type_text(text: &str) -> Result<String, String> {
        let mut inputs = Vec::with_capacity(text.len() * 2);
        for ch in text.chars() {
            if ch == '\n' {
                inputs.push(key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0)));
                inputs.push(key(VK_RETURN, 0, KEYEVENTF_KEYUP));
                continue;
            }
            if ch == '\r' {
                continue;
            }
            let mut units = [0u16; 2];
            for &u in ch.encode_utf16(&mut units).iter() {
                inputs.push(key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE));
                inputs.push(key(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
        for chunk in inputs.chunks(200) {
            send(chunk)?;
        }
        Ok("Typed it.".into())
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

    fn keys(c: Combo) -> Result<(), String> {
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
        send(&inputs)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::sync::Mutex;

    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt as _;
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::{Abilities, Action, Button, Combo, Key, Reading};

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

        pub fn act(&self, action: &Action) -> Result<String, String> {
            match action {
                Action::Press(_) | Action::SetText(..) | Action::Focus(_) => Err(READ_MISSING.into()),
                Action::Click { x, y, button, double } => self.with_x(|c, root| {
                    fake(c, MOTION, 0, root, *x, *y)?;
                    let b = if *button == Button::Left { 1 } else { 3 };
                    for _ in 0..if *double { 2 } else { 1 } {
                        fake(c, BUTTON_PRESS, b, root, 0, 0)?;
                        fake(c, BUTTON_RELEASE, b, root, 0, 0)?;
                    }
                    Ok(format!("Clicked at {x},{y}."))
                }),
                Action::Scroll { up, amount } => self.with_x(|c, root| {
                    let b = if *up { 4 } else { 5 };
                    for _ in 0..*amount {
                        fake(c, BUTTON_PRESS, b, root, 0, 0)?;
                        fake(c, BUTTON_RELEASE, b, root, 0, 0)?;
                    }
                    Ok(format!("Scrolled {}.", if *up { "up" } else { "down" }))
                }),
                Action::Type(text) => self.with_x(|c, root| {
                    for ch in text.chars().filter(|c| *c != '\r') {
                        let sym = if ch == '\n' { 0xff0d } else { keysym_of_char(ch) };
                        tap(c, root, sym, false)?;
                    }
                    Ok("Typed it.".into())
                }),
                Action::Keys(k) => {
                    let combo = super::parse_combo(k)?;
                    self.with_x(|c, root| combo_keys(c, root, combo)).map(|()| format!("Pressed {k}."))
                }
            }
        }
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
    fn tap(c: &RustConnection, root: u32, sym: u32, extra_shift: bool) -> Result<(), String> {
        let map = Map::load(c)?;
        let shift_code = map.find(0xffe1).map(|(k, _)| k);
        let (code, borrowed) = if let Some((code, shifted)) = map.find(sym) {
            ((code, shifted || extra_shift), None)
        } else {
            let spare = map.spare().ok_or("No free key to type that character with")?;
            c.change_keyboard_mapping(1, spare, 1, &[sym]).map_err(|e| e.to_string())?;
            let _ = c.sync();
            ((spare, extra_shift), Some(spare))
        };
        let (keycode, shift) = code;
        if shift && let Some(s) = shift_code {
            fake(c, KEY_PRESS, s, root, 0, 0)?;
        }
        fake(c, KEY_PRESS, keycode, root, 0, 0)?;
        fake(c, KEY_RELEASE, keycode, root, 0, 0)?;
        if shift && let Some(s) = shift_code {
            fake(c, KEY_RELEASE, s, root, 0, 0)?;
        }
        if let Some(spare) = borrowed {
            let _ = c.sync();
            let _ = c.change_keyboard_mapping(1, spare, 1, &[0]);
        }
        Ok(())
    }

    fn combo_keys(c: &RustConnection, root: u32, combo: Combo) -> Result<(), String> {
        let map = Map::load(c)?;
        let mods: Vec<u8> = [(combo.ctrl, 0xffe3), (combo.alt, 0xffe9), (combo.shift, 0xffe1)]
            .iter()
            .filter(|(on, _)| *on)
            .filter_map(|(_, sym)| map.find(*sym).map(|(k, _)| k))
            .collect();
        for m in &mods {
            fake(c, KEY_PRESS, *m, root, 0, 0)?;
        }
        let r = match combo.key {
            Some(Key::Named(n)) => {
                keysym_of_named(n).ok_or_else(|| format!("Unknown key: {n}")).and_then(|s| tap(c, root, s, false))
            }
            Some(Key::Char(ch)) => tap(c, root, keysym_of_char(ch), false),
            None => Ok(()),
        };
        for m in mods.iter().rev() {
            fake(c, KEY_RELEASE, *m, root, 0, 0)?;
        }
        r
    }
}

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
        assert!(Action::Press(1).writes());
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
        let id = editor.id;
        screen.act(&Action::Focus(id)).unwrap();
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
        // a number from an older reading whose control changed is refused
        assert!(screen.act(&Action::Press(9999)).is_err());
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
