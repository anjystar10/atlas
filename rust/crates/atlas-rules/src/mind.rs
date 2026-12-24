//! # What the Atlas Mind is made of
//!
//! The Mind is Atlas's face since 0.12.5: a star of light inside a shell that carries the voice, with a glowing cluster
//! for each part of Atlas. This is its data and its shape, with no drawing in it: which real things each cluster holds
//! ([`parts_from`], from `minddata.js`), and where every point and line goes ([`build`], from `mind.js`). Both apps build
//! the same Mind from the same things; `tools/mind-fixtures.json` holds them to it.
//!
//! A cluster with nothing in it stays a single faint point: the Mind never shows made-up memories or bots.

use crate::js;

/// Points drawn per cluster; the count shown is always the true one.
pub const MAX_NODES: usize = 90;
/// The same for the small Mind.
pub const MAX_NODES_MINI: usize = 24;

/// One of the six parts of Atlas around the core.
#[derive(Debug, PartialEq)]
pub struct Part {
    /// Its id.
    pub id: &'static str,
    /// Its name on screen.
    pub name: &'static str,
    /// The page "Open" goes to.
    pub tab: &'static str,
    /// Red, green, blue, 0..1.
    pub color: [f64; 3],
    /// Where it sits around the core, in degrees.
    pub angle: f64,
    /// How far in front of the core (positive) or behind it.
    pub depth: f64,
    /// What it holds, in a line.
    pub about: &'static str,
    /// What to say when there is nothing in it.
    pub none: &'static str,
}

/// The clusters, in the order they sit around the core.
pub const PARTS: [Part; 6] = [
    Part {
        id: "memories",
        name: "Memories",
        tab: "me",
        color: [0.62, 0.42, 1.0],
        angle: 127.0,
        depth: 0.35,
        about: "What you asked Atlas to remember.",
        none: "Nothing remembered yet. Say \"remember that…\".",
    },
    Part {
        id: "reminders",
        name: "Reminders",
        tab: "log",
        color: [1.0, 0.36, 0.62],
        angle: 49.0,
        depth: -0.3,
        about: "What is coming up.",
        none: "No reminders waiting.",
    },
    Part {
        id: "bots",
        name: "Bots",
        tab: "bots",
        color: [0.2, 0.86, 1.0],
        angle: 7.0,
        depth: 0.4,
        about: "Your team, and what it is doing.",
        none: "No bots yet.",
    },
    Part {
        id: "trading",
        name: "Trading",
        tab: "me",
        color: [0.22, 1.0, 0.62],
        angle: -44.0,
        depth: -0.25,
        about: "The trading accounts you connected.",
        none: "No trading account connected.",
    },
    Part {
        id: "devices",
        name: "Devices",
        tab: "me",
        color: [0.32, 0.5, 1.0],
        angle: -124.0,
        depth: 0.3,
        about: "The devices Atlas runs on.",
        none: "Only this PC.",
    },
    Part {
        id: "apps",
        name: "Apps",
        tab: "me",
        color: [1.0, 0.52, 0.34],
        angle: 174.0,
        depth: -0.35,
        about: "Services Atlas can use for you.",
        none: "Nothing connected yet.",
    },
];

/// What Atlas has, as it keeps it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// Memories, oldest first.
    pub memories: Vec<String>,
    /// Reminders and tasks.
    pub tasks: Vec<Task>,
    /// Your bots.
    pub bots: Vec<Bot>,
    /// Their jobs, helpers' included.
    pub jobs: Vec<Job>,
    /// Trading accounts.
    pub accounts: Vec<Account>,
    /// Your devices.
    pub devices: Vec<Device>,
    /// Connected services, by name.
    pub apps: Vec<String>,
}

/// A reminder or task.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    /// What it is.
    pub title: String,
    /// Still to come (not done, not cancelled).
    pub open: bool,
    /// When it starts, in milliseconds; `None`: no time.
    pub start_at: Option<f64>,
    /// When, in words.
    pub when: String,
}

