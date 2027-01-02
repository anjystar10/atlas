//! # The controller: services in, window out
//!
//! Builds the window and the tray icon, connects them to the services and the screens, and keeps what the shell
//! itself shows (the HUD, the terminal, the sidebar's foot line) current. It is the only place where a service
//! event becomes a change on screen:
//!
//! ```text
//!   service (any thread) ──Event──▶ Hub ──invoke_from_event_loop──▶ UI thread: shell refresh + every screen's refresh
//!   window callback (UI thread) ──▶ service call (returns at once)
//! ```
//!
//! It also owns **when anything may move**: `Motion.live` is true only while the window is shown and not covered
//! (winit's `Occluded` event) and the window's frame timer additionally stops while it's minimised. A hidden Atlas
//! therefore has no timer running and draws nothing: 0 % CPU, which CI measures.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use slint::{
    CloseRequestResponse, Color, ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString,
    VecModel,
};

use slint::winit_030::{
    EventResult, WinitWindowAccessor,
    winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    winit::keyboard::{Key, NamedKey},
};

use crate::gate::{self, Gate};
use crate::mock::{MockAtlas, Scenario};
use crate::orb::{self, OrbFrame};
use crate::platform::{hotkey, system};
use crate::prefs::Prefs;
use crate::rows::{Rows, keep};
use crate::services::{Event, Hub, Job, Message, Services};
use crate::shell::{Ctx, Screen};
use crate::steady;
use crate::theme::{self, Rgb};
use crate::{AppWindow, AtlasTray, Capability, HudCard, Motion, OrbFrames, Shell, Swatch, Term, TermLine, Theme};

/// How the app was started.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // command-line switches
pub struct Options {
    /// `--hidden`: start in the tray (start-with-the-system mode).
    pub hidden: bool,
    /// The mock world's starting data.
    pub scenario: Scenario,
    /// Force HUD (`Some(true)`) or classic (`Some(false)`) for this run, without saving it.
    pub hud: Option<bool>,
    /// Open this page of the classic window.
    pub page: Option<String>,
    /// Don't save preferences (screenshots and measurements).
    pub ephemeral: bool,
    /// Less motion for this run, whatever is saved (measurements).
    pub less_motion: bool,
    /// The HUD without its three rings (measurements).
    pub no_rings: bool,
    /// Skip the tray and the global hotkey (screenshots on a headless machine).
    pub no_system: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            hidden: false,
            scenario: Scenario::Fresh,
            hud: None,
            page: None,
            ephemeral: false,
            less_motion: false,
            no_rings: false,
            no_system: false,
        }
    }
}

/// How many frames the orb cross-fades through, and how far apart in the shader's time they are.
const ORB_FRAMES: usize = 6;
const ORB_STEP_S: f32 = 1.5;
/// The largest orb on screen (the Atlas page's hello), in logical pixels: frames are rendered for it.
const ORB_LOGICAL: f32 = 210.0;
/// The terminal keeps this many lines.
const TERM_MAX: usize = 500;

/// Whether the window can be seen: shown and not covered.
#[derive(Default)]
struct Visibility {
    shown: Cell<bool>,
    /// winit's `Occluded` (not sent on Windows or Wayland; on X11 only without compositing).
    occluded: Cell<bool>,
    /// Covered by another window, or on another virtual desktop (Windows: src/covered.rs).
    covered: Cell<bool>,
    /// The compositor stopped asking for frames, though the orb wants to move (Wayland: a hidden window).
    stalled: Cell<bool>,
    /// Frames drawn, and how many there were a second ago. `None`: none yet.
    drawn: Cell<Option<u64>>,
    drawn_before: Cell<Option<u64>>,
}

impl Visibility {
    fn live(&self) -> bool {
        self.shown.get() && !self.occluded.get() && !self.covered.get() && !self.stalled.get()
    }

    /// Once a second, while the clock runs: with the orb moving, a whole second without a frame means nobody is
    /// looking. The next frame the compositor asks for wakes it again (`frame_drawn`).
    fn notice_stall(&self, moving: bool) -> bool {
        let now = self.drawn.get();
        let stalled = moving && now.is_some() && self.drawn_before.replace(now) == now;
        self.stalled.set(stalled);
        stalled
    }

    /// A frame was drawn. True if that ends a stall.
    fn frame_drawn(&self) -> bool {
        self.drawn.set(Some(self.drawn.get().unwrap_or(0) + 1));
        self.stalled.replace(false)
    }
}

/// The running app. Dropping it closes the window and the tray.
pub struct App {
    /// The main window.
    pub ui: AppWindow,
    /// The tray icon, if this desktop has a tray.
    pub tray: Option<AtlasTray>,
    ctx: Ctx,
    screens: Rc<Vec<Box<dyn Screen>>>,
    vis: Rc<Visibility>,
    term: Rc<VecModel<TermLine>>,
    term_shown: Rc<Cell<usize>>,
    prefs: Rc<RefCell<Prefs>>,
    options: Options,
    /// Held only to keep the hotkey registered while the app runs.
    #[allow(dead_code)]
    hotkey: Option<hotkey::Guard>,
    busy_frames_started: Rc<Cell<bool>>,
    cards: Rc<RefCell<Rows<CardRow, HudCard>>>,
}

