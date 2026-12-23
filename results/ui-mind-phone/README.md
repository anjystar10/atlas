# Deep test — ui-mind-phone @ f375d7e

Run: https://github.com/anjystar10/atlas/actions/runs/51440456047

Parts: crawl-api34, crawl-api35, desktop, lint, monkey-api34, monkey-api35


---

<!-- crawl-api34/findings.md -->
# Deep test — crawl

abi: x86_64,arm64-v8a
sdk: 34
release: 14
tz: Africa/Lagos
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=33 minSdk=33 targetSdk=35
    versionName=0.12.4

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (0)

## Atlas's error lines (46, 10 kinds)
- ×10 12-23 22:38:17.756 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[MainActivity]#0) as ready
- ×10 12-23 22:38:17.757 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[MainActivity]#1) as ready
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: drawing
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.setup(MindGl.kt:170)
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.run(MindGl.kt:116)
- ×2 12-23 22:41:35.121 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[AssistActivity]#4) as ready
- ×2 12-23 22:41:35.122 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[AssistActivity]#5) as ready
- ×1 12-23 22:41:13.435 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[AlarmActivity]#0) as ready
- ×1 12-23 22:41:13.437 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[AlarmActivity]#1) as ready

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 42, 'max': 99, 'over_30': 42}

## Dropbox: {'data_app_crash': 1}

---

<!-- crawl-api35/findings.md -->
# Deep test — crawl

abi: x86_64,arm64-v8a
sdk: 35
release: 15
tz: America/New_York
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=33 minSdk=33 targetSdk=35
    versionName=0.12.4

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (0)

## Atlas's error lines (4, 4 kinds)
- ×1 12-23 16:37:40.104 [com.anjy.atlas] AtlasMind: drawing
- ×1 12-23 16:37:40.104 [com.anjy.atlas] AtlasMind: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×1 12-23 16:37:40.104 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.setup(MindGl.kt:170)
- ×1 12-23 16:37:40.104 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.run(MindGl.kt:116)

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 2, 'max': 58, 'over_30': 2}

## Dropbox: {}

---

<!-- desktop/desktop-findings.md -->
# Deep test — desktop

Sessions: nokey, gemini, openai, claude, twokeys; 182 screenshots; 11 min

Coverage: {"nokey":{"clicked":66,"typed":27,"screens":77,"overlays":15},"gemini":{"clicked":67,"typed":23,"screens":76,"overlays":16},"openai":{"clicked":0,"typed":0,"screens":12,"overlays":0},"claude":{"clicked":0,"typed":0,"screens":10,"overlays":0},"twokeys":{"clicked":0,"typed":0,"screens":7,"overlays":0}}

