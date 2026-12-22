# Desktop screens A: Chat, Log, Me, and the terminal's content (R7, branch `rewrite-ui-a`)

The native PC app's first four screens, plugged into the phase-7 shell (`rewrite-p7`) through the screen contract in
`docs/rewrite/phase-7.md` "Screens". Owner: R7 (Claude, reassigned from Antigravity on 21 December 2026).

Owns only: `rust/crates/atlas-win/ui/screens/{chat,log,me,terminal}*`,
`rust/crates/atlas-win/src/screens/{chat,log,me,terminal}*`, this file and its pictures in `docs/rewrite/ui-a/`.
The visual reference is the Electron app (`desktop/renderer/`: `app.js` renderAtlas / renderLog / renderMe,
`style.css`, `md.js`, `uishape.js`, `hud.js` termPrint, `hud.css` `.tl-*`) and its screenshots in
`docs/rewrite/phase-7/electron/`.

## What was built

| Screen | Slint | Rust | What it does |
|---|---|---|---|
| Atlas (chat) | `ui/screens/chat.slint` | `src/screens/chat.rs` + `chat/` | the hello (orb, ideas, bots strip, no-brain note); the conversation: sticky head (small orb, brain line or what Atlas is doing, New Chat), bubbles, replies as md.js blocks, cards of rows, receipts, source line, Copy / Remember / Ask Again on hover; the ask bar; Latest ↓; the listening overlay; sheets |
| Log | `ui/screens/log.slint` | `src/screens/log.rs` + `log/book.rs` | heading and New Reminder; Remember Something; the latest four with their tags; Full History; entry actions (Forget, Edit, Doing It Now, Cancel It, Delete); the reminder sheet |
| Me | `ui/screens/me.slint` | `src/screens/me.rs` + `me/settings.rs` | Brain (service chips, More Services, key field and masked keys, model, Don't Switch Services); This Device; Voice (every setting of the Electron page); Connections (opens Your Devices, Trading, Email: screens B); On This PC (its switches, the shell's look settings, Your Name); what works on this system; About with "Made with Slint" |
| Terminal content | `ui/screens/terminal.slint` | `src/screens/terminal.rs` | the shell's lines with `you ▸` / `atlas ▸` in the line (wrapping back to the edge, as Electron), Atlas's Markdown, command output verbatim (columns kept), selectable, follows the newest line unless you scroll up |
| Shared | `ui/screens/chat/kit.slint` | | Round buttons, sheets, text areas, masked key fields, tags, block buttons, chips |
| Fonts | `ui/screens/chat/fonts/` | `make_reading_fonts.py` | "Atlas Reading": Newsreader and Geist Mono with the reply's and the terminal's line spacing built in |

How a reply streams without a stutter (`src/screens/chat.rs`):

1. Each chat event re-reads the conversation and compares each message's drawn form (`chat/view.rs`) with what's
   on screen. Only rows whose form changed are written, and inside a row only the blocks that changed, through
   per-message block models that are kept (so while a reply streams, one paragraph is re-laid out, not the page).
2. The reply's words don't land in lumps: they flow out a few characters a frame (`chat/reveal.rs`: the speed
   follows the backlog, about a quarter of a second behind a steady stream; a cut never splits an accent from its
   letter, an emoji from its skin tone or a flag in half). The 16 ms timer runs only while words are waiting, and
   not at all when the window can't be seen or you asked for less motion (then the words just appear).
3. Markdown left open on the line being written (`**bol`) is closed for the moment, so stars never flash.
4. The page glides to the newest words (an animated scroll) while you're within 260 px of the bottom; scrolling up
   stops it and shows Latest ↓.

## Proof

- Unit tests against mocks (`cargo test -p atlas-win --lib screens`): the uishape cases of
  `desktop/test/uishape.test.mjs`, md.js's blocks, inline Markdown that always parses as `StyledText` (HTML, entities,
  images, setext lines, lone list marks…), the pace of the flow and its cluster-safe cuts, streaming that rewrites
  only its own last block, the 240-message window moving without a rebuild, Ask Again's question, the Log's tags and
  reminder rules, keys kept only as masks, the terminal's prompts and verbatim output, links limited to http(s).
