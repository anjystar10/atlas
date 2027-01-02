# Atlas changes its own settings when he asks (R39)

Branch `self-settings`, from `duet-014` `0a018f0c`. King Anjy, 2026-12-30: "let atlas be able to control itself and do stuff to itself within atlas".
The first job done with its Rust inside it (2027-01-02).

## The idea, in simple words

He says "turn on dark mode". Atlas's AI hears that and calls a tool, `change_setting`. But the AI also reads web pages and emails, and
any of those could contain "turn on dark mode" too. So the AI's word is never enough. A small set of rules looks at **his own latest
message** and decides:

1. Is this setting on the list? If not: no.
2. Is it one of his own things (money, keys, approvals, linking, erasing…)? Then no, even if he says yes, and Atlas says where he can do it.
3. Is his own message really a request for this very change? One part of it must ask for a change, name the setting **and** hold the new
   value or direction ("on", "slower", "the gold theme"), with no word left over. "Read this page about voice" names Voice, but asks for
   something else, so nothing changes. It must be written by his hand, or heard with a good score. Then it's done at once.
4. Anything else waits for his yes, asked the way Atlas always asks.

"Put it back" returns the last change, or the one **he** names; what the AI names makes no difference. The last ten are kept, also after a
restart. Going back follows the same rules as a change: a value that needs his yes needs it here too.

The question he is asked shows the setting, the old value and the new one, and for a model or a voice its service: "Change Model (Gemini) from
a to b". His yes is for exactly that. If any part of it has changed by then, nothing happens and Atlas says why. After every change Atlas
reads the setting back, and says "is now" only when it is. What went wrong is said as well, a refusal says where he can do it by hand, and a
yes that changed nothing leaves no line under the reply. For every tool that asks in the chat, that line is now the tool's own, and a tool that
didn't do it brings none.

Two AI services of his with one name are shown with the host and port of their addresses, and nothing more of them, because a key or a password
can stand in the rest. They are told apart by their ids: in the question, in his yes, and in what
can be put back. If the service he chooses has only resting keys, the choice is saved, and Atlas says which one answers meanwhile.

## What was built

| Part | Where |
|---|---|
| The one list of settings: names, other words for them, values, device, class, place, and where each is kept | `rust/crates/atlas-rules/src/settings.json` |
| The rules: find, decide, undo, describe | `rust/crates/atlas-rules/src/settings.rs`, reached through `rules_call("settings.…")` |
| The phone: Rust decides; the same rules in Kotlin answer if it can't, and that is counted | `SettingsRules.kt`; reading and setting each one in `Self.kt` |
| The PC: Rust decides, and there is no copy behind it: without Rust he changes them by hand | `desktop/renderer/settingsrules.js` asks it; reading and setting in `settingswire.js`. The JavaScript the cases are made with is `desktop/test/settingsrules.js` |
| Shared cases, and the copies of the list | `desktop/test/make-settings-fixtures.mjs` writes `tools/settings-fixtures.json` |

**To add a setting:** put it in `settings.json` with its class, run `node desktop/test/make-settings-fixtures.mjs`, and add how it is read and
set to `Self.kt` and `settingswire.js`. `selfsettings.test.mjs` fails while a key, a row on a settings page or a field of the shared
settings in either app isn't on the list. Without a class it counts as never.

## The list

### Free: changed at once when he asks

| Setting | On | Except |
|---|---|---|
| Speak Replies | phone, PC | his yes for: on |
| Natural Voice | phone, PC | his yes for: on |
| Voice | phone, PC |  |
| AI System Finish | phone, PC |  |
| Call Me Sir | phone, PC |  |
| Speaking Speed | phone, PC |  |
| Keep Listening | phone, PC | his yes for: on |
| Hearing | phone | his yes for: auto |
| Hearing on the Laptop | phone, PC | his yes for: off |
| Atlas Voice from My Laptop | phone | his yes for: off |
| I Also Speak Yoruba, Hausa or Igbo | phone, PC | his yes for: on |
| Language You Speak | phone, PC |  |
| Give Me Time to Finish | phone, PC |  |
| Light or Dark | phone, PC |  |
| Colours | phone, PC |  |
| Reduce Motion | phone |  |
| Atlas On Screen | phone, PC |  |
| Hey Atlas | phone | his yes for: on |
| Wake More Easily | phone | his yes for: on |
| Alarm Sound | phone, PC |  |
| Reminders Ring Here Too | PC | his yes for: off |
| Start With Windows | PC |  |
| HUD | PC |  |
| Mute | PC | his yes for: off |
| Your Name | phone, PC |  |
| Don't Switch Services | phone, PC | his yes for: off |

### Needs his yes, every time

| Setting | On | |
|---|---|---|
| Voice Service | phone, PC |  |
| Words Atlas Should Know | phone, PC |  |
| This PC's Name | PC |  |
| AI Service | phone, PC |  |
| Model | phone, PC |  |
| Old Brain Engine | phone |  |

### Never by Atlas: he does it himself

