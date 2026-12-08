# Decision log

Every real choice made while building Atlas: what was decided, why, what else was considered, and what it cost.
Newest first. Each entry is short on purpose; the linked files have the detail.

---

### 2026-12-08 · A roadmap that steers the work ([ROADMAP.md](../ROADMAP.md))

- **Decision:** one file holds the plan from 0.12.0 to the final Atlas:
  - milestones M0–M8, then P (polish), then U (the ultimate Atlas);
  - each milestone has items, measurable "done when" targets, what it needs from you, and its decisions, each with a
    default.

  I follow it in order without being prompted.
- **Why this order:**
  - Encrypting your AI keys and sync code comes first, because both sit in plain text on both devices today.
  - The store comes next, because memory, bots and files all sit on it.
  - Then the brain, with an eval set so intelligence is measured.
  - Then bots, then voice.
  - Shared files come before trading.
  - The Windows app comes last among the big pieces, because it needs every other crate in Rust.
  - Polish comes after the Windows app, so the PC is polished once, in its final toolkit.
- **Also decided:**
  - A Health page counts reliability, resource and speed numbers on your devices. It records counts only, never
    content.
  - The CI-only x86_64 build is for the deep rig's measurements only. The smoke test keeps installing your exact arm64
    APK.
  - Pushes that only change docs no longer rebuild the app.
- **Where the spec and your later word differ**, the later word wins. ROADMAP.md §9 lists each difference.

### 2026-12-08 · Your messages use the reading font (bug fix, 0.12.0)
- **Cause:** `MainActivity.text()` turns small headings (HEAD under 18sp) into Geist SemiBold. HEAD and READ are the
  *same* Newsreader typeface object, so the 17sp message text was mistaken for a heading.
- **Fix:** set READ explicitly on the message bubble. **Lesson:** comparing objects by identity (`===`) to infer intent
  breaks when two names share one object.

### 2026-12-02 · Trading fails closed on unreadable instrument data
- **Decision:** refuse opening orders whose point value, limits or size can't be read; still allow closing (LIVE closes
  always ask). **Why:** a broker sending bad data must never slip an order past your limits; but blocking closes could
  trap you in a position. **Where:** `rust/crates/atlas-rules/src/trade.rs`, `desktop/traderules.js`.

### 2026-12-01 · Rewrite in Rust (C++ only through existing engines)
- **Decision:** one Rust core for both devices; Kotlin only for Android's required glue; Windows app in Rust with
  Slint; C++ only via llama.cpp / sherpa-onnx / ONNX Runtime. **Why:** Rust is as fast as C++ but prevents memory-safety
  bugs; one core ends phone/PC drift (most past bugs). **Considered:** Kotlin on Windows (needs a JVM, ~150–300 MB
  more RAM), Tauri (lighter than Electron but still a web view). **Cost:** weeks of work; the Windows UI is rebuilt.
  **Detail:** `docs/rewrite/ARCHITECTURE.md`.

### 2026-12-01 · Slint for the Windows interface
- **Why:** in the same animated-orb test, Slint idled at 0% CPU and ~9% animating vs iced's ~96%; it has accessibility,
  a tray, blur and springs. **Cost:** its free licence needs a "Made with Slint" credit in About.
  **Detail:** `docs/rewrite/ARCHITECTURE.md`, `docs/rewrite/spike/`.

### 2026-12-01 · Strip native libraries (0.11.6)
- **Cause:** the app module named no NDK version, so Gradle couldn't strip llama.cpp's debug info. **Effect:** APK
  75 MB → 26 MB, ~187 MB less storage.

### 2026-11-25 · Trading stop switch syncs across devices (0.11.4)
- **Decision:** a stop on either device stops the other at the next sync; only your own tap re-enables. Open orders
  on the other device are *not* auto-cancelled (could cancel your protective stops) — Atlas offers to.

### 2026-11-18 · Autonomy levels instead of asking for everything (0.11.0)
- **Decision:** Careful / Balanced (default) / Autopilot; risk tiers; scoped grants; Undo instead of asking for
  reversible actions. **Why:** you were tapping approve too often. **Never weakened:** money, deleting, new recipients,
  security and installs always ask; only your own words or taps grant anything.

### 2026-11-17 · Repo made public (as `anjystar10/atlas`, clean history)
- **Why:** free GitHub Actions minutes. **How:** a fresh repo with history rewritten to remove the signing key and your
  email; the old `atlas-app` stays private as a backup; the signing key lives encrypted in the repo.

### 2026-11-12 · Bots v2: standing bots with agents and sub-agents
- **Detail:** `docs/BOTS_V2.md`, research in `docs/process/grok-bot-research.md`.