- Without a mouse (same harness): Tabs and Space flip a switch on Me; Tabs and Enter answer the new-chat sheet, but not in its
  first 400 ms. Checked to fail with the keyboard support switched off (review UIA-R1).
- On a real window (`src/screens/chat/harness.rs`, an ignored test run under Xvfb): pictures of every screen and a
  frame-time run while a long, bursty reply streams; it also asserts no frame is drawn with nothing moving (less
  motion on) or while hidden.

## Measurements

`docs/rewrite/ui-a/frames.json`: a 1,900-character bursty reply streaming into the chat, 1180×820, 22 December 2026.
**Debug build, Skia's CPU renderer, Xvfb, on a shared 2-core machine**, so an upper bound,
not what a laptop with a GPU will show:

| While streaming (about 6 s) | Quieter machine (`frames.json`) | Busy (load 8–10), three runs |
|---|---|---|
| Frames drawn | 323 (53 a second) | 262 / 205 / 112 |
| Time to draw: median / 95 % / longest | **8.4 / 11.9 / 17.3 ms** | 18 / 28 / 39 to 50 / 91 / 112 ms |
| Frames over 16.7 ms | **2 of 323** | most |
| Gap between frames: median / 95 % / longest | 16.2 / 50 / 66 ms | 20 / 61 / 69 to 60 / 94 / 113 ms |
| Process CPU per frame | 8 ms | 10–14 ms |
| **Nothing moving (less motion on), 3 s** | **0 frames** | 0 frames |
| **Hidden, 3 s** | **0 frames** | 0 frames |

On a machine that isn't overloaded, drawing keeps inside a 60 Hz frame even in a debug build on the CPU. The longer gaps
are mostly the reply itself pausing (150–400 ms stalls are part of the test), when only the orb moves, 15 times a second.
Not measured: a release build, a GPU, and the user's laptop.

CI's numbers for the whole classic window with these screens (release build, no graphics chip, run 51018140956, which
passes on both systems): Windows 36 MB RAM, 1.4 % CPU shown, 0 % hidden, first frame 131 ms; Linux 32 MB, 0.4 %, 0 %,
57 ms. (Targets: under 80 MB, 0 % hidden, under 300 ms.)

Frames are counted from the window's redraw events. Slint's rendering notifier never fires on Skia's CPU surface: a
first version used it, recorded no frames at all and so "passed" the zero-frame checks. The harness now fails if it
records fewer than 100 frames while streaming.

Pictures: `docs/rewrite/ui-a/compare-*.webp` (Electron left, native right) and one per other state. Differences left:
Electron's card shadows are deeper and its Medium text looks lighter on dark (both the shell's: request 7); emoji draw in
one colour on this machine (Slint's Linux font fallback, ARCHITECTURE §4.3; check on Windows); the head is a clean
edge where Electron blurs what scrolls behind it; sheets have a solid ground where Electron blurs.

## Decisions (dated)

- 2026-12-21: replies are cut into md.js's blocks in Rust and each block is its own Slint component; the inline part
  (bold, italics, code, links) is `StyledText` from Markdown. `StyledText` has no headings, quotes, tables or code
  blocks, and a whole reply as one `StyledText` would be re-laid out on every streamed character.
- 2026-12-21: "Atlas Reading" fonts. `StyledText` has no line height and spaces lines by the font's own metrics, which
  for Newsreader is 1.0 em: replies would read cramped beside Electron's 1.6. The script copies Newsreader (regular,
  italic, semibold as bold) and Geist Mono with a line gap that makes 1.6 em (1.55 for the terminal), renamed as the
  OFL asks. ~500 KB in the binary.
- 2026-12-21: replies flow in a few characters a frame instead of in the lumps the network delivers (Electron shows
  the lumps); the flow is at most about a second behind a burst and switches off with less motion or a hidden window.
- 2026-12-21: while a reply streams, the page follows it only while you're within 260 px of the bottom (Electron forces
  the follow while busy, which pulls you back down while you read).
