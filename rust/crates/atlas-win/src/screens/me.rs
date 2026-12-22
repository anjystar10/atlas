//! # The Me page
//!
//! The Rust half of `ui/screens/me.slint`: fills `MeData` from the settings and sends your changes back. The settings
//! (brain, voice, this PC) aren't in the shell's services yet, so the page talks to [`settings::StandIn`] through the
//! [`settings::MeSettings`] interface asked of p7; the brain line also follows the chat service's answer once a real
//! brain is there. The look settings, "what works on this system" and About (with "Made with Slint") are the
//! shell's, shown with its kit.
//!
//! Keys: a typed key goes from its masked field to the settings, and the field is cleared once they took it; the page
//! only ever shows the masked form the settings give back. Nothing here logs.

#[path = "me/settings.rs"]
pub mod settings;
#[path = "me/guarded.rs"]
pub mod guarded;

use std::process::Child;
use std::rc::Rc;
use std::cell::{Cell, RefCell};

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use self::settings::{MeSettings, Snapshot, StandIn};
use crate::services::Event;
use crate::shell::{Ctx, Screen};
use crate::{AppWindow, MeChip, MeData, MeKey, MeVoice, Shell};

/// The Me screen, for the shell to attach.
#[must_use]
pub fn screen() -> Box<dyn Screen> {
    Box::new(MeScreen { settings: Rc::new(StandIn::default()), opened: Rc::default(), words_shown: Cell::default() })
}

struct MeScreen {
    /// Unguarded; `attach` puts it behind the gate for everything you can press.
    settings: Rc<dyn MeSettings>,
    opened: Rc<RefCell<Vec<Child>>>,
    /// The words Atlas should know are in their box: from then on the box is yours, and only you change it.
    words_shown: Cell<bool>,
}

fn chips(v: &[settings::Service]) -> ModelRc<MeChip> {
    ModelRc::new(VecModel::from(
        v.iter()
            .map(|s| MeChip { id: s.id.as_str().into(), name: s.name.as_str().into(), note: s.note.as_str().into() })
            .collect::<Vec<_>>(),
    ))
}

/// Puts a snapshot of the settings on the page.
fn fill(ui: &AppWindow, s: &Snapshot) {
    let d = ui.global::<MeData>();
    d.set_brain(s.brain.as_str().into());
    d.set_brain_note(s.brain_note.as_str().into());
    d.set_brain_ok(s.brain_ok);
    d.set_services(chips(&s.services));
    d.set_more(chips(&s.more));
    d.set_shown(MeChip {
        id: s.shown.id.as_str().into(),
        name: s.shown.name.as_str().into(),
        note: s.shown.note.as_str().into(),
    });
    d.set_local(s.local);
    d.set_key_hint(s.key_hint.as_str().into());
    d.set_key_url(s.key_url);
    d.set_keys(ModelRc::new(VecModel::from(
        s.keys
            .iter()
            .map(|k| MeKey { masked: k.masked.as_str().into(), status: k.status.as_str().into(), tone: k.tone.into() })
            .collect::<Vec<_>>(),
    )));
    d.set_can_use(s.can_use);
    d.set_model(s.model.as_str().into());
    d.set_dont_switch(s.dont_switch);
    d.set_dont_switch_note(s.dont_switch_note.as_str().into());
    d.set_keys_note(s.keys_note.as_str().into());
    d.set_device(ModelRc::new(VecModel::from(s.device.iter().map(SharedString::from).collect::<Vec<_>>())));
    d.set_device_note(s.device_note.as_str().into());
    d.set_speak_replies(s.speak_replies);
    d.set_natural(s.natural);
    d.set_voice_note(s.voice_note.as_str().into());
    d.set_engines(chips(&s.engines));
    d.set_engine(s.engine.as_str().into());
    d.set_voices(ModelRc::new(VecModel::from(
        s.voices
            .iter()
            .map(|v| MeVoice {
                id: v.id.as_str().into(),
                label: v.label.as_str().into(),
                about: v.about.as_str().into(),
                chosen: v.chosen,
            })
            .collect::<Vec<_>>(),
    )));
    d.set_finish(s.finish);
    d.set_sir(s.sir);
    d.set_speed(s.speed.as_str().into());
    d.set_keep_listening(s.keep_listening);
    d.set_languages(chips(&s.languages));
    d.set_language(s.language.as_str().into());
    d.set_patient(s.patient);
    d.set_patient_note(s.patient_note.as_str().into());
    d.set_eleven_note(s.eleven_note.as_str().into());
    d.set_eleven_keys(s.eleven_keys);
    d.set_on_screen(s.on_screen);
    d.set_ring_here(s.ring_here);
    d.set_alarm_sound(s.alarm_sound);
    d.set_name(s.name.as_str().into());
}