/// A bot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bot {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// A bot's job, as far as the Mind cares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    /// The bot on it.
    pub bot: String,
    /// It helps another job: not one of its own.
    pub helper: bool,
    /// It waits for you.
    pub waiting: bool,
    /// It is being worked on.
    pub running: bool,
}

/// A trading account.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// Its name, or whatever names it.
    pub name: String,
    /// "demo", "paper", "live"; empty: not said.
    pub mode: String,
}

/// A device of yours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// Its name.
    pub name: String,
    /// It is there now.
    pub online: bool,
}

/// One thing in a cluster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What it is.
    pub title: String,
    /// A word about it ("Working", "LIVE"), or nothing.
    pub note: String,
}

/// A part with what is in it. Its count is the number of items: always the true one.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// Which part.
    pub part: &'static Part,
    /// What is in it.
    pub items: Vec<Item>,
    /// Something in it is being worked on.
    pub busy: bool,
    /// Something in it needs you.
    pub needs: bool,
}

/// `String(s).replace(/\s+/g, ' ').trim().slice(0, 90)`.
fn clean(s: &str) -> String {
    let words: Vec<&str> = s.split(js::is_space).filter(|w| !w.is_empty()).collect();
    js::take(&words.join(" "), 90).to_owned()
}

fn item(title: &str, note: impl Into<String>) -> Option<Item> {
    let title = clean(title);
    (!title.is_empty()).then(|| Item { title, note: note.into() })
}

/// The six clusters with what is really in them.
#[must_use]
pub fn parts_from(src: &Source) -> Vec<Cluster> {
    let jobs: Vec<&Job> = src.jobs.iter().filter(|j| !j.helper).collect();
    let mut open: Vec<&Task> = src.tasks.iter().filter(|t| t.open).collect();
    open.sort_by(|a, b| a.start_at.unwrap_or(f64::INFINITY).total_cmp(&b.start_at.unwrap_or(f64::INFINITY)));
    PARTS
        .iter()
        .map(|part| {
            let items: Vec<Item> = match part.id {
                "memories" => src.memories.iter().rev().filter_map(|m| item(m, "")).collect(),
                "reminders" => open.iter().filter_map(|t| item(&t.title, t.when.as_str())).collect(),
                "bots" => src
                    .bots
                    .iter()
                    .filter_map(|b| {
                        let mine = || jobs.iter().filter(|j| j.bot == b.id);
                        let note = if mine().any(|j| j.waiting) {
                            "Needs you"
                        } else if mine().any(|j| j.running) {
                            "Working"
                        } else {
                            ""
                        };
                        item(&b.name, note)
                    })
                    .collect(),
                "trading" => src.accounts.iter().filter_map(|a| item(&a.name, js::upper(&a.mode))).collect(),
                "devices" => {
                    src.devices.iter().filter_map(|d| item(&d.name, if d.online { "Online" } else { "" })).collect()
                }
                _ => src.apps.iter().filter_map(|a| item(a, "")).collect(),
            };
            let bots = part.id == "bots";
            Cluster {
                part,
                items,
                busy: bots && jobs.iter().any(|j| j.running),
                needs: bots && jobs.iter().any(|j| j.waiting),
            }
        })
        .collect()
}

/// Changes only when the picture has to be built again (not when a bot starts or stops).
#[must_use]
pub fn shape_of(parts: &[Cluster]) -> String {
    let one = |c: &Cluster| format!("{}:{}", c.part.id, c.items.len().min(MAX_NODES));
    parts.iter().map(one).collect::<Vec<_>>().join("|")
}

// ---------------------------------------------------------------------- the shape: always built the same way

type V = [f64; 3];

const ICE: V = [0.62, 0.78, 1.0];
const WHITE: V = [0.95, 0.97, 1.0];

/// Numbers in one point of [`Shape::points`]: x y z, r g b, size, group, seed, kind.
pub const POINT: usize = 10;
/// Numbers in one line of [`Shape::lines`]: from x y z, to x y z, r g b, from and to along its path, phase, group, width,
/// light.
pub const LINE: usize = 15;

/// Where a cluster is, for its name and for taps.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// Its middle.
    pub at: V,
    /// Its things, in order (as many as are drawn).
    pub nodes: Vec<V>,
}