## main-stderr (47)
- ×13 [nokey,twokeys] [2288:1223/211904.133105:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A07020009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: start
- ×10 [nokey,twokeys] [2288:1223/211904.155590:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A020009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: start
- ×6 [gemini] [2541:1223/212158.097764:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A02000E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: destructive "Remove" on me (nokey)
- ×5 [gemini] [2541:1223/212158.074897:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0702000E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: destructive "Remove" on me (nokey)
- ×2 [nokey] [2288:1223/212004.182786:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A040CC009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: click "Remind me to call mum tomorrow at 6pm" [button.idea] on atlas (nokey)
- ×2 [gemini] [2541:1223/212520.934659:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A040CC00E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: type into What can you do on my PC? (gemini): "../../../etc/passwd"
- ×2 [openai] [2831:1223/212633.238849:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A07020004C3D0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: sheet primary "Save" (gemini)
- ×2 [claude] [2983:1223/212807.796696:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A0200084300000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: ask, then Esc while waiting (openai)
- ×1 [nokey] [2288:1223/212009.149712:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A0CC009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: click "Speak" [div#go.round.go] on atlas (nokey)
- ×1 [gemini] [2541:1223/212524.701040:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A0CC00E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: click "Talk to Atlas" [div.mind.mini] on atlas (gemini)
- ×1 [openai] [2831:1223/212633.263186:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A020004C3D0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: sheet primary "Save" (gemini)
- ×1 [openai] [2831:1223/212806.882796:WARNING:connection.cc(58)] X error received.  Request: Shm::PutImageRequest, Error: DrawableError{.sequence = 2939, .bad_value = 2097155, .minor_opcode = 3, .major_opcode = 130}
    after: ask, then Esc while waiting (openai)
- ×1 [claude] [2983:1223/212807.772010:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A070200084300000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: ask, then Esc while waiting (openai)

## console-warning (49)
- ×13 [nokey,twokeys] [GroupMarkerNotSet(crbug.com/242999)!:A07020009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: start
- ×10 [nokey,twokeys] [GroupMarkerNotSet(crbug.com/242999)!:A0A020009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: start
- ×6 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A0A02000E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: destructive "Remove" on me (nokey)
- ×5 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A0702000E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: destructive "Remove" on me (nokey)
- ×3 [gemini] The ScriptProcessorNode is deprecated. Use AudioWorkletNode instead. (https://bit.ly/audio-worklet) (voice.js:411)
    after: HUD click "Talk to Atlas (Space)" (gemini)
- ×2 [nokey] [GroupMarkerNotSet(crbug.com/242999)!:A040CC009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: click "Remind me to call mum tomorrow at 6pm" [button.idea] on atlas (nokey)
- ×2 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A040CC00E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: type into What can you do on my PC? (gemini): "../../../etc/passwd"
- ×2 [openai] [GroupMarkerNotSet(crbug.com/242999)!:A07020004C3D0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: sheet primary "Save" (gemini)
- ×2 [claude] [GroupMarkerNotSet(crbug.com/242999)!:A0A0200084300000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: ask, then Esc while waiting (openai)
- ×1 [nokey] [GroupMarkerNotSet(crbug.com/242999)!:A0A0CC009C030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: click "Speak" [div#go.round.go] on atlas (nokey)
- ×1 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A0A0CC00E41C0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: click "Talk to Atlas" [div.mind.mini] on atlas (gemini)
- ×1 [openai] [GroupMarkerNotSet(crbug.com/242999)!:A0A020004C3D0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: sheet primary "Save" (gemini)
- ×1 [claude] [GroupMarkerNotSet(crbug.com/242999)!:A070200084300000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: ask, then Esc while waiting (openai)

## note (2)
- ×2 [nokey,gemini] the HUD closed after Back to the normal window (Ctrl+Alt+H)
    after: HUD click "Back to the normal window (Ctrl+Alt+H)" (nokey)

## Replies for each stand-in answer

- **gemini:ok** → "Stub reply: all good. Привет 👋\n\nGemini\nCopy\nRemember\nAsk Again" (0099-gemini-reply-ok.png)
- **gemini:md** → "Bold, italic, code and a link.\n\nDay\tPlan\nMon\tGym 🏋️\nTue\tRead 📚\nÜnïcødé: Ἀθηνᾶ, 漢字, العربية (right to left), עברית, हिन्दी, 👍🏽👨‍👩‍👧‍👦\nA long unbroken word: SupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilis" (0100-gemini-reply-md.png)
- **gemini:long** → "This is a very long answer to check scrolling, wrapping and memory. This is a very long answer to check scrolling, wrapping and memory. This is a very long answer to check scrolling, wrapping and memory. This is a very long answer to check scrolling, wrapping and memory. This is a very long answer t" (0101-gemini-reply-long.png)
- **gemini:429** → "Gemini asked me to wait 37 s (1 of 3)\nGemini" (0102-gemini-reply-429.png)
- **gemini:500** → "Gemini is busy, trying again (3 of 3)\nGemini" (0103-gemini-reply-500.png)
- **gemini:503** → "Gemini is busy, trying again (3 of 3)\nGemini" (0104-gemini-reply-503.png)
- **gemini:400key** → "That Gemini key isn't valid. (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0105-gemini-reply-400key.png)
- **gemini:403** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0106-gemini-reply-403.png)
- **gemini:html502** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0107-gemini-reply-html502.png)
- **gemini:malformed** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0108-gemini-reply-malformed.png)
- **gemini:empty** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0109-gemini-reply-empty.png)
- **gemini:maxtokens** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0110-gemini-reply-maxtokens.png)
- **gemini:slow** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0111-gemini-reply-slow.png)
- **gemini:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0112-gemini-esc-stop.png)
- **openai:ok** → "Stub reply: all good. Привет 👋\n\nOpenAI\nCopy\nRemember\nAsk Again" (0155-openai-reply-ok.png)
- **openai:md** → "Bold, italic, code and a link.\n\nDay\tPlan\nMon\tGym 🏋️\nTue\tRead 📚\nÜnïcødé: Ἀθηνᾶ, 漢字, العربية (right to left), עברית, हिन्दी, 👍🏽👨‍👩‍👧‍👦\nA long unbroken word: SupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilis" (0156-openai-reply-md.png)
- **openai:429** → "Waiting for OpenAI's limit, 15 s (2 of 3)\nOpenAI" (0157-openai-reply-429.png)
- **openai:500** → "OpenAI is busy, trying again (3 of 3)\nOpenAI" (0158-openai-reply-500.png)
- **openai:400key** → "OpenAI turned the key down: Incorrect API key provided: [key]. You can find your API key at https://platform.openai.com/account/api-keys. (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0159-openai-reply-400key.png)
- **openai:html502** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0160-openai-reply-html502.png)
- **openai:malformed** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0161-openai-reply-malformed.png)
- **openai:empty** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0162-openai-reply-empty.png)
- **openai:maxtokens** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0163-openai-reply-maxtokens.png)
- **openai:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0164-openai-esc-stop.png)
- **claude:ok** → "Stub reply: all good. Привет 👋\n\nClaude\nCopy\nRemember\nAsk Again" (0167-claude-reply-ok.png)
- **claude:429** → "Waiting for Claude's limit, 15 s (2 of 3)\nClaude" (0168-claude-reply-429.png)
- **claude:503** → "Claude is busy, trying again (3 of 3)\nClaude" (0169-claude-reply-503.png)
- **claude:400key** → "Claude turned the key down: invalid x-api-key (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0170-claude-reply-400key.png)
- **claude:malformed** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0171-claude-reply-malformed.png)
- **claude:empty** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0172-claude-reply-empty.png)
- **claude:maxtokens** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0173-claude-reply-maxtokens.png)
- **claude:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0174-claude-esc-stop.png)
- **twokeys:429** → "Gemini asked me to wait 37 s (1 of 3)\nGemini" (0177-twokeys-reply-429.png)
- **twokeys:ok** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0180-twokeys-reply-ok.png)
- **twokeys:400key** → "That Gemini key isn't valid. (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0179-twokeys-reply-400key.png)
- **twokeys:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0181-twokeys-esc-stop.png)

## Destructive buttons

- nokey bots: "Remove From List" — not found again ()
- nokey me: "9999••••9999 In use Try Again Remove" — nothing visible happened (0075-nokey-danger-9999-9999-In-use-Try-Again-Remove.png)
- nokey me: "Remove" — asked first (0076-nokey-danger-Remove.png)
- gemini atlas: "Remove" — not found again ()
- gemini bots: "Remove From List" — not found again ()
- gemini me: "AIza••••0000 In use Try Again Remove" — not found again ()

---

<!-- desktop/eslint-findings.md -->
# ESLint (eslint:recommended + bug checks) over desktop/

Totals: no-control-regex error ×10, no-unmodified-loop-condition error ×10, no-undef error ×5, no-irregular-whitespace error ×3, no-useless-escape error ×1, no-use-before-define warning ×99, no-promise-executor-return warning ×22, no-unused-vars warning ×17

## error · no-control-regex (10)
- desktop/botbrowser.js:231 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `const t = String(s || '').replace(/[<>:"/\\|?*\x00-\x1f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/^[.\s]+|[.\s]+$/g, '').slice(0, 50).trim();`
- desktop/mail.js:211 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `const name = String(a.filename || `attachment-${index}`).replace(/[\\/:*?"<>|\x00-\x1f]+/g, '_').replace(/^\.+/, '').slice(0, 120) || 'attachment';`
- desktop/ownfolder.js:105 — Unexpected control character(s) in regular expression: \x00, \x08, \x0b, \x0c, \x0e, \x1f.
    `if (/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]|^(\xff\xfe|\xfe\xff)/.test(text)) return false;`
- desktop/projectrules.js:138 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `if (!s || s.length > 400 || escapes(s) || /[\x00-\x1f<>:"|?*]/.test(s)) return null;`
- desktop/projectrules.js:147 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `const t = String(s || '').replace(/[<>:"/\\|?*\x00-\x1f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/^[.\s]+|[.\s]+$/g, '').slice(0, 60).trim();`
- desktop/projects.js:123 — Unexpected control character(s) in regular expression: \x1b.
    `const stripAnsi = (s) => String(s).replace(/\x1b\[[0-9;?]*[ -/]*[@-~]/g, '').replace(/\r(?!\n)/g, '\n');`
- desktop/renderer/md.js:23 — Unexpected control character(s) in regular expression: \x01, \x01.
    `t = t.replace(/\u0001(\d+)\u0001/g, (_m, i) => links[+i]);`
- desktop/renderer/md.js:24 — Unexpected control character(s) in regular expression: \x00, \x00.
    `return t.replace(/\u0000(\d+)\u0000/g, (_m, i) => `<code>${codes[+i]}</code>`).replace(/\u0002(\d+)\u0002/g, (_m, i) => lits[+i]);`
- desktop/renderer/md.js:24 — Unexpected control character(s) in regular expression: \x02, \x02.
    `return t.replace(/\u0000(\d+)\u0000/g, (_m, i) => `<code>${codes[+i]}</code>`).replace(/\u0002(\d+)\u0002/g, (_m, i) => lits[+i]);`
- desktop/sheets.js:67 — Unexpected control character(s) in regular expression: \x00, \x08, \x0b, \x0c, \x0e, \x1f.
    `const x = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c])).replace(/[\u0000-\u0008\u000B\u000C\u000E-\`

## error · no-irregular-whitespace (3)
- desktop/mailtext.js:75 — Irregular whitespace not allowed.
    `s = decodeEntities(s).replace(/ /g, ' ').replace(/\r/g, '');`
- desktop/renderer/brain.js:429 — Irregular whitespace not allowed.
    `function strip(s) { return String(s).replace(/<[^>]+>/g, '').replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(`
- desktop/sheets.js:8 — Irregular whitespace not allowed.
    `const s = String(text || '').replace(/^﻿/, '');`

## error · no-undef (5)
- desktop/preload.js:8 — 'document' is not defined.
    `if (!document.body || innerWidth < 300) return;   // (not on the little orb)`
- desktop/preload.js:8 — 'innerWidth' is not defined.
    `if (!document.body || innerWidth < 300) return;   // (not on the little orb)`
- desktop/preload.js:10 — 'document' is not defined.
    `note = document.createElement('div'); note.textContent = 'Atlas is typing or clicking on this PC. Stop still works.'; note.setAttribute('role', 'status');`
- desktop/preload.js:14 — 'document' is not defined.
    `document.body.appendChild(note); clearTimeout(noteTimer); noteTimer = setTimeout(() => note.remove(), 2000);`
- desktop/preload.js:16 — 'window' is not defined.
    `const shield = require('./inputshield').filter(window, () => performance.now(), { onDrop: typingNote });`

## error · no-unmodified-loop-condition (10)
- desktop/projects.js:141 — 'active' is not modified in this loop.
    `while (running.has(dir) || active >= MAX_ACTIVE) await new Promise((r) => setTimeout(r, 300));`
- desktop/projects.js:141 — 'MAX_ACTIVE' is not modified in this loop.
    `while (running.has(dir) || active >= MAX_ACTIVE) await new Promise((r) => setTimeout(r, 300));`
- desktop/remote.js:101 — 'ready' is not modified in this loop.
    `function flush() { while (ready && proc && queue.length) proc.stdin.write(queue.shift() + '\n'); }`
- desktop/remote.js:101 — 'proc' is not modified in this loop.
    `function flush() { while (ready && proc && queue.length) proc.stdin.write(queue.shift() + '\n'); }`
- desktop/renderer/linkcore.js:121 — 'running' is not modified in this loop.
    `while (running) {`
- desktop/renderer/linkwire.js:288 — 'link' is not modified in this loop.
    `while (!s.stopped && link) {`
- desktop/renderer/linkwire.js:351 — 'ended' is not modified in this loop.
    `while (!ended && link) {`
- desktop/renderer/linkwire.js:351 — 'link' is not modified in this loop.
    `while (!ended && link) {`
- desktop/renderer/sync.js:324 — 'inflight' is not modified in this loop.
    `while (inflight) { try { await inflight; } catch {} }`
- desktop/renderer/sync.js:423 — 'blocked' is not modified in this loop.
    `while (!blocked) {`

## error · no-useless-escape (1)
- desktop/pc.js:93 — Unnecessary escape character: \[.
    `function sendKeysText(t) { return String(t).replace(/[+^%~(){}\[\]]/g, (c) => '{' + c + '}').replace(/\r?\n/g, '{ENTER}'); }`

## warning · no-promise-executor-return (22)
- desktop/atlasvoice.js:77 — Return values from promise executor functions cannot be read.
    `const run = (cmd, args, ms = 120_000) => new Promise((res) => execFile(cmd, args, { timeout: ms, windowsHide: true }, (err, out, errOut) => res({ ok: !err, out:`
- desktop/attach.js:39 — Return values from promise executor functions cannot be read.
    `const no = own.refusal(uploads()); if (no) return reject(new Error(no));`
- desktop/attach.js:42 — Return values from promise executor functions cannot be read.
    `if (total + RESERVE > free) return reject(new Error(`Not enough room on this PC for “${name}” (${(total / MB).toFixed(1)} MB).`));`
- desktop/attach.js:84 — Return values from promise executor functions cannot be read.
    `if (!e.csize) return resolve(Buffer.alloc(0));`
- desktop/attach.js:237 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, 3000));`
- desktop/botbrowser.js:15 — Return values from promise executor functions cannot be read.
    `const sleep = (ms) => new Promise((r) => setTimeout(r, ms));`
- desktop/botfiles.js:137 — Return values from promise executor functions cannot be read.
    `await Promise.race([win.webContents.executeJavaScript('document.fonts ? document.fonts.ready.then(() => 1) : 1', true).catch(() => {}), new Promise((r) => setTi`
- desktop/device.js:97 — Return values from promise executor functions cannot be read.
    `for (let i = 0; i < 20; i++) { if (await getJson('http://localhost:11434/api/version', 900)) return true; await new Promise((r) => setTimeout(r, 1000)); }`
- desktop/inputshield.js:46 — Return values from promise executor functions cannot be read.
    `whenDown: () => (holds > 0 ? new Promise((r) => quiet.push(r)) : Promise.resolve()),`
- desktop/main.js:57 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, Number(process.env.ATLAS_WAIT || 2500)));`
- desktop/pc.js:21 — Return values from promise executor functions cannot be read.
    `if (!WIN) return resolve({ code: -1, out: '', err: 'This only works on Windows.' });`
- desktop/pc.js:70 — Return values from promise executor functions cannot be read.
    `if (more) { open(); await e.shield.whenDown(); await new Promise((r2) => setTimeout(r2, OPEN_MS)); }`
- desktop/projects.js:141 — Return values from promise executor functions cannot be read.
    `while (running.has(dir) || active >= MAX_ACTIVE) await new Promise((r) => setTimeout(r, 300));`
- desktop/projects.js:320 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, 4000));`
- desktop/remote.js:104 — Return values from promise executor functions cannot be read.
    `if (!WIN) return resolve('This only works on Windows.');`
- desktop/renderer/app.js:604 — Return values from promise executor functions cannot be read.
    `if (!cancelled && !followUp) { o.querySelector('.heard').textContent = "I didn't catch that."; await new Promise((r) => setTimeout(r, 1200)); }`
- desktop/renderer/bots.js:844 — Return values from promise executor functions cannot be read.
    `idle: async () => { while (workers.size) await new Promise((r) => setTimeout(r, 5)); await saving; },`
- desktop/renderer/brain.js:677 — Return values from promise executor functions cannot be read.
    `const sleep = (ms) => new Promise((r) => setTimeout(r, ms));`
- desktop/renderer/linkcore.js:61 — Return values from promise executor functions cannot be read.
    `const sleep = deps.sleep || ((ms) => new Promise((r) => setTimeout(r, ms)));`
- desktop/renderer/linkwire.js:294 — Return values from promise executor functions cannot be read.
    `try { await link.putFrame(++s.seq, { sid, w: f.w, h: f.h, realW: f.realW, realH: f.realH, jpg: f.jpg }); } catch { await new Promise((r) => setTimeout(r, 800));`
- desktop/renderer/linkwire.js:297 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, Math.max(120, 350 - (Date.now() - t0))));   // at most about 3 frames a second`
- desktop/renderer/linkwire.js:356 — Return values from promise executor functions cannot be read.
    `} catch { await new Promise((res) => setTimeout(res, 700)); }`

## warning · no-unused-vars (17)
- desktop/remote.js:14 — 'path' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const path = require('path');`
- desktop/renderer/app.js:496 — 'videoSeconds' is defined but never used. Allowed unused vars must match /^_/u.
    `function videoSeconds(a) {`
- desktop/renderer/aware.js:44 — 'heardAt' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `let heardText = '', heardAt = 0;`
- desktop/renderer/bots.js:10 — 'planProgress' is defined but never used. Allowed unused vars must match /^_/u.
    `import { parsePlanTree, planText, planProgress, missionDefaults, allows as crewAllows, capabilityOf, narrowAccess, budgetCheck, usageToday, dayOf, agentSlice,`
- desktop/renderer/botwire.js:7 — 'MAX_TOOL_CALLS' is defined but never used. Allowed unused vars must match /^_/u.
    `import { createBots, MAX_TOOL_CALLS, MAX_WORK_MS, MAX_DEPTH, callsOf, msOf } from './bots.js';`
- desktop/renderer/botwire.js:7 — 'callsOf' is defined but never used. Allowed unused vars must match /^_/u.
    `import { createBots, MAX_TOOL_CALLS, MAX_WORK_MS, MAX_DEPTH, callsOf, msOf } from './bots.js';`
- desktop/renderer/botwire.js:7 — 'msOf' is defined but never used. Allowed unused vars must match /^_/u.
    `import { createBots, MAX_TOOL_CALLS, MAX_WORK_MS, MAX_DEPTH, callsOf, msOf } from './bots.js';`
- desktop/renderer/connui.js:10 — 'toast' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { h, esc, sheet, toast, render, settingRow } = ui;`
- desktop/renderer/hud.js:11 — 'tokenOf' is defined but never used. Allowed unused vars must match /^_/u.
    `import { FINAL as BOT_FINAL, summary as botSummary, tokenOf, CHANGED } from './bots.js';`
- desktop/renderer/linkwire.js:342 — 'frame' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `let seq = -1, ended = false, frame = null;`
- desktop/renderer/selfwire.js:141 — 'now' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const st = state(); const now = Date.now();`
- desktop/renderer/store.js:8 — 'MIN' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const MIN = 60000;`
- desktop/renderer/trade.js:138 — 'h' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { h, esc, sheet, toast, render } = ui;`
- desktop/renderer/trade.js:209 — 'h' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { h, esc, sheet, toast, render } = ui;`
- desktop/renderer/when.js:91 — 'used' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `while ((x = re.exec(rest))) { const v = +x[1], u = x[2][0]; total += u === 'h' ? v * 60 : u === 'd' ? v * 1440 : v; used += x[0]; }`
- desktop/trading.js:6 — 'BrowserWindow' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { app, safeStorage, dialog, Notification, BrowserWindow } = require('electron');`
- desktop/vault.js:10 — 'path' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const path = require('path');`

## warning · no-use-before-define (99)
- desktop/attach.js:134 — 'size' was used before it was defined.
    `return { count: all.length, lines: all.slice(0, 300).map((e) => `  ${e.name}  (${size(e.size)})`).join('\n') + (all.length > 300 ? `\n  …and ${all.length - 300}`
- desktop/inputshield.js:41 — 'limit' was used before it was defined.
    `const release = () => { if (released) return; released = true; clearTimeout(limit); setTimeout(down, drainMs); };`
- desktop/mcp.js:62 — 'clean' was used before it was defined.
    `for (const f of fields) v[f] = cfg[f] !== undefined ? clean(cfg[f]) : o.v[f] || {};`
- desktop/mcp.js:64 — 'seal' was used before it was defined.
    `return { secret: seal(v), ...(held.length ? { held } : {}) };`
- desktop/pc.js:27 — 't' was used before it was defined.
    `const finish = (r) => { if (done) return; done = true; clearTimeout(t); clearTimeout(late); resolve(r); };`
- desktop/pc.js:27 — 'late' was used before it was defined.
    `const finish = (r) => { if (done) return; done = true; clearTimeout(t); clearTimeout(late); resolve(r); };`
- desktop/remote.js:93 — 'waiting' was used before it was defined.
    `const w = waiting.shift(); if (w) w(line.startsWith('err') ? line.slice(4) : null);`
- desktop/remote.js:96 — 'waiting' was used before it was defined.
    `proc.on('exit', () => { proc = null; ready = false; for (const w of waiting.splice(0)) w('input stopped'); });`
- desktop/renderer/app.js:145 — 'local' was used before it was defined.
    `const needBrain = (at) => { if (!brain.active() && !(local.pick && (local.pick.best || local.pick.tooBig))) at.appendChild(h('<p class="muted small nobrain">To `
- desktop/renderer/app.js:145 — 'local' was used before it was defined.
    `const needBrain = (at) => { if (!brain.active() && !(local.pick && (local.pick.best || local.pick.tooBig))) at.appendChild(h('<p class="muted small nobrain">To `
- desktop/renderer/app.js:145 — 'local' was used before it was defined.
    `const needBrain = (at) => { if (!brain.active() && !(local.pick && (local.pick.best || local.pick.tooBig))) at.appendChild(h('<p class="muted small nobrain">To `
- desktop/renderer/app.js:473 — 'MAX_ITEMS' was used before it was defined.
    `if (attachments.length >= MAX_ITEMS) return toast(`Up to ${MAX_ITEMS} per message.`);`
- desktop/renderer/app.js:473 — 'MAX_ITEMS' was used before it was defined.
    `if (attachments.length >= MAX_ITEMS) return toast(`Up to ${MAX_ITEMS} per message.`);`
- desktop/renderer/app.js:1113 — 'iv' was used before it was defined.
    `const x = pref(F); if (!x) { clearInterval(iv); return; }`
- desktop/renderer/app.js:1115 — 'resume' was used before it was defined.
    `if (x.pausedAt && x.breakUntil && x.breakUntil <= now) { resume(); chime(); return; }`
- desktop/renderer/app.js:1133 — 'iv' was used before it was defined.
    `clearInterval(iv); o.remove(); host.fullscreen(false); toast(mins >= 1 ? `Session done: ${mins} min. Nice work.` : 'Session ended.'); if (tab === 'log') render(`
- desktop/renderer/autonomyui.js:38 — 'timer' was used before it was defined.
    `const done = (v) => { clearInterval(tick); clearTimeout(timer); el.remove(); resolve(v); };`
- desktop/renderer/aware.js:47 — 'answerable' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'atListen' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'told' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'atListen' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'naming' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:50 — 'atListen' was used before it was defined.
    `export function listening() { atListen = told; }`
- desktop/renderer/aware.js:50 — 'told' was used before it was defined.
    `export function listening() { atListen = told; }`
- desktop/renderer/bots.js:226 — 'job' was used before it was defined.
    `const rootOf = (j) => { let r = j, n = 0; while (r.parent && job(r.parent) && n++ < 50) r = job(r.parent); return r; };`
- desktop/renderer/bots.js:226 — 'job' was used before it was defined.
    `const rootOf = (j) => { let r = j, n = 0; while (r.parent && job(r.parent) && n++ < 50) r = job(r.parent); return r; };`
- desktop/renderer/bots.js:230 — 'job' was used before it was defined.
    `const treeSize = (j) => { const r = rootOf(j); const seen = new Set(); const walk = (x) => { for (const id of x.children || []) { const k = job(id); if (k && !s`
- desktop/renderer/bots.js:290 — 'detailFor' was used before it was defined.
    `for (const j of jobs) if (j.approval && !j.approval.req && !j.approval.decision) { j.approval.req = deps.uid(); j.approval.detail = await detailFor(j.approval).`
- desktop/renderer/botwire.js:78 — 'extras' was used before it was defined.
    `const b = extras.data.specialists.find((s) => s.id === id);`
- desktop/renderer/botwire.js:79 — 'usage' was used before it was defined.
    `const c = budgetCheck(b && b.budget, usageToday(usage.get(id), dayOf(Date.now())));`
- desktop/renderer/botwire.js:86 — 'extras' was used before it was defined.
    `const sk = skillsIndex(extras.data.skills); if (sk) out.push(sk);`
- desktop/renderer/botwire.js:87 — 'extras' was used before it was defined.
    `if ((j.depth || 0) < MAX_DEPTH) { const t = teamIndex(extras.data.specialists.filter((s) => s.id !== j.specialist)); if (t) out.push(t + '\nHand a part to one w`
- desktop/renderer/botwire.js:88 — 'extras' was used before it was defined.

… (96 more lines in desktop/eslint-findings.md)

---

<!-- lint/lint-findings.md -->
# Android lint (Correctness, Security, Performance: errors and warnings)

All categories: Accessibility/Warning 16, Correctness/Error 2, Correctness/Warning 29, Internationalization/Error 1, Internationalization/Warning 61, Performance/Warning 100, Productivity/Warning 6, Security/Warning 1, Usability/Warning 26

## Error · Correctness · WrongConstant (1): Incorrect constant
- app/src/main/java/com/anjy/atlas/DocPdf.kt:111 — Must be one of: LineBreaker.BREAK_STRATEGY_SIMPLE, LineBreaker.BREAK_STRATEGY_HIGH_QUALITY, LineBreaker.BREAK_STRATEGY_BALANCED
    `.setBreakStrategy(Layout.BREAK_STRATEGY_HIGH_QUALITY).setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NORMAL).build()`

## Error · Correctness · PermissionImpliesUnsupportedChromeOsHardware (1): Permission Implies Unsupported Chrome OS Hardware
- app/src/main/AndroidManifest.xml:31 — Permission exists without corresponding hardware `<uses-feature android:name="android.hardware.telephony" required="false">` tag
    `<uses-permission android:name="android.permission.SEND_SMS" />`

## Error · Internationalization · ByteOrderMark (1): Byte order mark inside files
- app/src/main/java/com/anjy/atlas/BotFiles.kt:135 — Found byte-order-mark in the middle of a file
    `val cf = File(dir, xf.name.removeSuffix(".xlsx") + ".csv"); OwnFiles.write(home, cf, "﻿" + BotFileRules.toCsv(book.first().second))`

## Warning · Correctness · NewerVersionAvailable (7): Newer Library Versions Available
- /home/runner/work/atlas/atlas/app/build.gradle.kts:183 — A newer version of net.java.dev.jna:jna than 5.18.1 is available: 5.19.1
    `implementation("net.java.dev.jna:jna:5.18.1@aar")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:185 — A newer version of com.sun.mail:android-mail than 1.6.7 is available: 1.6.8
    `implementation("com.sun.mail:android-mail:1.6.7")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:186 — A newer version of com.sun.mail:android-activation than 1.6.7 is available: 1.6.8
    `implementation("com.sun.mail:android-activation:1.6.7")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:189 — A newer version of org.json:json than 20240303 is available: 20261213
    `testImplementation("org.json:json:20240303")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:191 — A newer version of net.java.dev.jna:jna than 5.18.1 is available: 5.19.1
    `testImplementation("net.java.dev.jna:jna:5.18.1@jar")`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:2 — A newer version of org.jetbrains.kotlinx:kotlinx-coroutines-android than 1.10.2 is available: 1.11.0
    `coroutines = "1.10.2"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:6 — A newer version of org.jetbrains.kotlin.android than 2.3.0 is available: 2.5.0
    `kotlin = "2.3.0"`

## Warning · Correctness · GradleDependency (6): Obsolete Gradle Dependency
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:9 — A newer version of androidx.activity:activity than 1.12.2 is available: 1.13.1
    `activity = "1.12.2"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:10 — A newer version of androidx.appcompat:appcompat than 1.7.1 is available: 1.8.0
    `appcompat = "1.7.1"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:11 — A newer version of androidx.core:core-ktx than 1.17.0 is available: 1.20.0
    `core-ktx = "1.17.0"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:12 — A newer version of androidx.constraintlayout:constraintlayout than 2.2.1 is available: 2.2.2
    `constraint-layout = "2.2.1"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:13 — A newer version of androidx.datastore:datastore-preferences than 1.2.0 is available: 1.3.0
    `datastore-preferences = "1.2.0"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:16 — A newer version of com.google.android.material:material than 1.13.0 is available: 1.14.0
    `material = "1.13.0"`

## Warning · Correctness · InlinedApi (5): Using inlined constants on older versions
- app/src/main/java/com/anjy/atlas/AvatarService.kt:84 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE); true`
- app/src/main/java/com/anjy/atlas/AvatarService.kt:135 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)`
- app/src/main/java/com/anjy/atlas/AvatarService.kt:144 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `try { startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) } catch (_: Exception) {}`
- app/src/main/java/com/anjy/atlas/BotService.kt:75 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `try { startForeground(NOTIF_ID, build(this), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) }`
- app/src/main/java/com/anjy/atlas/LinkService.kt:46 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `try { startForeground(ID, b.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) }`

## Warning · Correctness · AndroidGradlePluginVersion (3): Obsolete Android Gradle Plugin Version
- /home/runner/work/atlas/atlas/gradle/wrapper/gradle-wrapper.properties:4 — A newer version of Gradle than 8.14.3 is available: 8.14.9
    `distributionUrl=https\://services.gradle.org/distributions/gradle-8.14.3-bin.zip`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:5 — A newer version of com.android.application than 8.13.2 is available: 9.5.3
    `agp = "8.13.2"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:5 — A newer version of com.android.library than 8.13.2 is available: 9.5.3
    `agp = "8.13.2"`

## Warning · Correctness · MissingPermission (2): Missing Permissions
- app/src/main/java/com/anjy/atlas/BotExtras.kt:536 — Setting Exact alarms with `setExactAndAllowWhileIdle` requires the `SCHEDULE_EXACT_ALARM` permission or power exemption from user; it is intended for applications where the user knowingly schedules actions to happen at a precise time such as alarms, clocks, calendars, etc. Check out the javadoc on t
    `if (am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)`
- app/src/main/java/com/anjy/atlas/Reminders.kt:107 — Setting Exact alarms with `setAlarmClock` requires the `SCHEDULE_EXACT_ALARM` permission or power exemption from user; it is intended for applications where the user knowingly schedules actions to happen at a precise time such as alarms, clocks, calendars, etc. Check out the javadoc on this permissi
    `am.setAlarmClock(AlarmManager.AlarmClockInfo(at, show), pi)`

## Warning · Correctness · BatteryLife (2): Battery Life Issues
- app/src/main/java/com/anjy/atlas/MainActivity.kt:2920 — Use of `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` violates the Play Store Content Policy regarding acceptable use cases, as described in https://developer.android.com/training/monitoring-device-state/doze-standby.html
    `try { startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))) }`
- app/src/main/java/com/anjy/atlas/PermissionCenter.kt:70 — Use of `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` violates the Play Store Content Policy regarding acceptable use cases, as described in https://developer.android.com/training/monitoring-device-state/doze-standby.html
    `"battery" -> Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg)`

## Warning · Correctness · OldTargetApi (1): Target SDK attribute is not targeting latest version
- /home/runner/work/atlas/atlas/app/build.gradle.kts:21 — Not targeting the latest versions of Android; compatibility modes apply. Consider testing and updating this version. Consult the `android.os.Build.VERSION_CODES` javadoc for details.
    `targetSdk = 35`

## Warning · Correctness · SwitchIntDef (1): Missing @IntDef in Switch
- app/src/main/java/com/anjy/atlas/VoiceInput.kt:105 — Don't use a constant here; expected one of: `SpeechRecognizer.ERROR_AUDIO`, `SpeechRecognizer.ERROR_CANNOT_CHECK_SUPPORT`, `SpeechRecognizer.ERROR_CANNOT_LISTEN_TO_DOWNLOAD_EVENTS`, `SpeechRecognizer.ERROR_CLIENT`, `SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS`, `SpeechRecognizer.ERROR_LANGUAGE_N
    `SpeechRecognizer.ERROR_CLIENT, 11 /* server disconnected */ -> again("Speech recognition stopped. Try again.")`

## Warning · Correctness · DiscouragedApi (1): Using discouraged APIs
- app/src/main/AndroidManifest.xml:229 — Fixed screen orientations will be ignored in most cases, starting from Android 16. Android is moving toward a model where apps are expected to adapt to various orientations, display sizes, and aspect ratios.
    `android:screenOrientation="unspecified"`

## Warning · Correctness · ChromeOsAbiSupport (1): Missing ABI Support for ChromeOS
- /home/runner/work/atlas/atlas/app/build.gradle.kts:27 — Missing x86_64 ABI support for ChromeOS
    `abiFilters += atlasAbis`

## Warning · Performance · DrawAllocation (53): Memory allocations within drawing code
- app/src/main/java/com/anjy/atlas/stoa_Depth.kt:401 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `embers.add(Ember(w * (0.08f + Random.nextFloat() * 0.38f), h * (0.75f + Random.nextFloat() * 0.25f),`
- app/src/main/java/com/anjy/atlas/stoa_FlameView.kt:669 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(cx, cy, hr, intArrayOf(`
- app/src/main/java/com/anjy/atlas/stoa_FlameView.kt:669 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(cx, cy, hr, intArrayOf(`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:81 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(0xFFD6D6DA.toInt(), 0xFF2A2A2E.toInt(), t), mix(0xFFA8A8AE.toInt(), 0xFF141416.toInt(), t), Shader.TileMo`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:81 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(0xFFD6D6DA.toInt(), 0xFF2A2A2E.toInt(), t), mix(0xFFA8A8AE.toInt(), 0xFF141416.toInt(), t), Shader.TileMo`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:83 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.strokeWidth = u; s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb((60 * (1 - t) + 14 * t).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), `
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:83 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.strokeWidth = u; s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb((60 * (1 - t) + 14 * t).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), `
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:97 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx, cy + 6 * u, kw * 0.9f, Color.argb((150 * (1 - t)).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:97 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx, cy + 6 * u, kw * 0.9f, Color.argb((150 * (1 - t)).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:107 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx - kw * 0.15f, cy - kh * 0.2f, kw * 0.8f, Color.argb(40, 255, 255, 255), Color.argb(6, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:107 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx - kw * 0.15f, cy - kh * 0.2f, kw * 0.8f, Color.argb(40, 255, 255, 255), Color.argb(6, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:110 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, intArrayOf(Color.argb(150, 255, 255, 255), Color.argb(40, 255, 255, 255), Color.argb(110, 255, 255, 255)), fl`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:110 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, intArrayOf(Color.argb(150, 255, 255, 255), Color.argb(40, 255, 255, 255), Color.argb(110, 255, 255, 255)), fl`
- app/src/main/java/com/anjy/atlas/stoa_Mascot.kt:141 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - coinR + press, 0f, cy + coinR + press, mix(Color.WHITE, face, 0.22f), face, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Mascot.kt:141 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - coinR + press, 0f, cy + coinR + press, mix(Color.WHITE, face, 0.22f), face, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:71 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(base, Color.WHITE, if (dark) 0.10f else 0.14f), base, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:71 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(base, Color.WHITE, if (dark) 0.10f else 0.14f), base, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:76 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb(if (dark) 70 else 120, 255, 255, 255), Color.argb(if (dark) 10 else 30, 0, 0, 0), Shader.TileMode.`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:76 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb(if (dark) 70 else 120, 255, 255, 255), Color.argb(if (dark) 10 else 30, 0, 0, 0), Shader.TileMode.`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:87 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - kr, 0f, cy + kr, mix(knob, Color.WHITE, 0.18f), knob, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:87 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - kr, 0f, cy + kr, mix(knob, Color.WHITE, 0.18f), knob, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:215 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val marble = LinearGradient(0f, 0f, cw, 0f, intArrayOf(shadow, ink, shadow), floatArrayOf(0f, 0.38f, 1f), Shader.TileMode.MIRROR)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:240 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `line.pathEffect = if (d == Day.OPEN) DashPathEffect(floatArrayOf(cw * 0.16f, cw * 0.16f), 0f) else null`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:240 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `line.pathEffect = if (d == Day.OPEN) DashPathEffect(floatArrayOf(cw * 0.16f, cw * 0.16f), 0f) else null`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:252 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val path = Path().apply {`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:356 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val marble = LinearGradient(0f, 0f, cw, 0f, intArrayOf(shadow, ink, shadow), floatArrayOf(0f, 0.4f, 1f), Shader.TileMode.MIRROR)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:358 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, 0f, w, 0f, intArrayOf(Color.argb(40, Color.red(ink), Color.green(ink), Color.blue(ink)), ink), floatArrayOf(0f, 0.5f), Shader.Tile`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:358 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, 0f, w, 0f, intArrayOf(Color.argb(40, Color.red(ink), Color.green(ink), Color.blue(ink)), ink), floatArrayOf(0f, 0.5f), Shader.Tile`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:370 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val ember = LinearGradient(0f, 0f, cw, 0f, intArrayOf(emberA, emberB, emberC), floatArrayOf(0f, 0.45f, 1f), Shader.TileMode.MIRROR)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:377 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(newX, 0f, newX + cw, 0f, intArrayOf(emberA, emberB, emberC), null, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:377 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(newX, 0f, newX + cw, 0f, intArrayOf(emberA, emberB, emberC), null, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:382 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(newX + cw / 2, floor, cw * 2.2f, Color.argb((120 * k.coerceAtMost(1f)).toInt(), 255, 122, 46), Color.argb(0, 255, 122, 46), Shader.Til`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:382 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(newX + cw / 2, floor, cw * 2.2f, Color.argb((120 * k.coerceAtMost(1f)).toInt(), 255, 122, 46), Color.argb(0, 255, 122, 46), Shader.Til`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:420 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `c.drawPath(Path().apply { moveTo(fx - h * 0.12f, 0f); lineTo(fx + h * 0.12f, 0f); lineTo(fx, h * 0.15f); close() }, p)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:435 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(sx, sy, sr, sun, floatArrayOf(0f, 0.3f, 0.58f, 1f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:435 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(sx, sy, sr, sun, floatArrayOf(0f, 0.3f, 0.58f, 1f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:440 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val fade = LinearGradient(0f, 0f, w, 0f, intArrayOf(0xFFFFFFFF.toInt(), 0x40FFFFFF), floatArrayOf(0.5f, 1f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:443 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, 0f, w, 0f, intArrayOf(shade, ink, shade), floatArrayOf(0f, 0.4f, 1f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:443 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, 0f, w, 0f, intArrayOf(shade, ink, shade), floatArrayOf(0f, 0.4f, 1f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:446 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `c.drawPath(Path().apply { moveTo(0f, a); lineTo(w, edge(a)); lineTo(w, edge(b)); lineTo(0f, b); close() }, p)`
- … and 13 more

## Warning · Performance · StaticFieldLeak (23): Static Field Leaks
- app/src/main/java/com/anjy/atlas/AvatarService.kt:739 — Do not place Android context classes in static fields (static reference to `AvatarService` which has field `mindFrame` pointing to `FrameLayout`); this is a memory leak
    `@Volatile private var instance: AvatarService? = null`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:34 — Do not place Android context classes in static fields (static reference to `BotBrowser` which has field `web` pointing to `WebView`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:60 — Do not place Android context classes in static fields; this is a memory leak
    `private var web: WebView? = null`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:61 — Do not place Android context classes in static fields; this is a memory leak
    `private var ctxWrap: MutableContextWrapper? = null`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:62 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/BotExtras.kt:19 — Do not place Android context classes in static fields (static reference to `BotExtras` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/BotExtras.kt:320 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/Bots.kt:28 — Do not place Android context classes in static fields (static reference to `Bots` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Bots.kt:52 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/Brain.kt:19 — Do not place Android context classes in static fields (static reference to `ModelManager` which has field `appCtx` pointing to `Context`); this is a memory leak
    `/** The local model slot. Any GGUF chat model runs here through llama.cpp, fully on the phone. */`
- app/src/main/java/com/anjy/atlas/Brain.kt:39 — Do not place Android context classes in static fields; this is a memory leak
    `@Volatile private var appCtx: Context? = null`
- app/src/main/java/com/anjy/atlas/Link.kt:17 — Do not place Android context classes in static fields (static reference to `Link` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Link.kt:44 — Do not place Android context classes in static fields; this is a memory leak
    `lateinit var app: Context; private set`
- app/src/main/java/com/anjy/atlas/Mind.kt:9 — Do not place Android context classes in static fields (static reference to `Mind` which has field `ctx` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Mind.kt:41 — Do not place Android context classes in static fields; this is a memory leak
    `private var ctx: Context? = null`
- app/src/main/java/com/anjy/atlas/ScreenGate.kt:26 — Do not place Android context classes in static fields (static reference to `ScreenGate` which has field `banner` pointing to `View`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/ScreenGate.kt:54 — Do not place Android context classes in static fields; this is a memory leak
    `private var banner: View? = null`
- app/src/main/java/com/anjy/atlas/ScreenGate.kt:124 — Do not place Android context classes in static fields; this is a memory leak
    `@Volatile private var appRef: Context? = null`
- app/src/main/java/com/anjy/atlas/Threads.kt:12 — Do not place Android context classes in static fields (static reference to `Threads` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Threads.kt:31 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/TrigRun.kt:14 — Do not place Android context classes in static fields (static reference to `TrigRun` which has field `app` pointing to `Context`); this is a memory leak
    `/**`

… (62 more lines in lint/lint-findings.md)

---

<!-- monkey-api34/findings.md -->
# Deep test — monkey

abi: x86_64,arm64-v8a
sdk: 34
release: 14
tz: Africa/Lagos
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=33 minSdk=33 targetSdk=35
    versionName=0.12.4

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (0)

## Atlas's error lines (12, 4 kinds)
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: drawing
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.setup(MindGl.kt:170)
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.run(MindGl.kt:116)

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 4, 'max': 57, 'over_30': 4}

## Dropbox: {'data_app_crash': 1}

---

<!-- monkey-api35/findings.md -->
# Deep test — monkey

abi: x86_64,arm64-v8a
sdk: 35
release: 15
tz: Europe/London
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=33 minSdk=33 targetSdk=35
    versionName=0.12.4

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (0)

## Atlas's error lines (12, 4 kinds)
- ×3 12-23 21:37:42.830 [com.anjy.atlas] AtlasMind: drawing
- ×3 12-23 21:37:42.830 [com.anjy.atlas] AtlasMind: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×3 12-23 21:37:42.830 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.setup(MindGl.kt:170)
- ×3 12-23 21:37:42.830 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.run(MindGl.kt:116)

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 3, 'max': 62, 'over_30': 3}

## Dropbox: {'data_app_crash': 1}
