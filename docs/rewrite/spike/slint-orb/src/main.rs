//! Phase-0 spike: the Atlas orb (a glowing blue-violet sphere that breathes) in Slint, plus the text cases the real app
//! must get right (Nigerian English, Yoruba diacritics, emoji with skin tones) and a text field (IME path).
//! `ORB_STILL=1` starts with the animation off, to measure a truly idle window.

slint::slint! {
    export component OrbWindow inherits Window {
        title: "Atlas orb (Slint spike)";
        preferred-width: 420px;
        preferred-height: 480px;
        background: #070a14;

        in-out property <bool> animate: true;
        // animation-tick() only keeps the window redrawing while `animate` is true: off = no frames, no CPU.
        property <float> phase: animate ? mod(animation-tick() / 1ms, 4000) / 4000 : 0;
        property <float> breathe: 0.5 + 0.5 * sin(phase * 360deg);

        VerticalLayout {
            padding: 24px;
            spacing: 16px;
            alignment: center;

            Rectangle {
                height: 300px;
                glow := Rectangle {
                    width: 220px + 30px * breathe;
                    height: self.width;
                    border-radius: self.width / 2;
                    background: @radial-gradient(circle, #6f8cff 0%, #5b3df5 45%, #2a1160 80%, #070a14 100%);
                    drop-shadow-blur: 24px + 24px * breathe;
                    drop-shadow-color: #7b5cff.with-alpha(0.55);
                    Rectangle {
                        x: parent.width * 0.28;
                        y: parent.height * 0.18;
                        width: parent.width * 0.22;
                        height: self.width * 0.6;
                        border-radius: self.height / 2;
                        background: #ffffff.with-alpha(0.25);
                    }
                }
            }

            Text {
                text: "Oya, send am 👍🏾  Ẹ káàbọ̀, Chukwuemeka — no wahala ✅";
                color: #dfe6ff;
                font-size: 16px;
                horizontal-alignment: center;
                wrap: word-wrap;
            }
            // the emoji font named outright (Windows: "Segoe UI Emoji"): shows whether colour glyphs render at all
            Text {
                text: "👍🏾 ✅ 🔥 🇳🇬";
                font-family: "Noto Color Emoji";
                font-size: 20px;
                horizontal-alignment: center;
            }
            TouchArea {
                height: 36px;
                clicked => { root.animate = !root.animate; }
                Rectangle {
                    border-radius: 18px;
                    background: #1b2140;
                    Text { text: root.animate ? "Pause the orb" : "Breathe"; color: #dfe6ff; }
                }
            }
            Rectangle {
                height: 36px;
                border-radius: 8px;
                background: #11162b;
                input := TextInput {
                    x: 10px;
                    width: parent.width - 20px;
                    vertical-alignment: center;
                    color: #ffffff;
                    text: "Type to Atlas…";
                }
            }
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let w = OrbWindow::new()?;
    if std::env::var_os("ORB_STILL").is_some() {
        w.set_animate(false);
    }
    w.run()
}
