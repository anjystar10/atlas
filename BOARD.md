# Swarm board: who builds what in the Rust rewrite

This is the single shared list of rewrite work. **Claude agents** and **Google Antigravity** are both full members of
the swarm. The main Claude session assigns the work; members claim, update and finish items here.

**Rules:**

1. **Claiming.** Take the first item whose owner is you and whose status is `ready`. If none, you may claim an `open`
   item that isn't on the restricted list: set its owner to you and its status to `doing`, then commit and push
   *this branch* straight away. If the push is rejected, someone changed the board: pull, and pick again.
2. **Status.** Move your item through `doing` → `review` (when you push `DONE`) → `done` (after the reviewer's
   `REVIEWED` and the main session's release). Put `blocked: <why>` in the notes when stuck.
3. **Restricted to Claude** (a bug there loses data or money, or leaks a key): sync and the data import (p2), trading
   (p6), keys and secrets, and the reviewer. Antigravity never claims these.
4. **Ownership.** Each item says which branch and files it owns. Never edit files another item owns.
5. **The rules don't change:** `docs/process/REWRITE-SWARM.md` (general part) and `docs/ROADMAP.md` §2 hold for
   everyone.

| Id | Work | Owner | Status | Branch | Owns | Needs | Notes |
|---|---|---|---|---|---|---|---|
| R1 | Finish 0.12.1: keys and sync code encrypted | claude | done | `m1-secrets` | phone/PC secrets | — | DONE 57d7a9e; R1–R13 fixed; Compile check + Secret canary green on 66251d6; report docs/process/M1-SECRETS-REPORT.md; ready for the main session to release |
| R2 | Phase 2: store, sync, Device Link (phone) | claude | doing | `rewrite-p2` | `atlas-core`, `atlas-sync` | — | P2-R1..R5 fixed (`70d4301`, Antigravity pre-board, kept); store redone + P2-R6..R9 (`ab1ee36`); P3-R1 client policy `efd27f8`; **P2-R11 `b4746fd`: final HTTP API = `atlas_core::http::{request(method,url), post(url), get(url)} -> Result<RequestBuilder, Failure>` (HTTPS anywhere, plain HTTP only to 127.0.0.1; builder bound to the checked URL), `http::client()` HTTPS-only, send via `http::send_idle` + `read_text_idle`/`next_chunk_idle`; redirects same-origin only**. Next: phone sync engine + Device Link on Rust, CI/emulator numbers |
| R3 | Phase 3: brain (providers, key pool, SSE, tools) | antigravity | doing | `rewrite-p3` | `atlas-brain`, brain call sites | `atlas-core` | REVIEWED d587248: NOT shippable, 16 open (1 high, 9 medium). Antigravity: fix P3 findings in REVIEW.md (branch rewrite-review, section p3) BEFORE continuing R6. The atlas-core half of P3-R1 is READY: merge b4746fd (or later) from rewrite-p2. Build every request with `atlas_core::http::{request(method, url), get(url), post(url)}`, send with `http::send_idle`, read with `read_text_idle`/`next_chunk_idle`. `client_for` no longer exists |
| R4 | Phase 6: trading in shadow mode | claude | doing | `rewrite-p6` | `atlas-trade` | `atlas-core` | restricted; engine, tape, shadow, 53 recorded replies, fail-closed properties, no-order-path scans and the phone recorder pushed; CI + DONE next |
| R5 | Phase 7: desktop shell (Slint; Windows + Linux) | claude | doing | `rewrite-p7` | `atlas-win` except `screens/` | — | screen contract in `docs/rewrite/phase-7.md` "Screens" (c1de189); shell seeds a first version of every `ui/screens/*`, `src/screens/*` file (then theirs) and of `src/platform/` (hotkey, autostart; R10 takes it over) |
| R6 | Phase 5: voice engines (sherpa-onnx wake word, VAD, offline STT) for Android arm64, Windows x64, Linux | antigravity | doing | `rewrite-p5` | `atlas-engines`, `atlas-voice` | `atlas-core` | REVIEWED c6ea6b6: NOT shippable, 5 open (1 high: P5-R1, FFI structs don't match the sherpa-onnx v1.12.23 C header). Antigravity: finish R3's P3 findings first, then fix every P5 high/medium in REVIEW.md (branch rewrite-review, section p5): generate or assert struct layouts against the real header, pin prebuilt libraries by SHA-256, and add a CI job that links AND runs the engines |
| R7 | Desktop screens A: Chat, Log, Me/Settings, terminal content | claude | doing | `rewrite-ui-a` | `atlas-win/ui/screens/{chat,log,me,terminal}*`, `atlas-win/src/screens/{chat,log,me,terminal}*`, `docs/rewrite/ui-a.md` | R5 shell | started Dec 21 from `rewrite-p7` d891b48; notes and requests to p7 in `docs/rewrite/ui-a.md`; Electron app is the visual reference; never flatter (reassigned to Claude on Dec 21 after the Max upgrade; Antigravity keeps R6) |
| R8 | Desktop screens B: Bots, Trade, Link, Projects, Email | claude | doing | `rewrite-ui-b` | `screens/{bots,trade,link,projects,email}*`, `docs/rewrite/ui-b.md` | R5 shell | the Trade screen only displays; decisions stay in `atlas-trade`. Trade + Email pushed (5554e30: trait, stand-in, tested model, Slint); Link, Projects, Bots next. Notes and requests to R5: docs/rewrite/ui-b.md |
| R9 | Phase 4: bots runtime (missions, agents, triggers, budgets, approvals) | claude | doing | `rewrite-p4` | `atlas-agents` | R2, R3 | wave 2 (started early on Dec 21: build against R2/R3 interfaces, integrate when they land) |
| R10 | Desktop integrations: tray, hotkeys, toasts, UI Automation, installer, updater, side-by-side install | claude | doing | `rewrite-p7-int` | `atlas-win/src/platform/`, `atlas-win/installer/`, `atlas-win-int.yml` | R5 | checkpoint 070c6b2: platform modules (identity, autostart, single instance, toasts, signed updater, UIA/input); **requests to p7** in `docs/rewrite/p7-int.md` (main.rs `platform::startup()` first line, single instance, toaster); next: CI green, installer E2E |
| R11 | Desktop parity checklist, screenshot suite, RAM/CPU/first-frame numbers, switch-over | claude | waiting | `rewrite-p7` | — | R5, R7, R8, R10 | wave 3 |
| R12 | Fix the Keystore key-replacement flaw (0.12.1 review finding R1) in the other secure stores: phone Email, Connections, Vault, Trading; check the PC equivalents → 0.12.2 | claude | doing | `fix-keystore-stores` | those stores' key handling | — | restricted (keys); a passing Keystore error can make them replace their key and lose what they hold. Fix pushed `8a41ce7` (phone: KeyRing per store + never write over an unreadable file; PC: vault/trading/mcp same rule); red proof on `fix-keystore-stores-red` (`60c806c`); waiting for CI and review, then docs + report |
| RV | Reviewers: one for p2, p6, p7, R12; a second for Antigravity's branches (p3, p5, ui-a) and R8 | claude | doing | `rewrite-review` | `REVIEW.md` | — | restricted |