/// Every point and line of the Mind, as the drawing takes them. Groups 0 to 5 are the clusters, 6 the core and its
/// threads, 7 the shell. Kinds of point: 0 the star, 1 the shell, 2 a node or a thread's end, 3 dust far behind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// [`POINT`] numbers each.
    pub points: Vec<f32>,
    /// [`LINE`] numbers each.
    pub lines: Vec<f32>,
    /// One for each cluster.
    pub places: Vec<Place>,
}

/// The original's dice: the same rolls in both apps.
struct Dice(f64);

impl Dice {
    /// 0..1.
    fn r(&mut self) -> f64 {
        self.0 = (self.0 * 16807.0) % 2_147_483_647.0;
        self.0 / 2_147_483_647.0
    }
    /// Around 0, mostly within 1.
    fn g(&mut self) -> f64 {
        let mut t = 0.0;
        for _ in 0..4 {
            t += self.r();
        }
        (t - 2.0) * 0.9
    }
    fn g3(&mut self) -> V {
        let x = self.g();
        let y = self.g();
        [x, y, self.g()]
    }
}

fn mix(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn norm(a: V) -> V {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|x| x / if l == 0.0 { 1.0 } else { l })
}
fn dist(a: V, b: V) -> f64 {
    let d: V = std::array::from_fn(|i| a[i] - b[i]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The `n` points nearest to point `i`, nearest first.
fn nearest(ps: &[V], i: usize, n: usize) -> Vec<usize> {
    let mut best: Vec<(f64, usize)> = Vec::with_capacity(n + 1);
    for (j, p) in ps.iter().enumerate() {
        if j == i {
            continue;
        }
        let d = dist(ps[i], *p);
        if best.len() == n && d >= best[n - 1].0 {
            continue;
        }
        let at = best.partition_point(|b| b.0 <= d);
        best.insert(at, (d, j));
        best.truncate(n);
    }
    best.into_iter().map(|b| b.1).collect()
}

/// How a line looks: colour, group, width, light.
#[derive(Clone, Copy)]
struct Ink {
    color: V,
    group: f64,
    width: f64,
    light: f64,
}

struct Pen {
    dice: Dice,
    out: Shape,
}

impl Pen {
    /// A point. Its seed is the next roll of the dice.
    fn point(&mut self, p: V, color: V, size: f64, group: f64, kind: f64) {
        let seed = self.dice.r();
        let all = [p[0], p[1], p[2], color[0], color[1], color[2], size, group, seed, kind];
        self.out.points.extend(all.map(|x| x as f32));
    }

    fn line(&mut self, a: V, b: V, along: (f64, f64), phase: f64, ink: Ink) {
        let c = ink.color;
        let ends = [a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]];
        self.out.lines.extend(ends.map(|x| x as f32));
        self.out.lines.extend([along.0, along.1, phase, ink.group, ink.width, ink.light].map(|x| x as f32));
    }

    /// A curve, in `n` straight pieces. Its phase is the next roll.
    fn path(&mut self, f: impl Fn(f64) -> V, n: usize, ink: Ink) {
        let phase = self.dice.r();
        let mut a = f(0.0);
        for i in 1..=n {
            let (from, to) = ((i - 1) as f64 / n as f64, i as f64 / n as f64);
            let b = f(to);
            self.line(a, b, (from, to), phase, ink);
            a = b;
        }
    }

    /// The star: long points along the axes, shorter ones between.
    fn star(&mut self, mini: bool) {
        let mut dirs: Vec<(V, f64)> = Vec::new();
        for s in [1.0, -1.0] {
            dirs.extend([([s, 0.0, 0.0], 0.92), ([0.0, s, 0.0], 0.92), ([0.0, 0.0, s], 0.8)]);
            for a in [1.0, -1.0] {
                dirs.extend([(norm([s, a, 0.0]), 0.62), (norm([s, 0.0, a]), 0.5), (norm([0.0, s, a]), 0.5)]);
            }
        }
        for i in 0..if mini { 700 } else { 1700 } {
            let (d, len) = dirs[i % dirs.len()];
            let t = self.dice.r().powf(1.7);
            let w = 0.15 * (1.0 - t).powf(1.6) + 0.006;
            let off = self.dice.g3();
            let p = std::array::from_fn(|k| d[k] * t * len + off[k] * w);
            let size = 1.5 + self.dice.r() * 1.8;
            self.point(p, mix(WHITE, [0.45, 0.5, 1.0], t * 0.9), size, 6.0, 0.0);
        }
    }

    /// The shell that carries the voice.
    fn shell(&mut self, mini: bool) {
        let n = if mini { 200 } else { 460 };
        let shell: Vec<V> = (0..n)
            .map(|i| {
                let y = 1.0 - (2.0 * (f64::from(i) + 0.5)) / f64::from(n);
                let (q, a) = ((1.0 - y * y).sqrt(), f64::from(i) * 2.39996);
                [a.cos() * q, y, a.sin() * q]
            })
            .collect();
        let gap = |p: V| 0.5 + 0.5 * (p[0] * 3.1 + 1.0).sin() * (p[1] * 2.7 + p[2] * 1.9).sin();
        for (i, &p) in shell.iter().enumerate() {
            let color = mix(ICE, [0.55, 0.4, 1.0], self.dice.r());
            let size = if gap(p) < 0.42 { 1.1 } else { 2.0 } + self.dice.r() * 1.6;
            self.point(p, color, size, 7.0, 1.0);
            // left open: a half-finished constellation, not a neat ball
            if gap(p) < 0.42 {
                continue;
            }
            for j in nearest(&shell, i, 3) {
                if j > i && gap(shell[j]) > 0.3 {
                    let phase = self.dice.r();
                    let ink = Ink { color: [0.42, 0.55, 1.0], group: 7.0, width: 0.8, light: 0.34 };
                    self.line(p, shell[j], (0.0, 1.0), phase, ink);
                }
            }
        }
    }

    /// Loose threads, reaching out from the shell.
    fn threads(&mut self, mini: bool) {
        for i in 0..if mini { 46 } else { 120 } {
            let d = {
                let v = self.dice.g3();
                norm([v[0], v[1], v[2] * 0.55])
            };
            let q = norm(self.dice.g3());
            let len = 0.6 + self.dice.r() * if mini { 1.2 } else { 1.7 };
            let bend = (self.dice.r() - 0.5) * 0.9;
            let color = mix(ICE, [0.5, 0.42, 1.0], self.dice.r());
            let f = |t: f64| -> V {
                let wave = 0.09 * (t * 7.0 + f64::from(i)).sin();
                std::array::from_fn(|k| d[k] * (1.0 + len * t) + q[k] * bend * t * t + q[(k + 1) % 3] * wave)
            };
            let width = 0.75 + self.dice.r() * 0.5;
            self.path(f, if mini { 9 } else { 14 }, Ink { color, group: 6.0, width, light: 0.2 });
            let size = 1.6 + self.dice.r().powi(3) * 4.0;
            self.point(f(1.0), WHITE, size, 6.0, 2.0);
            if mini {
                continue;
            }
            let many = (self.dice.r() * 3.4).floor() as usize;
            for _ in 0..many {
                let at = 0.35 + self.dice.r() * 0.5;
                let o = f(at);
                let way = {
                    let v = self.dice.g3();
                    norm(std::array::from_fn(|k| d[k] * 0.9 + v[k] * 0.9))
                };
                let far = 0.18 + self.dice.r() * 0.5;
                let curl = (self.dice.r() - 0.5) * 0.5;
                let w = |t: f64| -> V { std::array::from_fn(|k| o[k] + way[k] * far * t + q[k] * curl * t * t) };
                let width = 0.5 + self.dice.r() * 0.3;
                self.path(w, 6, Ink { color, group: 6.0, width, light: 0.17 });
                let tip = mix(ICE, WHITE, self.dice.r());
                let size = 1.0 + self.dice.r() * 1.6;
                self.point(w(1.0), tip, size, 6.0, 2.0);
            }
        }
    }

    /// A cluster: `shown` things around `part`'s place, joined to their neighbours and to the core.
    fn cluster(&mut self, part: &Part, group: usize, shown: usize, mini: bool) {
        // each has its own dice, so remembering one more thing doesn't rearrange the others
        self.dice = Dice(1000.0 + group as f64 * 77.0);
        let gr = group as f64;
        let a = part.angle * std::f64::consts::PI / 180.0;
        let at = [a.cos() * 2.85, a.sin() * 2.35, part.depth * 2.0];
        let wide = 0.45 + 0.55 * (shown as f64 / 26.0).min(1.0);
        let mut ns: Vec<V> = vec![at];
        for _ in 0..shown {
            let v = self.dice.g3();
            ns.push([at[0] + v[0] * 0.64 * wide, at[1] + v[1] * 0.52 * wide, at[2] + v[2] * 0.55 * wide]);
        }
        self.out.places.push(Place { at, nodes: ns[1..].to_vec() });
        let lit = if shown > 0 { 1.0 } else { 0.4 };
        for (i, &p) in ns.iter().enumerate() {
            let near = i <= 8;
            let color = mix(part.color, WHITE, if near { 0.35 } else { self.dice.r() * 0.2 }).map(|x| x * lit);
            let size = if i == 0 {
                8.0
            } else if near {
                5.2
            } else {
                2.4 + self.dice.r() * 2.0
            };
            self.point(p, color, size, gr, 2.0);
            for j in nearest(&ns, i, if near { 5 } else { 3 }) {
                if j > i {
                    let phase = self.dice.r();
                    self.line(
                        p,
                        ns[j],
                        (0.0, 1.0),
                        phase,
                        Ink { color: part.color, group: gr, width: 0.75, light: 0.32 },
                    );
                }
            }
        }
        let threads = match (shown > 0, mini) {
            (false, _) => 5,
            (true, true) => 9,
            (true, false) => 17,
        };
        for _ in 0..threads {
            let to = ns[(self.dice.r() * ns.len().min(24) as f64).floor() as usize];
            let v = self.dice.g3();
            let s = norm(std::array::from_fn(|k| at[k] + v[k] * 2.1));
            let v = self.dice.g3();
            let m1: V = std::array::from_fn(|k| s[k] * 1.55 + v[k] * 0.8);
            let v = self.dice.g3();
            let m2: V = std::array::from_fn(|k| s[k] + (to[k] - s[k]) * 0.72 + v[k] * 0.7);
            let f = |t: f64| -> V {
                let u = 1.0 - t;
                std::array::from_fn(|k| {
                    u * u * u * s[k] + 3.0 * u * u * t * m1[k] + 3.0 * u * t * t * m2[k] + t * t * t * to[k]
                })
            };
            let color = mix(part.color, ICE, 0.25).map(|x| x * lit);
            let width = 0.85 + self.dice.r() * 0.6;
            self.path(f, if mini { 11 } else { 18 }, Ink { color, group: gr, width, light: 0.24 });
        }
    }

    /// Dust, far behind.
    fn dust(&mut self) {
        self.dice = Dice(99.0);
        for _ in 0..420 {
            let v = self.dice.g3();
            let color = mix(ICE, [0.6, 0.4, 1.0], self.dice.r());
            let size = 1.0 + self.dice.r() * 1.3;
            self.point([v[0] * 6.0, v[1] * 4.4, v[2] * 4.0 - 1.0], color, size, 6.0, 3.0);
        }
    }
}

/// The Mind for these counts, one for each of [`PARTS`]. `mini`: the small one (the chat's corner, alarms).
#[must_use]
pub fn build(counts: &[usize; 6], mini: bool) -> Shape {
    let mut pen = Pen { dice: Dice(7.0), out: Shape::default() };
    pen.star(mini);
    pen.shell(mini);
    pen.threads(mini);
    for (group, (part, count)) in PARTS.iter().zip(counts).enumerate() {
        pen.cluster(part, group, (*count).min(if mini { MAX_NODES_MINI } else { MAX_NODES }), mini);
    }
    if !mini {
        pen.dust();
    }
    pen.out
}
