//! # A stand-in brain that streams
//!
//! The shell's mock (`crate::mock`) answers in one piece after 0.7 s. A real model streams: a pause while it thinks,
//! then the reply in uneven bursts of a few words, sometimes a long one, sometimes a stall. This [`Chat`] does that,
//! deterministically, so the chat screen's streaming can be tested and its frame times measured against something
//! that behaves like Gemini on a phone connection.
//!
//! It runs one short-lived thread per reply, which sleeps until each burst is due and stops when the reply is done
//! or you press Stop (no polling: each sleep is the real gap to the next burst). Nothing here is used by the app
//! itself: it's for tests and the measurement harness.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::services::{Chat, Event, Hub, Message, Whose};

/// A long reply with every kind of block the chat draws: what the measurement streams.
pub const LONG_REPLY: &str = "Here's a plan for **the week**, built around your mornings and the two deadlines you \
mentioned. I've kept *Thursday evening* free, as you asked, and moved the gym to the days you sleep best.\n\n\
## The days\n\
Now: Finish the Atlas screens\n\
Next: Review the trading journal\n\
Waiting: Ada's reply about Thursday\n\
Done today: Morning run, 5 km\n\n\
### What matters most\n\
1. Ship the chat screen, with streaming that never stutters.\n\
2. Measure it: frame times while a reply streams, and idle CPU when hidden.\n\
3. Write down what you learned, so the next person can follow it.\n\n\
- Keep the glass, the orb and the glow: the look is part of the product.\n\
- Read [the Slint docs](https://slint.dev/docs) on `StyledText` before Friday.\n  - Especially how links and selection work.\n\n\
> Small steps every day beat a heroic weekend.\n\n\
A quick check of the numbers so far:\n\n\
| Day | Focus | Hours |\n\
|---|---|---|\n\
| Monday | Chat screen | 5 |\n\
| Tuesday | Log and Me | 4 |\n\
| Wednesday | Terminal | 3 |\n\n\
```rust\n\
fn main() {\n    println!(\"the reply flows in a few characters a frame\");\n}\n\
```\n\n\
---\n\n\
That's the week. Tell me if you want the gym on Saturday instead, or if Thursday needs to move; I'll rearrange \
the rest around it. You can also say **\"remind me each morning\"** and I'll put the day's first step in your Log \
at 7:00, with an alarm for anything marked as important. 👍🏾 Ẹ ṣé o!";

/// How a reply arrives: (pause before this burst in ms, characters in it). Generated from a seed: mostly 3–12
/// characters every 15–45 ms (about 60 tokens a second), now and then a burst of 80–240 at once after a 150–400 ms
/// stall, as a model's stream looks on a mobile connection.
#[must_use]
pub fn schedule(len: usize, seed: u64) -> Vec<(u64, usize)> {
    let mut rng = seed.max(1);
    let mut next = move || {
        // xorshift64*: deterministic, no dependency
        rng ^= rng >> 12;
        rng ^= rng << 25;
        rng ^= rng >> 27;
        rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33
    };
    let mut out = Vec::new();
    let mut sent = 0;
    while sent < len {
        let r = next();
        let (pause, n) = if r % 17 == 0 {
            (150 + next() % 250, 80 + usize::try_from(next() % 160).unwrap_or(0))
        } else {
            (15 + next() % 30, 3 + usize::try_from(next() % 10).unwrap_or(0))
        };
        let n = n.min(len - sent);
        out.push((pause, n));
        sent += n;
    }
    out
}

#[derive(Default)]
struct State {
    messages: Vec<Message>,
    busy: bool,
    status: Option<String>,
}

/// A [`Chat`] whose replies stream.
pub struct StreamingChat {
    state: Arc<Mutex<State>>,
    hub: Hub,
    reply: String,
    /// Which reply is current: a stopped or replaced one notices and ends.
    generation: Arc<AtomicU64>,
    /// Milliseconds of thinking before the first words.
    think_ms: u64,
}