/// What a card of the HUD is made from: a job, or the conversation's own work (`chat`), told as one.
#[derive(Clone, PartialEq)]
struct CardRow {
    job: Job,
    chat: bool,
}

impl CardRow {
    fn show(&self, shown: Option<&HudCard>) -> HudCard {
        let j = &self.job;
        HudCard {
            id: j.id.as_str().into(),
            request: j.request.as_str().into(),
            label: j.label.as_str().into(),
            time: j.time.as_str().into(),
            title: j.title.as_str().into(),
            step: j.step.as_str().into(),
            lit: i32::from(j.lit),
            counts: keep(shown.map(|s| s.counts.clone()), j.counts.iter().map(SharedString::from).collect()),
            waiting: j.waiting,
            approval: j.approval,
            question: j.question.as_str().into(),
            state: j.state.as_str().into(),
            chat: self.chat,
        }
    }
}

fn color(c: Rgb) -> Color {
    Color::from_rgb_u8(c.0, c.1, c.2)
}

/// Copies a palette into the UI's `Theme` global.
fn apply_theme(ui: &AppWindow, palette_id: &str, dark: bool) {
    let Some(p) = theme::find(palette_id) else { return };
    let c = p.colors(dark);
    let t = ui.global::<Theme>();
    t.set_dark(dark);
    t.set_bg(color(c.bg));
    t.set_surface(color(c.surface));
    t.set_surface2(color(c.surface2));
    t.set_line(color(c.line));
    t.set_fg(color(c.fg));
    t.set_muted(color(c.muted));
    t.set_faint(color(c.faint));
    t.set_accent(color(c.accent));
    t.set_accent_ink(color(c.accent_ink));
    t.set_blue(color(c.blue));
    t.set_warm(color(c.warm));
    t.set_done(color(c.done));
    t.set_danger(color(c.danger));
    t.set_primary_a(color(c.primary_top));
    t.set_primary_b(color(c.primary_bottom));
    t.set_on_primary(color(c.on_primary));
    t.set_nav(color(c.nav));
    t.set_aurora1_base(color(c.aurora1));
    t.set_aurora2_base(color(c.aurora2));
    ui.global::<Shell>().set_palette(p.id.into());
}

