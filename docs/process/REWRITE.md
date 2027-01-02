# Atlas rewrite — brief (read fully first)

## What the user decided (2026-12-01)
"Rewrite everything in Rust, and C++ only where C++ is obviously better. Kotlin only for platform integration, used
optimally." Clarified answers:
- Kotlin = Android glue ONLY (services, accessibility, overlay, alarms, notifications, UI). Rust core everywhere.
  Windows is pure Rust (no JVM).
- Windows UI = NATIVE Rust, GPU-rendered (e.g. Slint / wgpu-based) — no Electron, no webview. Fluid HUD + animations.
- C++ only where obviously better: existing best-in-class native engines used through bindings (e.g. llama.cpp,
  whisper.cpp, sherpa-onnx / ONNX Runtime) — not hand-written C++ for things Rust does well.
- The current app (Kotlin + Electron, v0.11.x) keeps working and shipping while the rewrite happens; the rewrite
  replaces it piece by piece (strangler pattern), never a big-bang switch that leaves the user without a working app.
- A separate debugger agent reviews every piece of new code as it lands.

## The optimization target (the user's words, verbatim intent)
Maximize: performance; resource efficiency (min RAM/CPU/storage/network); battery efficiency; responsiveness (startup,
latency, UI delay); reliability (stability, fault tolerance); concurrency (many tasks without sluggishness); autonomy
(proactive background work with minimal supervision); intelligence (reasoning, planning, memory, decisions);
capability (max useful functionality across devices/OSes); privacy & security (user owns data, local processing,
strong permission controls); synchronization (seamless phone↔PC continuity of memory, tasks, chats, agents);
extensibility (new models, tools, devices, capabilities); user experience (fluid animations, natural voice, intuitive
controls); maintainability (easy to understand, debug, optimize, expand).
Central objective: maximum capability, intelligence and autonomy with minimum resource use, latency, friction and
unnecessary complexity. Every design choice must be justified against this list; reject complexity that doesn't pay.

## What exists today (the behaviour spec)
- Repo anjystar10/atlas (public). Android app `app/` (Kotlin, ~32k lines, minSdk 33, package com.anjy.atlas) and
  Windows Electron app `desktop/` (~17k lines JS). Release 0.11.5.
- Shared rules are duplicated in Kotlin and JS and kept identical by fixtures `tools/*.json` (consent, autonomy,
  triggers, threads, sync plan, trade rules, when/date parsing, uishape, bots2, templates…). THESE FIXTURES ARE THE
  ORACLE for the Rust core: one Rust implementation must pass every case both apps pass today. One codebase instead of
  two is the biggest maintainability/reliability win of the rewrite (most past bugs were phone≠PC drift).
- Sync: Supabase RPC sync_push2/sync_pull/sync_claim, records AES-256-GCM encrypted with a key derived from the link
  code; Device Link relay (link_* tables). The Rust core MUST stay wire- and data-compatible so the user's existing
  data, links and both old/new app versions interoperate during the transition. Never change the live database
  without the main session's say-so.
- Product features to carry over (see CHANGELOG.json and docs/BOTS_V2.md): chat with a key pool across providers
  (Gemini first, OpenAI, Anthropic, Groq, OpenRouter, local), memory + Log, reminders/alarms, Hey Atlas wake word +
  mini panel + voice in/out (designed voice; Qwen3-TTS laptop engine), phone control via accessibility (background-
  first), notifications replies, email, connections/MCP, vault, attachments any type/size, standing bots v2 (missions,
  agents, sub-agents, triggers, group chats, templates, budgets, approvals), autonomy tiers, trading (Bybit V5,
  ProjectX; demo/LIVE rules), device link (phone↔PC tasks), self-awareness/changelog/updater, HUD + terminal on PC.
- Hard rules that must survive: only the user's own messages/taps grant approval; money/LIVE outside limits,
  deleting, messaging new people, security, installs always ask; background-first; never log secrets; never clone a
  real person's voice; signing key stays secret (CI decrypts signing/atlas.jks.enc with ATLAS_KEYSTORE_PASSWORD).

## Environment facts
- This sandbox has cargo/rustc, cmake, g++. No Android SDK/Gradle locally (proxy blocks Maven) — Android builds and
  emulator runs happen in GitHub Actions (free, public repo). Windows builds on windows-latest runners.
- commits go under King Anjy's own git name (`Anjy`), never `Claude`, and no message carries a `Co-Authored-By: Claude` or "Generated with Claude" line (his decision, 2027-01-02).
  Claude-Session: https://claude.ai/code/session_01Se8A23bJ8AEZUTgiteDjxM
- Never push to main or v08 (main session ships). Never dispatch build.yml/desktop.yml (they publish to the user).
- Usage is limited: work efficiently. Let CI do heavy verification. Don't re-read huge old files repeatedly — read
  what you need, rely on fixtures and docs.

## Documentation is part of every change
The user is learning engineering and will come back to understand Atlas concept by concept. Every change updates what
it touches: `docs/learn/CONCEPTS.md` (a new concept, or a new place one is used), `docs/decisions/README.md` (any real
choice between options: what, why, alternatives, cost), `docs/rewrite/PROGRESS.md` (rewrite work), and clear module
docs at the top of every new file explaining what it does and how it fits. Write for a smart learner, not an expert.