fn lock(m: &Mutex<State>) -> MutexGuard<'_, State> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StreamingChat {
    /// A chat that answers every message with `reply`, streamed, its events sent through `hub`.
    #[must_use]
    pub fn new(hub: Hub, reply: &str) -> Arc<Self> {
        Arc::new(Self {
            state: Arc::default(),
            hub,
            reply: reply.to_owned(),
            generation: Arc::default(),
            think_ms: 600,
        })
    }

    /// Starts with this conversation.
    pub fn seed(&self, messages: Vec<Message>) {
        lock(&self.state).messages = messages;
    }
}

impl Chat for StreamingChat {
    fn messages(&self) -> Vec<Message> {
        lock(&self.state).messages.clone()
    }

    fn send(&self, text: &str, _whose: Whose) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return true;
        }
        {
            let mut st = lock(&self.state);
            st.messages.push(Message { user: true, text: text.to_owned(), source: String::new(), steps: vec![] });
            st.busy = true;
            st.status = Some("Thinking".into());
        }
        self.hub.emit(Event::Chat);
        self.hub.emit(Event::Busy(true));
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (state, hub, gen_now, reply, think) =
            (self.state.clone(), self.hub.clone(), self.generation.clone(), self.reply.clone(), self.think_ms);
        thread::spawn(move || {
            let current = || gen_now.load(Ordering::SeqCst) == generation;
            thread::sleep(Duration::from_millis(think));
            {
                let mut st = lock(&state);
                if !current() || !st.busy {
                    return;
                }
                st.status = Some("Writing".into());
                st.messages.push(Message {
                    user: false,
                    text: String::new(),
                    source: "Stand-in brain (streaming)".into(),
                    steps: vec!["Planned the week".into(), "Read your calendar".into()],
                });
            }
            hub.emit(Event::Chat);
            let chars: Vec<char> = reply.chars().collect();
            let mut at = 0;
            for (pause, n) in schedule(chars.len(), 20_261_221) {
                thread::sleep(Duration::from_millis(pause));
                {
                    let mut st = lock(&state);
                    if !current() || !st.busy {
                        return;
                    }
                    let piece: String = chars[at..at + n].iter().collect();
                    if let Some(m) = st.messages.last_mut() {
                        m.text.push_str(&piece);
                    }
                }
                at += n;
                hub.emit(Event::Chat);
            }
            {
                let mut st = lock(&state);
                if !current() {
                    return;
                }
                st.busy = false;
                st.status = None;
            }
            hub.emit(Event::Chat);
            hub.emit(Event::Busy(false));
        });
        true
    }

    fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        let was = {
            let mut st = lock(&self.state);
            st.status = None;
            std::mem::replace(&mut st.busy, false)
        };
        if was {
            self.hub.emit(Event::Busy(false));
        }
    }

    fn new_chat(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        {
            let mut st = lock(&self.state);
            st.messages.clear();
            st.busy = false;
        }
        self.hub.emit(Event::Chat);
    }

    fn busy(&self) -> bool {
        lock(&self.state).busy
    }

    fn status(&self) -> Option<String> {
        lock(&self.state).status.clone()
    }

    fn brain(&self) -> Option<String> {
        Some("Stand-in brain · streaming".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Instant;

    #[test]
    fn the_schedule_covers_the_reply_in_uneven_bursts() {
        let s = schedule(LONG_REPLY.chars().count(), 7);
        assert_eq!(s.iter().map(|p| p.1).sum::<usize>(), LONG_REPLY.chars().count());
        assert!(s.iter().any(|p| p.1 >= 80), "some bursts are big");
        assert!(s.iter().filter(|p| p.1 <= 12).count() > s.len() / 2, "most are small");
    }

    #[test]
    fn a_reply_streams_in_pieces_and_ends() {
        let hub = Hub::new();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        hub.connect(Arc::new(move |e| {
            let _ = tx.lock().unwrap_or_else(PoisonError::into_inner).send(e);
        }));
        let chat = StreamingChat::new(hub, "One two three four five six seven eight nine ten.");
        chat.send("count", Whose::default());
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut pieces = 0;
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(Event::Chat) => pieces += 1,
                Ok(Event::Busy(false)) => break,
                _ => {}
            }
        }
        let msgs = chat.messages();
        assert_eq!(msgs.last().map(|m| m.text.as_str()), Some("One two three four five six seven eight nine ten."));
        assert!(pieces > 3, "{pieces} pieces");
        assert!(!chat.busy());
    }
}