fn toast(ui: &AppWindow, text: &str) {
    // an empty message is the gate's refusal: it has told you itself
    if text.is_empty() {
        return;
    }
    ui.global::<Shell>().invoke_toast(text.into());
}

impl Screen for MeScreen {
    fn id(&self) -> &'static str {
        "me"
    }

    fn attach(&self, ui: &AppWindow, ctx: &Ctx) {
        let d = ui.global::<MeData>();
        let gate = ctx.gate.clone();
        let settings: Rc<dyn MeSettings> =
            Rc::new(guarded::Guarded::new(self.settings.clone(), Rc::new(move || gate.open())));
        // every change: tell the settings, then show what they now say
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_show_service(move |id| {
            s.show(&id);
            if let Some(ui) = weak.upgrade() {
                fill(&ui, &s.snapshot());
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_add_key(move |key| {
            let Some(ui) = weak.upgrade() else { return };
            match s.add_key(&key) {
                // taken: the field lets go of the key at once
                Ok(said) => {
                    ui.global::<MeData>().set_new_key(SharedString::new());
                    toast(&ui, &said);
                }
                // not taken: it stays in its masked field to be put right
                Err(said) => toast(&ui, &said),
            }
            fill(&ui, &s.snapshot());
        });
        let (s, opened) = (settings.clone(), self.opened.clone());
        d.on_get_key(move || {
            if let Some(url) = s.key_url() {
                super::chat::open_web_link(&mut opened.borrow_mut(), &url);
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_try_key(move |i| {
            let Some(ui) = weak.upgrade() else { return };
            let said = s.try_key(usize::try_from(i).unwrap_or(0));
            toast(&ui, &said);
            fill(&ui, &s.snapshot());
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_remove_key(move |i| {
            if let Ok(i) = usize::try_from(i) {
                s.remove_key(i);
            }
            if let Some(ui) = weak.upgrade() {
                fill(&ui, &s.snapshot());
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_use_shown(move || {
            s.use_shown();
            if let Some(ui) = weak.upgrade() {
                fill(&ui, &s.snapshot());
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_set_model(move |text| {
            let Some(ui) = weak.upgrade() else { return false };
            match s.set_model(&text) {
                Ok(()) => {
                    fill(&ui, &s.snapshot());
                    true
                }
                // not taken: what you typed stays where it is
                Err(why) => {
                    toast(&ui, &why);
                    false
                }
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_set(move |what, on| {
            s.set(&what, on);
            if let Some(ui) = weak.upgrade() {
                fill(&ui, &s.snapshot());
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_pick(move |what, id| {
            s.pick(&what, &id);
            if let Some(ui) = weak.upgrade() {
                fill(&ui, &s.snapshot());
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_preview(move |id| {
            s.preview(&id);
            if let Some(ui) = weak.upgrade() {
                fill(&ui, &s.snapshot());
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_test_voices(move || {
            let Some(ui) = weak.upgrade() else { return };
            let report = s.test_voices();
            ui.global::<MeData>().set_report(report.into());
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_add_eleven_key(move |key| {
            let Some(ui) = weak.upgrade() else { return };
            match s.add_eleven_key(&key) {
                Ok(said) => {
                    ui.global::<MeData>().set_eleven_key(SharedString::new());
                    toast(&ui, &said);
                }
                Err(said) => toast(&ui, &said),
            }
            fill(&ui, &s.snapshot());
        });
        let (s, weak, opened) = (settings.clone(), ui.as_weak(), self.opened.clone());
        d.on_eleven_button(move || {
            let Some(ui) = weak.upgrade() else { return };
            if s.snapshot().eleven_keys {
                s.remove_eleven_keys();
                fill(&ui, &s.snapshot());
            } else {
                super::chat::open_web_link(&mut opened.borrow_mut(), "https://elevenlabs.io/app/settings/api-keys");
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_set_words(move |text| {
            let Some(ui) = weak.upgrade() else { return false };
            match s.set_words(&text) {
                Ok(()) => {
                    toast(&ui, "Saved");
                    fill(&ui, &s.snapshot());
                    true
                }
                // not taken: what you typed stays where it is
                Err(why) => {
                    toast(&ui, &why);
                    false
                }
            }
        });
        let (s, weak) = (settings.clone(), ui.as_weak());
        d.on_set_name(move |text| {
            let Some(ui) = weak.upgrade() else { return false };
            match s.set_name(&text) {
                Ok(()) => {
                    fill(&ui, &s.snapshot());
                    true
                }
                // not taken: what you typed stays where it is
                Err(why) => {
                    toast(&ui, &why);
                    false
                }
            }
        });
    }

    fn refresh(&self, ui: &AppWindow, _ctx: &Ctx, event: &Event) {
        if matches!(event, Event::All) {
            let s = self.settings.snapshot();
            fill(ui, &s);
            if !self.words_shown.replace(true) {
                ui.global::<MeData>().set_words(s.words.as_str().into());
            }
        }
    }
}
