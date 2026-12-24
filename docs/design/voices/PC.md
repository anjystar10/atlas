# Voices on the PC (branch `voices-pc`)

Free voices King Anjy can hear, download, choose and delete. They run on this PC, with no key, and no internet once downloaded.

## The shared list: `tools/voices.json` (both devices read it)

- `format`: 1. New fields may be added; the ones below keep their names and meaning.
- `default`: the voice preselected once it's there (George).
- `parts`: things several voices share. `platforms` says who needs the part: skip a part that doesn't name your platform.
- `voices`: `id` (also a safe folder name), `name`, `accent`, `gender`, `language`, `engine` (`kokoro` or `piper`), `about`,
  `grade` (Kokoro's own grade, null for Piper), `sampleRate`, `needs` (ids in `parts`), `files`, `licence`, `credit`.
- `files`: `path` (the name to save under), `url` (a fixed revision), `size` in bytes, `sha256`.
- `sample`: a short clip that comes with the app, in `tools/voice-samples/` (WebM/Opus, mono): `path`, `size`, `sha256`. Made with
  this engine from the voice itself, saying the same line, so he hears a voice before downloading it, with no internet.
- A Kokoro voice file is 510 x 256 little-endian float32 (one style row per phoneme count).

## Not done / Next

- Built and working in scripts: reading text aloud (`desktop/voices/say.js`), pronunciation (`g2p.js`), the engine
  (`engine.js`, `worker.js`), downloads (`shelf.js`), the manager (`index.js`), the section in Me (`renderer/voicesui.js`).
- Next: tests (`desktop/test/voices.test.mjs`), a run in the real Electron, pictures in dark and light, measurements,
  George's four WAV samples, CI.
