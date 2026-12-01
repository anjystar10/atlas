//! Phase-0 spike: the Atlas orb (a glowing blue-violet sphere that breathes) in iced, plus the text cases the real app
//! must get right (Nigerian English, Yoruba diacritics, emoji with skin tones) and a text field (IME path).
//! `ORB_STILL=1` starts with the animation off, to measure a truly idle window.

use iced::widget::{button, canvas, column, container, text, text_input};
use iced::{
    Color, Element, Length, Point, Rectangle, Renderer, Subscription, Theme, mouse, window,
};
use std::time::Instant;

struct Orb {
    animate: bool,
    start: Instant,
    phase: f32,
    input: String,
}

#[derive(Debug, Clone)]
enum Msg {
    Tick(Instant),
    Toggle,
    Input(String),
}

fn boot() -> Orb {
    Orb {
        animate: std::env::var_os("ORB_STILL").is_none(),
        start: Instant::now(),
        phase: 0.0,
        input: String::new(),
    }
}

fn update(s: &mut Orb, m: Msg) {
    match m {
        Msg::Tick(now) => s.phase = (now - s.start).as_secs_f32() % 4.0 / 4.0,
        Msg::Toggle => s.animate = !s.animate,
        Msg::Input(v) => s.input = v,
    }
}

struct Sphere {
    breathe: f32,
}

impl<M> canvas::Program<M> for Sphere {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let c = f.center();
        let r = 110.0 + 15.0 * self.breathe;
        // iced's canvas has linear gradients only: the glow and the radial body are stacked translucent discs
        for i in (0..10).rev() {
            let k = i as f32 / 10.0;
            let glow = Color {
                r: 0.48,
                g: 0.36,
                b: 1.0,
                a: 0.05 * (1.0 - k) * (0.6 + 0.4 * self.breathe),
            };
            f.fill(&canvas::Path::circle(c, r + 8.0 + 30.0 * k), glow);
        }
        for i in 0..14 {
            let k = i as f32 / 14.0;
            let col = Color {
                r: 0.16 + 0.27 * k,
                g: 0.07 + 0.48 * k,
                b: 0.38 + 0.62 * k,
                a: 1.0,
            };
            f.fill(&canvas::Path::circle(c, r * (1.0 - 0.9 * k)), col);
        }
        let hl = Point::new(c.x - r * 0.35, c.y - r * 0.45);
        f.fill(
            &canvas::Path::circle(hl, r * 0.16),
            Color {
                a: 0.25,
                ..Color::WHITE
            },
        );
        vec![f.into_geometry()]
    }
}

fn view(s: &Orb) -> Element<'_, Msg> {
    let breathe = 0.5 + 0.5 * (s.phase * std::f32::consts::TAU).sin();
    let orb = canvas(Sphere { breathe }).width(Length::Fill).height(300);
    column![
        orb,
        text("Oya, send am 👍🏾  Ẹ káàbọ̀, Chukwuemeka — no wahala ✅")
            .size(16)
            .color(Color::from_rgb8(0xdf, 0xe6, 0xff)),
        button(text(if s.animate {
            "Pause the orb"
        } else {
            "Breathe"
        }))
        .on_press(Msg::Toggle),
        container(text_input("Type to Atlas…", &s.input).on_input(Msg::Input)).padding(4),
    ]
    .spacing(16)
    .padding(24)
    .into()
}

fn subscription(s: &Orb) -> Subscription<Msg> {
    // frames only while animating: paused = no redraws, no CPU
    if s.animate {
        window::frames().map(Msg::Tick)
    } else {
        Subscription::none()
    }
}

fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title("Atlas orb (iced spike)")
        .subscription(subscription)
        .theme(Theme::Dark)
        .window_size((420.0, 480.0))
        .run()
}