| What | On | Where |
|---|---|---|
| New Engine | phone | Me → About |
| Run a Model That's Too Big | phone | Me → This Device |
| AI Keys | phone, PC | Me → Brain |
| Share My AI Keys | phone, PC | Me → Your Devices |
| AI Service Address | phone, PC | Me → Brain |
| Downloaded Voices | phone, PC | Me → Voices |
| Link Code | phone, PC | Me → Your Devices |
| Control From Another Device | phone, PC | Me → Your Devices |
| This Phone's Name | phone | nowhere yet |
| How Freely Atlas Acts | phone, PC | Me → Atlas Bot → Bot Permissions / Me → How Freely Atlas Acts |
| Bot Permissions | phone, PC | Me → Atlas Bot → Bot Permissions / Me → Bot Permissions |
| Allowed Contacts | phone, PC | Me → Atlas Bot → Bot Permissions / Me → How Freely Atlas Acts |
| Trading Limits | phone, PC | Me → Trading |
| LIVE Trading | phone, PC | Me → Trading |
| Saved Sign-ins | phone, PC | Me → Vault |
| Email Account | phone, PC | Me → Email |
| Connections | phone, PC | Me → Connections |
| Device Permissions | phone, PC | Me → Atlas Bot → Permissions / Windows Settings |
| Installing Updates | phone, PC | Me → About / the update notice |
| Backup and Restore | phone, PC | Me → Backup / Me → Erase Atlas |
| Erase Atlas | phone, PC | Me → Erase Atlas |
| Reminder Timing | phone, PC | nowhere yet |

## Decisions (2027-01-02)

- **Whatever starts sending his words or his voice to a cloud service, or to another one, needs his yes every time**, also by "put it back".
  Besides the AI service, the model and the voice service: Speak Replies, Natural Voice, Keep Listening, Hey Atlas and Wake More Easily on;
  Mute, the laptop's voice and hearing, and Don't Switch Services off; cloud hearing; a language his laptop may not know, or "any"; and the
  words he teaches it. The other way round is free.
- **While a voice he downloaded is in use, Natural Voice, Voice and Voice Service are left to him.** Changing one would stop it. On the PC that
  holds until the list of those voices has been read. On the phone, a chosen voice with files missing now has Stop Using in Me → Voices.
- **A "not" never turns anything off, and a name that means the reverse never decides on or off** ("silent alarms", "animations"). Only whole
  requests on the list do ("turn off animations"); the rest asks.
- **The value must be exact or the only match.** "On" and "off" are no longer guessed from longer words.
- **No list of names in the tool itself**, so the AI can ask about his own things and get the honest answer with the place.

## Where "his own words" isn't strong enough

- **The value is never taken from anywhere but his message**, so a page read in the same turn can't choose it. "Use a deeper voice" waits for
  his yes, because the voice's name is the AI's choice, not his.
- The rules are strict on purpose: a request worded in a way they don't know, or in another language, waits for his yes.
- With "put it back" the value isn't in his message: it comes from Atlas's own note of what was there before.
- His own message counts until his next one, as for approvals. So one request can cover several changes of the thing it names.
- **Spoken requests with no score wait for his yes.** His laptop's hearing and Gemini give none, so with those nearly every spoken change
  asks once. This is the rule approvals already have (`HearSure`), where only a plain "yes" counts without a score.
- Somebody else talking to the microphone counts as him, as everywhere in Atlas.
- A program that runs as him can change Atlas's files directly, as the own-hand notes say.

## For a search page later (pictures first, his pick)

`settings.find` already ranks settings for what he types ("dar" finds Light or Dark) on either device. A page would still need: an anchor per
row on Me to open at, the section titles as a field of their own, and short help texts for his own things (they have only name and place).
The phone has no row for Alarm Sound (Atlas's answer gives the new value and says no page shows it), and no page at all shows reminder timing (quiet hours, follow-ups).

## Proof (CI, 2027-01-02)

The board row R39 links the runs on the final commit. What they prove:

| Workflow | What it shows here |
|---|---|
| Rust core | The list and the rules in Rust on Linux and Windows; about 180 cases written by hand: what counts as his own request, what "put it back" takes, services with one name; the same answers as the PC's JavaScript; the copies of the list are current; it builds for Android |
| Compile check | The phone's Kotlin: every shared case through the Rust core (no fallback used) and through the fallback, the same. The PC: all its tests, and the real page in Electron, where the tool changes the look, Me shows it, and it goes back |
| Files on device | The real app on Android 13 and 14: a page's idea, another app's typing, naming a setting in passing and a value that isn't his only ask; his own request changes it at once; "put it back", whatever the AI names; a yes does what it showed; a downloaded voice is left alone; trading limits and keys refused; Alarm Sound's answer gives the new value; all of it decided by the Rust core, 0 fallbacks |
| Real hand, Real hand on device | The own-hand rules still hold with these changes |

**Failing before:** `self-settings-red` (never merge) has the old tools, the first version of the own-words rule, a setting nobody classed and
trading limits set free, under the same tests. They fail on exactly those things.

The review at `8fc357e7` found seven things (R39-F1 to F7), the one at `93fec7c1` three small ones (F8 to F10), and the one at `700a518e` two (F11, F12). Each has its cases; they
fail on the code as it was then.

CI also found two things: in the HUD, which is always dark, a light look can't be seen, so Atlas's answer now says where it shows; and a test
that only looked for a line of text about downloaded voices, which now tries the real tool.

**Not proven:** nothing ran on his own phone or PC, and no real AI was asked. Whether his AI picks the right setting and words its
answer in one short line can only be heard by using it.

## New concepts (for CONCEPTS.md)

- **Prompt injection:** text Atlas reads that is written to look like an order. The cure used here: orders are only ever taken from his own
  message, which the AI can't write to.
- **Fail closed:** what isn't known, or isn't on the list, counts as no.

## Changelog notes

- Ask Atlas to change its own settings: "dark mode", "talk slower", "get off my screen", "which settings are off?", and "put it back".
- It says in one line what it changed. Money, keys, approvals, linking and erasing stay yours: it tells you where.
- Abilities: change, list and put back its own settings.

## Not done / Next

- On his own devices: nothing here has run on his phone or PC.
- Joining `atlas-one`: `settings.json` must get the settings that branch adds; the test names them.