fn swatches(dark: bool) -> ModelRc<Swatch> {
    let list: Vec<Swatch> = theme::palettes()
        .iter()
        .map(|p| {
            let c = p.colors(dark);
            Swatch {
                id: p.id.clone().into(),
                name: p.name.clone().into(),
                bg: color(c.bg),
                surface: color(c.surface),
                fg: color(c.fg),
                muted: color(c.muted),
                accent: color(c.accent),
                blue: color(c.blue),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(list))
}

fn strings(v: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// The first `max` characters of a reply, without Markdown marks, on one line (hudcore.js spokenLine).
fn spoken_line(text: &str, max: usize) -> String {
    let flat: String = text
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`' | '#'))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).to_owned();
    format!("{cut}…")
}

/// "SUN, DEC 13 · 07:35 PM" in the user's own time zone.
fn clock_line() -> String {
    const DAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
    const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
    let now = jiff::ZonedDateTime::now();
    let day = DAYS[usize::from(now.weekday().to_monday_zero_offset().unsigned_abs()) % 7];
    let month = MONTHS[(usize::try_from(now.month()).unwrap_or(1)).clamp(1, 12) - 1];
    let (h, m) = (now.hour(), now.minute());
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{day}, {month} {} · {h12:02}:{m:02} {}", now.day(), if h < 12 { "AM" } else { "PM" })
}

impl App {
    /// Builds the window, the tray and the hotkey, and connects everything. Shows nothing yet.
    pub fn new(options: Options) -> Result<Self, slint::PlatformError> {
        let hub = Hub::new();
        let services: Services = MockAtlas::new(options.scenario, hub.clone()).services();
        Self::with_services(options, &hub, services)
    }

    /// Same, with services built elsewhere (wave 2 passes the real ones; tests pass mocks).
    pub fn with_services(options: Options, hub: &Hub, services: Services) -> Result<Self, slint::PlatformError> {
        let ui = AppWindow::new()?;
        let mut prefs = if options.ephemeral { Prefs::default() } else { Prefs::load() };
        if let Some(h) = options.hud {
            prefs.hud = h;
        }
        // from here on nothing reaches a service except through the gate (src/gate.rs)
        let gate = Gate::new(hub.clone());
        let ctx = Ctx { services: gate::guard(services, &gate), gate };
        let screens: Rc<Vec<Box<dyn Screen>>> = Rc::new(crate::screens::all());
        let term = Rc::new(VecModel::<TermLine>::default());

        // ---- the shell's own setup
        ui.set_frameless(cfg!(windows));
        let (major, minor) = crate::hudpaths::ticks();
        ui.set_ticks_major(major.into());
        ui.set_ticks_minor(minor.into());
        ui.set_ticks_lit(strings(&crate::hudpaths::lit_ticks()));
        let shell = ui.global::<Shell>();
        shell.set_version(format!("{} (native preview)", crate::hooks::version()).into());
        shell.set_system_name(system::name().into());
        shell.set_hud(prefs.hud);
        shell.set_start_with_system(system::starts_with_system());
        shell.set_on_processor(prefs.on_processor);
        if let Some(p) = &options.page {
            shell.set_page(p.clone().into());
        }
        apply_theme(&ui, &prefs.palette, !prefs.light);
        shell.set_swatches(swatches(!prefs.light));
        ui.global::<Motion>().set_reduce(prefs.reduce_motion || options.less_motion);
        ui.global::<Motion>().set_rings(!options.no_rings);
        ui.global::<Term>().set_lines(ModelRc::from(term.clone()));
        let cards = Rc::new(RefCell::new(Rows::<CardRow, HudCard>::default()));
        ui.set_cards(cards.borrow().model());
        let weak = ui.as_weak();
        steady::wire(&ui, move |why| {
            if let Some(ui) = weak.upgrade() {
                let words = match why {
                    steady::Verdict::Changed => {
                        "That changed just now, so nothing was answered. Look again, then press."
                    }
                    steady::Verdict::NotBrought => {
                        "Nothing was answered. Click there, or press Tab to get there, then press again."
                    }
                    // the words come on a card of their own, with an ordinary yes button (`YesArea.unproven`)
                    steady::Verdict::NotYourWords => return,
                    _ => "Nothing was allowed. Look again, then press.",
                };
                show_notice(&ui, words);
            }
        });

        let mut app = Self {
            ui,
            tray: None,
            ctx,
            screens,
            vis: Rc::new(Visibility::default()),
            term,
            term_shown: Rc::new(Cell::new(0)),
            prefs: Rc::new(RefCell::new(prefs)),
            options,
            hotkey: None,
            busy_frames_started: Rc::new(Cell::new(false)),
            cards,
        };

        // ---- tray and hotkey (not on a headless screenshot run)
        let mut caps: Vec<Capability> = Vec::new();
        if app.options.no_system {
            caps.push(Capability { name: "Tray and hotkey".into(), ok: false, note: "Off for this run".into() });
        } else {
            match AtlasTray::new() {
                Ok(tray) => {
                    app.tray = Some(tray);
                    caps.push(Capability {
                        name: "Tray icon".into(),
                        ok: true,
                        note: "Closing the window keeps Atlas in the tray; Quit is in its menu.".into(),
                    });
                }
                Err(e) => caps.push(Capability {
                    name: "Tray icon".into(),
                    ok: false,
                    note: format!("This desktop has no tray Atlas can use ({e})").into(),
                }),
            }
            let weak = app.ui.as_weak();
            let voice = app.ctx.services.voice.clone();
            let (guard, status) = hotkey::register(move || {
                let weak = weak.clone();
                let voice = voice.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        bring_forward(&ui);
                        voice.listen();
                    }
                });
            });
            app.hotkey = Some(guard);
            caps.push(match status {
                hotkey::Status::Active(how) => Capability { name: "Global hotkey".into(), ok: true, note: how.into() },
                hotkey::Status::Missing(why) => {
                    Capability { name: "Global hotkey".into(), ok: false, note: why.into() }
                }
            });
        }
        caps.push(Capability {
            name: format!("Start with {}", system::name()).into(),
            ok: true,
            note: if cfg!(windows) {
                "A Run entry named \"Atlas Native\", started with --hidden (tray only).".into()
            } else {
                "An autostart entry in ~/.config/autostart, started with --hidden (tray only).".into()
            },
        });
        caps.extend(crate::hooks::capabilities().into_iter().map(|(name, ok, note)| Capability {
            name: name.into(),
            ok,
            note: note.into(),
        }));
        app.ui.global::<Shell>().set_capabilities(ModelRc::new(VecModel::from(caps)));

        app.connect(hub);
        app.wire_callbacks();
        app.wire_tray();
        app.wire_visibility();
        for s in app.screens.iter() {
            s.attach(&app.ui, &app.ctx);
        }
        app.term_print("sys", "ATLAS TERMINAL — same conversation as your voice, this window and your phone. Type to talk, /help for commands.");
        app.refresh(&Event::All);
        Ok(app)
    }

    /// The event pipe: services send from any thread; the UI thread applies.
    fn connect(&self, hub: &Hub) {
        let weak = self.ui.as_weak();
        // The handles below live on the UI thread; the pipe carries only the event and finds them again there.
        let me = AppHandle {
            ctx: self.ctx.clone(),
            screens: self.screens.clone(),
            term: self.term.clone(),
            term_shown: self.term_shown.clone(),
            busy_frames_started: self.busy_frames_started.clone(),
            vis: self.vis.clone(),
            cards: self.cards.clone(),
        };
        HANDLE.with(|h| *h.borrow_mut() = Some(me));
        hub.connect(Arc::new(move |ev: Event| {
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    HANDLE.with(|h| {
                        if let Some(app) = h.borrow().as_ref() {
                            app.apply(&ui, &ev);
                        }
                    });
                }
            });
        }));
    }

    /// Applies an event now (UI thread).
    pub fn refresh(&self, ev: &Event) {
        HANDLE.with(|h| {
            if let Some(app) = h.borrow().as_ref() {
                app.apply(&self.ui, ev);
            }
        });
    }

    fn term_print(&self, kind: &str, text: &str) {
        push_term(&self.term, kind, text);
    }

    fn wire_callbacks(&self) {
        let ui = &self.ui;
        let s = &self.ctx.services;
        let shell = ui.global::<Shell>();

        // navigation: the shell only switches pages
        let weak = ui.as_weak();
        shell.on_navigate(move |page| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Shell>().set_dim(false);
                ui.global::<Shell>().set_page(page);
            }
        });
        let weak = ui.as_weak();
        shell.on_toast(move |text| {
            if let Some(ui) = weak.upgrade() {
                show_notice(&ui, text.as_str());
            }
        });

        // the shell's settings
        let (weak, prefs, ephemeral) = (ui.as_weak(), self.prefs.clone(), self.options.ephemeral);
        let save = move |p: &Prefs| {
            if !ephemeral {
                p.save();
            }
        };
        let save = Rc::new(save);
        {
            let (weak, prefs, save) = (weak.clone(), prefs.clone(), save.clone());
            shell.on_set_hud(move |on| {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<Shell>().set_hud(on);
                    ui.global::<Shell>().set_dim(false);
                    ui.set_term_open(false);
                    ui.invoke_focus_keys();
                }
                prefs.borrow_mut().hud = on;
                save(&prefs.borrow());
            });
        }
        {
            let (weak, prefs, save) = (weak.clone(), prefs.clone(), save.clone());
            shell.on_pick_palette(move |id| {
                let light = prefs.borrow().light;
                if let Some(ui) = weak.upgrade() {
                    apply_theme(&ui, id.as_str(), !light);
                }
                prefs.borrow_mut().palette = id.to_string();
                save(&prefs.borrow());
            });
        }
        {
            let (weak, prefs, save) = (weak.clone(), prefs.clone(), save.clone());
            shell.on_set_light(move |light| {
                let id = prefs.borrow().palette.clone();
                if let Some(ui) = weak.upgrade() {
                    apply_theme(&ui, &id, !light);
                    ui.global::<Shell>().set_swatches(swatches(!light));
                }
                prefs.borrow_mut().light = light;
                save(&prefs.borrow());
            });
        }
        {
            let (weak, prefs, save) = (weak.clone(), prefs.clone(), save.clone());
            shell.on_set_reduce_motion(move |on| {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<Motion>().set_reduce(on);
                }
                prefs.borrow_mut().reduce_motion = on;
                save(&prefs.borrow());
            });
        }
        {
            let (weak, prefs, save) = (weak.clone(), prefs.clone(), save.clone());
            shell.on_set_on_processor(move |on| {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<Shell>().set_on_processor(on);
                    show_notice(&ui, "Atlas draws that way from its next start");
                }
                prefs.borrow_mut().on_processor = on;
                save(&prefs.borrow());
            });
        }
        {
            let weak = weak.clone();
            shell.on_set_start_with_system(move |on| {
                let result = system::set_start_with_system(on);
                if let Some(ui) = weak.upgrade() {
                    match result {
                        Ok(now) => ui.global::<Shell>().set_start_with_system(now),
                        Err(why) => {
                            ui.global::<Shell>().set_start_with_system(system::starts_with_system());
                            show_notice(&ui, &why);
                        }
                    }
                }
            });
        }

        // talking, approvals, the terminal
        let voice = s.voice.clone();
        ui.on_listen(move || voice.listen());
        let bots = s.bots.clone();
        // Only your own click reaches here (ROADMAP §2 rule 1): the window never approves on its own.
        ui.on_approve(move |id, request, allow| bots.approve(id.as_str(), request.as_str(), allow));
        {
            let (chat, commands, term, weak) = (s.chat.clone(), s.commands.clone(), self.term.clone(), ui.as_weak());
            ui.on_term_submit(move |text| {
                let whose = weak.upgrade().map(|ui| steady::whose(&ui, "line", &text, "enter")).unwrap_or_default();
                let line = text.trim();
                if line.is_empty() {
                    return true;
                }
                if line.eq_ignore_ascii_case("/stop") {
                    crate::hooks::stop_screen_control();
                }
                // a refused line stays in the input, so you can send it again
                if line == "/clear" {
                    term.set_vec(Vec::new());
                    true
                } else if line.starts_with('/') {
                    commands.run(line)
                } else {
                    chat.send(line, whose)
                }
            });
        }
        {
            let (weak, voice) = (ui.as_weak(), s.voice.clone());
            ui.on_hud_tool(move |k| {
                let Some(ui) = weak.upgrade() else { return };
                match k.as_str() {
                    "text" => {
                        let open = !ui.get_term_open();
                        ui.set_term_open(open);
                        if open {
                            steady::opens(&ui, "line");
                        } else {
                            ui.invoke_focus_keys();
                        }
                    }
                    "classic" => ui.global::<Shell>().invoke_set_hud(false),
                    "mute" => {
                        let m = !voice.muted();
                        voice.set_muted(m);
                        if m {
                            voice.hush();
                        }
                        ui.set_muted(m);
                    }
                    other => {
                        let what = match other {
                            "history" => "Earlier result walls",
                            "clear" => "The results wall",
                            "camera" => "The camera",
                            _ => "Bot screens",
                        };
                        show_notice(&ui, &format!("{what}: coming with the next wave"));
                    }
                }
            });
        }
        {
            let (weak, s2, gate) = (ui.as_weak(), s.clone(), self.ctx.gate.clone());
            ui.on_escape(move || {
                let Some(ui) = weak.upgrade() else { return };
                gate.stop_screen_control(); // Esc always stops the mouse and keyboard, whatever else it does
                if ui.get_term_open() {
                    ui.set_term_open(false);
                    ui.invoke_focus_keys();
                } else if ui.get_listening() {
                    s2.voice.cancel();
                } else if s2.chat.busy() {
                    s2.chat.stop();
                } else if s2.voice.speaking() {
                    s2.voice.hush();
                }
            });
        }
        let weak = ui.as_weak();
        ui.on_second(move || {
            if let Some(ui) = weak.upgrade() {
                HANDLE.with(|h| {
                    if let Some(app) = h.borrow().as_ref() {
                        if ui.get_hud() {
                            app.refresh_hud(&ui);
                        }
                        crate::shots::a_second_passed(app.vis.drawn.get().unwrap_or(0));
                        #[cfg(windows)]
                        crate::covered::check();
                        if app.vis.notice_stall(!ui.global::<Motion>().get_reduce()) {
                            update_live(&ui, &app.vis);
                        }
                    }
                });
            }
        });
        let (weak, vis) = (ui.as_weak(), self.vis.clone());
        ui.on_hide_to_tray(move || {
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
                vis.shown.set(false);
                update_live(&ui, &vis);
            }
        });
        let weak = ui.as_weak();
        ui.on_toggle_maximized(move || {
            if let Some(ui) = weak.upgrade() {
                let w = ui.window();
                w.set_maximized(!w.is_maximized());
            }
        });
    }

    fn wire_tray(&self) {
        let Some(tray) = &self.tray else { return };
        let (weak, vis) = (self.ui.as_weak(), self.vis.clone());
        tray.on_open(move || {
            if let Some(ui) = weak.upgrade() {
                show_window(&ui, &vis);
            }
        });
        let (weak, vis, voice) = (self.ui.as_weak(), self.vis.clone(), self.ctx.services.voice.clone());
        tray.on_talk(move || {
            if let Some(ui) = weak.upgrade() {
                show_window(&ui, &vis);
                voice.listen();
            }
        });
        let trade = self.ctx.services.trade.clone();
        tray.on_stop_trading(move || trade.stop_all());
        tray.on_quit(|| {
            let _ = slint::quit_event_loop();
        });
    }

    /// `Motion.live` follows the window: shown and not covered. Closing hides to the tray, as in the Electron app.
    fn wire_visibility(&self) {
        let (weak, vis) = (self.ui.as_weak(), self.vis.clone());
        let has_tray = self.tray.is_some();
        self.ui.window().on_close_requested(move || {
            if let Some(ui) = weak.upgrade() {
                vis.shown.set(false);
                update_live(&ui, &vis);
            }
            if has_tray && crate::tray::available() {
                CloseRequestResponse::HideWindow
            } else {
                // no tray to come back from: closing quits
                let _ = slint::quit_event_loop();
                CloseRequestResponse::HideWindow
            }
        });
        let vis = self.vis.clone();
        #[cfg(windows)]
        let weak = self.ui.as_weak();
        let pointer = Cell::new((0.0, 0.0));
        self.ui.window().on_winit_window_event(move |window, ev| {
            #[allow(clippy::cast_possible_truncation)] // a place on the screen
            let press_at = |(x, y): (f64, f64)| {
                let scale = f64::from(window.scale_factor());
                steady::pointer_down(steady::Place { x: (x / scale) as f32, y: (y / scale) as f32 });
            };
            #[cfg(windows)]
            crate::presses::event(ev);
            match ev {
                WindowEvent::CursorMoved { position, .. } => pointer.set((position.x, position.y)),
                WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                    press_at(pointer.get());
                }
                WindowEvent::Touch(t) if t.phase == TouchPhase::Started => press_at((t.location.x, t.location.y)),
                // elsewhere on the screen, or another size: what was under the pointer isn't any more
                WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    steady::clear();
                }
                // the keyboard comes back from another window: the next Enter or click may have been meant for that one
                WindowEvent::Focused(true) => steady::clear(),
                WindowEvent::Occluded(o) => {
                    vis.occluded.set(*o);
                    set_live(vis.live());
                }
                // Slint draws in answer to this event, right after this filter. (Its own "rendering notifier" would
                // say so too, but setting one turns off redrawing only what changed.)
                WindowEvent::RedrawRequested => {
                    steady::frame();
                    #[cfg(windows)]
                    if vis.drawn.get().is_none() {
                        let (weak, vis) = (weak.clone(), vis.clone());
                        slint::Timer::single_shot(Duration::ZERO, move || {
                            if let Some(ui) = weak.upgrade() {
                                watch_covered(&ui, &vis);
                            }
                        });
                    }
                    if vis.frame_drawn() {
                        set_live(vis.live());
                    }
                    if crate::shots::wants_first_frame() {
                        slint::Timer::single_shot(Duration::ZERO, crate::shots::first_frame_drawn);
                    }
                }
                // keys that may be a bot's don't reach Atlas's text fields; modifiers and the mouse always do, so
                // the Stop button works at any moment
                WindowEvent::KeyboardInput { event, .. } => {
                    let escape = event.logical_key == Key::Named(NamedKey::Escape);
                    if crate::hooks::drop_key(escape) {
                        return EventResult::PreventDefault;
                    }
                    if event.state.is_pressed() && event.logical_key == Key::Named(NamedKey::Tab) {
                        steady::tab_down();
                    }
                }
                WindowEvent::Ime(_) if crate::hooks::drop_key(false) => return EventResult::PreventDefault,
                _ => {}
            }
            EventResult::Propagate
        });
        let weak = self.ui.as_weak();
        LIVE_SETTER.with(|f| {
            *f.borrow_mut() = Some(Box::new(move |live| {
                if let Some(ui) = weak.upgrade() {
                    ui.global::<Motion>().set_live(live);
                }
            }));
        });
    }

    /// Shows the window (unless started `--hidden`) and starts rendering the orb.
    pub fn start(&self) {
        // started quietly, but with no tray to find it in, Atlas would run where you can't see or quit it
        if !self.options.hidden || !crate::tray::available() {
            show_window(&self.ui, &self.vis);
        }
        self.start_orb(false);
    }

    /// Renders the orb's frames on a background thread and hands them to the window. `busy`: the energetic set.
    fn start_orb(&self, busy: bool) {
        let scale = self.ui.window().scale_factor().max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let size = ((ORB_LOGICAL * scale).ceil() as u32).clamp(160, 420);
        let weak = self.ui.as_weak();
        // if no thread can be started, the still picture stays: the Electron app's own fallback
        let _ = std::thread::Builder::new().name("atlas-orb".into()).spawn(move || {
            let frames = render_orb_set(size, busy);
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    set_orb_frames(&ui, frames, busy);
                }
            });
        });
    }

    /// Renders the orb now, on this thread (the screenshot suite wants it in the first picture).
    pub fn render_orb_now(&self) {
        let scale = self.ui.window().scale_factor().max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let size = ((ORB_LOGICAL * scale).ceil() as u32).clamp(160, 420);
        set_orb_frames(&self.ui, render_orb_set(size, false), false);
        set_orb_frames(&self.ui, render_orb_set(size, true), true);
        self.busy_frames_started.set(true);
    }

    /// The services this app talks to.
    #[must_use]
    pub fn services(&self) -> &Services {
        &self.ctx.services
    }
}

type Frames = Vec<SharedPixelBuffer<Rgba8Pixel>>;

fn render_orb_set(size: u32, busy: bool) -> Frames {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    orb::frame_inputs(ORB_FRAMES, ORB_STEP_S, if busy { 1.0 } else { 0.0 })
        .iter()
        .map(|inp| {
            let OrbFrame { size, rgba } = orb::render(size, inp, threads);
            let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
            buf.make_mut_bytes().copy_from_slice(&rgba);
            buf
        })
        .collect()
}

fn set_orb_frames(ui: &AppWindow, frames: Frames, busy: bool) {
    let images: Vec<Image> = frames.into_iter().map(Image::from_rgba8_premultiplied).collect();
    let model = ModelRc::new(VecModel::from(images));
    let g = ui.global::<OrbFrames>();
    if busy { g.set_busy(model) } else { g.set_calm(model) }
}

/// Shows the window in front, ready for keys, with everything on it current.
fn show_window(ui: &AppWindow, vis: &Rc<Visibility>) {
    let _ = ui.show();
    vis.shown.set(true);
    vis.stalled.set(false);
    // the OS window may be a new one after hiding: the next redraw counts from nothing and watches that one
    vis.drawn.set(None);
    vis.drawn_before.set(None);
    steady::clear();
    ui.window().set_minimized(false);
    ui.window().with_winit_window(|w| {
        w.focus_window();
    });
    update_live(ui, vis);
    ui.invoke_focus_keys();
}

/// Starts watching for windows that cover ours (Windows). The OS window doesn't exist until the event loop runs, so
/// this waits for the first redraw rather than for `show_window`.
#[cfg(windows)]
fn watch_covered(ui: &AppWindow, vis: &Rc<Visibility>) {
    let (weak, vis) = (ui.as_weak(), vis.clone());
    ui.window().with_winit_window(|w| {
        crate::covered::watch(w, move |covered| {
            vis.covered.set(covered);
            if let Some(ui) = weak.upgrade() {
                update_live(&ui, &vis);
            }
        });
    });
}

/// [`show_window`] for callers on other threads' behalf (the hotkey, a second start, a notification's click), once
/// they are on the UI thread.
fn bring_forward(ui: &AppWindow) {
    let vis = HANDLE.with(|h| h.borrow().as_ref().map(|a| a.vis.clone()));
    if let Some(vis) = vis {
        show_window(ui, &vis);
    }
}

/// Sets `Motion.live` from winit's event filter, which isn't handed our component.
fn set_live(live: bool) {
    if !live {
        steady::clear(); // what can't be seen hasn't been read
    }
    LIVE_SETTER.with(|f| {
        if let Some(set) = f.borrow().as_ref() {
            set(live);
        }
    });
}

fn update_live(ui: &AppWindow, vis: &Visibility) {
    if !vis.live() {
        steady::clear(); // what can't be seen hasn't been read
    }
    ui.global::<Motion>().set_live(vis.live());
}

/// A short message: in the HUD's heard line, and as the shell's toast text (cleared after a few seconds).
fn show_notice(ui: &AppWindow, text: &str) {
    ui.set_heard(text.to_uppercase().into());
    ui.global::<Shell>().set_toast_text(text.into());
    let weak = ui.as_weak();
    let shown: SharedString = text.into();
    slint::Timer::single_shot(Duration::from_secs(4), move || {
        if let Some(ui) = weak.upgrade() {
            if ui.global::<Shell>().get_toast_text() == shown {
                ui.global::<Shell>().set_toast_text(SharedString::new());
            }
            if ui.get_heard() == shown.to_uppercase() {
                ui.set_heard(SharedString::new());
            }
        }
    });
}

fn push_term(term: &VecModel<TermLine>, kind: &str, text: &str) {
    term.push(TermLine { kind: kind.into(), text: text.into() });
    let n = term.row_count();
    if n > TERM_MAX {
        for _ in 0..(n - TERM_MAX) {
            term.remove(0);
        }
    }
}

/// What the UI thread keeps to apply events (the window itself is found again through its weak handle).
struct AppHandle {
    ctx: Ctx,
    screens: Rc<Vec<Box<dyn Screen>>>,
    term: Rc<VecModel<TermLine>>,
    term_shown: Rc<Cell<usize>>,
    busy_frames_started: Rc<Cell<bool>>,
    vis: Rc<Visibility>,
    cards: Rc<RefCell<Rows<CardRow, HudCard>>>,
}

/// Sets `Motion.live`.
type LiveSetter = Box<dyn Fn(bool)>;

thread_local! {
    /// The app's UI-thread state, for events arriving through `invoke_from_event_loop` (which needs `Send`
    /// closures, so the closures carry only the event and find this again on the UI thread).
    static HANDLE: RefCell<Option<AppHandle>> = const { RefCell::new(None) };
    /// Sets `Motion.live` from winit's event filter.
    static LIVE_SETTER: RefCell<Option<LiveSetter>> = RefCell::new(None);
}

impl AppHandle {
    fn apply(&self, ui: &AppWindow, ev: &Event) {
        let s = &self.ctx.services;
        match ev {
            Event::Voice { listening, mic, out, heard } => {
                ui.set_listening(*listening);
                ui.set_mic_level(*mic);
                ui.set_out_level(*out);
                ui.set_heard(heard.to_uppercase().into());
                ui.global::<OrbFrames>().set_level(*mic);
            }
            Event::Terminal(t) => push_term(&self.term, t.kind.as_str(), &t.text),
            Event::Notice(text) => show_notice(ui, text),
            _ => {}
        }
        if matches!(ev, Event::All | Event::Chat) {
            self.sync_terminal(&s.chat.messages());
        }
        if matches!(ev, Event::All | Event::Link) {
            ui.set_side_foot(if s.link.linked() { "Linked to your phone" } else { "Not linked to your phone" }.into());
            ui.set_online(s.link.online());
        }
        if matches!(ev, Event::All) {
            ui.set_muted(s.voice.muted());
        }
        self.refresh_hud(ui);
        let energy = if ui.get_listening() || s.chat.busy() { 1.0 } else { 0.0 };
        ui.global::<OrbFrames>().set_energy(energy);
        if energy > 0.0 && !self.busy_frames_started.replace(true) {
            // the busy frames, the first time Atlas listens or works
            let weak = ui.as_weak();
            let scale = ui.window().scale_factor().max(1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let size = ((ORB_LOGICAL * scale).ceil() as u32).clamp(160, 420);
            let _ = std::thread::Builder::new().name("atlas-orb".into()).spawn(move || {
                let frames = render_orb_set(size, true);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = weak.upgrade() {
                        set_orb_frames(&ui, frames, true);
                    }
                });
            });
        }
        for screen in self.screens.iter() {
            screen.refresh(ui, &self.ctx, ev);
        }
    }

    /// Prints chat messages the terminal hasn't shown yet (a new chat starts over).
    fn sync_terminal(&self, messages: &[Message]) {
        let mut shown = self.term_shown.get();
        if messages.len() < shown {
            shown = 0;
        }
        if shown == 0 && messages.len() > 30 {
            shown = messages.len() - 30;
        }
        for m in &messages[shown..] {
            if m.user {
                push_term(&self.term, "you", &m.text);
            } else if !m.text.is_empty() {
                push_term(&self.term, "atlas", &m.text);
                for step in m.steps.iter().rev().take(6).rev() {
                    push_term(&self.term, "step", &format!("  · {step}"));
                }
            }
        }
        self.term_shown.set(messages.len());
    }

    /// The HUD: state, its words, the line under the core, the meta strip and the cards.
    fn refresh_hud(&self, ui: &AppWindow) {
        let s = &self.ctx.services;
        let jobs = s.bots.jobs();
        let state = if ui.get_listening() {
            "listening"
        } else if s.voice.speaking() {
            "speaking"
        } else if s.chat.busy() {
            "thinking"
        } else if jobs.iter().any(|j| j.state == "running") {
            "working"
        } else {
            "idle"
        };
        let mut words = match state {
            "listening" => "LISTENING".to_owned(),
            "speaking" => "SPEAKING".to_owned(),
            "thinking" => "THINKING".to_owned(),
            "working" => "BOTS WORKING".to_owned(),
            _ => "STANDING BY".to_owned(),
        };
        if state == "thinking"
            && let Some(st) = s.chat.status()
        {
            words = format!("{words} · {}", st.to_uppercase().chars().take(60).collect::<String>());
        }
        ui.set_state(state.into());
        ui.set_state_words(words.into());

        let messages = s.chat.messages();
        let brain = s.chat.brain();
        let line = messages.iter().rev().find(|m| !m.user).map_or_else(
            || {
                if brain.is_none() {
                    "No brain yet: add an AI key in Classic → Me (Ctrl+Alt+H). Gemini's is free.".to_owned()
                } else {
                    String::new()
                }
            },
            |m| spoken_line(&m.text, 220),
        );
        ui.set_hud_line(line.into());

        let mut meta = vec![clock_line()];
        meta.push(brain.map_or_else(|| "NO BRAIN: ADD A KEY IN CLASSIC → ME".to_owned(), |b| b.to_uppercase()));
        if let Some(b) = s.bots.summary() {
            meta.push(b.to_uppercase());
        }
        meta.push(if s.link.linked() { "PHONE LINKED".to_owned() } else { "PHONE NOT LINKED".to_owned() });
        ui.set_hud_meta(meta.join("  ·  ").into());

        let mut cards: Vec<CardRow> = Vec::new();
        if s.chat.busy() {
            let asked = messages.iter().rev().find(|m| m.user).map(|m| spoken_line(&m.text, 60)).unwrap_or_default();
            let job = Job {
                id: "chat".into(),
                label: "ATLAS // ACTIVE".into(),
                title: if asked.is_empty() { "YOUR REQUEST".into() } else { asked.to_uppercase() },
                step: s.chat.status().unwrap_or_else(|| "Thinking".into()),
                lit: u8::try_from((now_ms() / 180) % 16).unwrap_or(0),
                state: "running".into(),
                ..Job::default()
            };
            cards.push(CardRow { job, chat: true });
        }
        cards.extend(jobs.into_iter().map(|job| CardRow { job, chat: false }));
        // changed in place: a card made anew each second takes its buttons away from under a press
        let same = |a: &CardRow, b: &CardRow| a.chat == b.chat && a.job.id == b.job.id;
        self.cards.borrow_mut().set(cards, same, CardRow::show);
    }
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Shows the running app's window, from any thread (a second start of Atlas asks for this).
pub fn show_from_anywhere(ui: &slint::Weak<AppWindow>, page: Option<String>) {
    let ui = ui.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui.upgrade() {
            bring_forward(&ui);
            if let Some(page) = page {
                ui.global::<Shell>().set_page(page.into());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_lines_are_short_and_plain() {
        assert_eq!(spoken_line("**Hi** there\n\n`code`", 50), "Hi there code");
        let long = "word ".repeat(100);
        let s = spoken_line(&long, 20);
        assert!(s.ends_with('…') && s.chars().count() <= 21);
    }

    #[test]
    fn a_second_without_frames_stops_the_clock_and_a_frame_starts_it() {
        let v = Visibility::default();
        v.shown.set(true);
        // before the first frame nothing counts as stalled
        assert!(!v.notice_stall(true) && !v.notice_stall(true));
        v.frame_drawn();
        assert!(!v.notice_stall(true));
        assert!(v.notice_stall(true) && !v.live());
        assert!(v.frame_drawn() && v.live());
        // less motion: no frames is normal
        assert!(!v.notice_stall(false) && !v.notice_stall(false));
        v.covered.set(true);
        assert!(!v.live());
    }

    #[test]
    fn the_clock_line_has_day_date_and_time() {
        let c = clock_line();
        assert!(c.contains(" · ") && (c.ends_with("AM") || c.ends_with("PM")), "{c}");
    }
}
