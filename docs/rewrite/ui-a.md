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
- On a real window (`src/screens/chat/harness.rs`, an ignored test run under Xvfb): pictures of every screen and a
  frame-time run while a long, bursty reply streams; it also asserts no frame is drawn with nothing moving (less
  motion on) or while hidden.

## Measurements

Not yet (see "Not done / Next").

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
6. **Screenshot suite**: add the conversation and streaming scenes of `src/screens/chat/harness.rs` to `shots.rs` (or
   let a screen contribute scenes), so CI shows them next to the Electron reference.

## Not done / Next

1. Run the harness in release for the frame times and commit the pictures to `docs/rewrite/ui-a/`.
2. Selecting text inside your own bubbles (Slint's `Text` can't be selected; a read-only `TextInput` would do).
3. The Electron Me page's Vault, Connections (MCP), Autonomy and permission cards, and the local-model finder.
4. Drag-and-drop of files onto the chat, the attachment tray.