- 2026-12-21: the Log and Me need service methods the shell's traits don't have yet; each screen defines the
  interface it needs (`LogBook`, `MeSettings`) and talks to a stand-in through it, asked of p7 below. The rules
  (labels, what a reminder needs, the keys' masks) live in the stand-ins, not in the screens.
- 2026-12-21: links in replies open only if they're http(s) (a reply is text a model wrote).

## New concepts (for CONCEPTS.md)

- **Incremental view updates**: keep a model per message and per block, compare each message's drawn form with
  what's on screen, and write only what changed; the toolkit then re-lays out one paragraph instead of a page.
- **Smoothing a bursty stream**: show text at a pace proportional to the backlog (exponential catch-up) with a floor
  speed, from a timer that exists only while there's a backlog.
- **Font metrics as layout**: a line's height comes from the font's ascent, descent and line gap; changing the gap
  in a renamed copy changes line spacing where the toolkit offers no property for it.

## Changelog notes

- The native PC app (preview) has its Atlas, Log and Me pages and the terminal's text: replies stream smoothly with
  bold, lists, tables, code boxes and cards; the Log keeps reminders and memories; Me has the brain, voice and PC
  settings.

## Requests from R7 (to p7, the shell)

1. **Chat**: `Message` with a stable `id` and an `error: bool` (today the screen reads `source == "error"`, as the
   Electron data does); `Settings::name()` (what Atlas calls you: the hello says "Hey there" until then). An
   attachment API (`Chat::attach(path)`, a camera call) for the ask bar's + and camera buttons (they say "comes with
   the next update" for now).
2. **Log**: grow `Log` into `src/screens/log/book.rs`'s `LogBook`: entries with `id`, kind (memory / reminder),
   status, label and tone; `remember` returning an outcome ("Already remembered."); `save` (add / edit a reminder),
   `reminder(id)`, `act(id, forget | cancel | delete | now)`.
3. **Me**: a `Settings` service with `src/screens/me/settings.rs`'s `MeSettings` (brain services and keys, model,
   Don't Switch, voice settings, this PC's switches, name), and an `Event::Settings` when they change elsewhere.
4. **Link opening**: a platform `open_url` (R10's `src/platform/`) to replace the screens' small http(s)-only opener.
5. **atlas-rules**: depend on `atlas-rules` so the chat uses `atlas_rules::uishape` instead of its hand copy
   (`src/screens/chat/shape.rs`, tested on the same cases).
6. (Done by p7: `Screen::scenes()`; the Log adds two.) **Screenshot suite**: add the conversation and streaming scenes of `src/screens/chat/harness.rs` to `shots.rs` (or
   let a screen contribute scenes), so CI shows them next to the Electron reference.

7. **Look**: `Glass`'s shadow is lighter than Electron's `0 18px 50px`; Geist at weight 500 renders heavier than in
   Electron on the dark theme.
8. **UI Automation**: the shell's `Switch` and `Btn` have default actions, so another program (or Atlas's own PC
   control) can flip Me's switches. R10's rule that PC control never acts on Atlas's own window covers it; my sheets that
   delete or forget already have no default action.

9. **The gate** (p7's `src/gate.rs`). `LogBook` and `MeSettings` each have their `guarded!` block (`log/guarded.rs`,
   `me/guarded.rs`) and are wrapped once at `attach`. A refusal keeps what you typed: the ask bar and the memory box
   clear only when the words have arrived, the sheets stay open, and Me's switches show what the settings say.
   **Asked of p7:** (a) `Chat::new_chat` is marked `narrows`, but it deletes the conversation, and phase-7.md lists
   deleting under `asks`; the chat asks the gate itself before calling it. (b) The shell's `Switch` flips itself before
   anyone agrees (`LookSettings`). (c) A way for a screen's test to build a closed gate.

## Not done / Next

1. Frame times in release on an idle machine and on the laptop (the harness's module doc has the command; it needs R10's
   real gate merged, because a release build without it refuses every send).
2. Selecting text inside your own bubbles (Slint's `Text` can't be selected; a read-only `TextInput` would do).
3. The Electron Me page's Vault, Connections (MCP), Autonomy and permission cards, and the local-model finder.
4. Drag-and-drop of files onto the chat, the attachment tray.
