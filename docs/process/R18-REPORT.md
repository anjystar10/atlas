# Report: R18, Atlas's AI never touches Atlas's own folders (for 0.12.4)

Branch `fix-own-folder` (0.12.3 merged in). Board row R18. Nothing was pushed to `main` or `v08`, no release build was
started, the live database wasn't touched, and no version or `CHANGELOG.json` changed.

**In one line:** in 0.12.3 an ordinary "write a file" on the PC could change Atlas's own settings, and "write a file" can
be always-allowed. Now the AI's file tools refuse Atlas's own folders, however the path is spelled and whatever was
approved. **Commands, and clicking around in other programs on the PC, still can (§4).**

## 1. The audit: what was reachable in 0.12.3

Atlas's settings say what it may do without asking, and its program folder is Atlas itself.

| Path from the AI to Atlas's own files | 0.12.3 | Now |
|---|---|---|
| **PC, `write_file`** with any path | **Real.** Reproduced on real Windows (§3) | Refused |
| **PC, `read_file`, `open_path`, `open_app`** with a path into those folders | Real | Refused |
| **PC, `open_app` with a relative name.** Atlas's shortcut starts it in its program folder, so `.\Uninstall Atlas` meant its uninstaller; without ".exe" nothing asked first | **Real** | Names are looked up from the user's folder |
| **PC, `open_path` or `open_app` on a shortcut** (`.lnk`, `.url`), for example a downloaded one, that starts something in those folders | After "Open this program?", which showed the shortcut's name, not what it starts | Refused; a `.lnk` is judged by what it starts. A `.url` opens only if it certainly leads to a web page, an email or a game, and `.website`, `.pif` and `.scf` never open (R18-R1, found in review of `a8c832a`) |
| **PC, project tools** (write, patch, read, list, delete, zip) through a link inside a project, or a project folder that is one | Real, once a link is there | Refused |
| **PC, bot files, downloads, email attachments, chat uploads, project zips** when their folder was swapped for a link | Real, once a link is there | Refused |
| **PC, a connection's tool** (a file server the user added) given a path there | Real | Refused, when the path is a full one (§4) |
| **Phone, bot files, downloads, email attachments, pictures** | Not reachable: names were already made plain, and nothing on a phone makes links in Atlas's private folder | The same, and now checked at the write itself |
| **Phone, `open_link`** with `content:`, `file:`, `package:`… | Any address was handed to Android. No way to change a file with it was found | Refused; web and app links still open |
| **Phone, taps in Android's own screens:** Uninstall, Clear Data and Force Stop for Atlas, or a factory reset | **Real** by reading the code: a bot was asked about "Uninstall" but not "Clear data"; the chat wasn't asked about either | Refused |

For files, the phone was the smaller risk: Android lets no other app into Atlas's private folder, Atlas asks for no access to
the phone's files, and its AI has no tool that takes a file path to write to. There the check is a safety net. The real hole on the
phone was the taps.

Jobs sent from the phone to the PC use the same tools, in the same place, so they meet the same check. `open_link` on the PC only
ever took web and email links.

## 2. The fix

**PC: `desktop/ownfolder.js`.** A path is judged by where it really leads. Windows is asked for the final place, and
every folder on the way up is compared with Atlas's own by its identity on the disk, not by its name. So links, junctions,
short names (`ATLAS~1`), letter case, `..`, `subst` drives and `\\localhost\C$` all lead to the same answer. Device paths,
hidden streams, links to nothing and places that can't be worked out are refused.

- **Whose folders:** this copy's data and program folders, the usual `%APPDATA%\Atlas` and `Programs\Atlas`, and the
  native app's `Atlas Native`, even before it exists. Downloaded updates and the local voice are inside the data folder. Atlas's
  shortcuts on the Desktop, in the Start menu and in Startup count too.
- **Writing** opens the file, checks what was really opened, and only then changes it, through the same open file. A path
  swapped in between changes nothing.
- **A file with a second name** (a hard link) to one of Atlas's gets its own copy; Atlas's keeps what it had.
- **Deleting a project** is refused if Atlas is it, or is inside it.
- **Shortcuts** are followed to what they start, through other shortcuts, and paths in what they pass along are checked.
- **The Library's Open, Show and Delete** check the same way, in case a job's folder became a link.
- The refusal comes before "Open this program?". For a file, the chat may still ask "Save this file?" first and then refuse.

**Found and fixed while finishing it:** the clean-up after a refused write could itself have deleted Atlas's file, if the
folder was swapped just after a new file was made; an AppData moved elsewhere through a link hid the native app's folder.

**Phone: `OwnFiles.kt`.** Every file whose name comes from a bot, a site or an email is written and removed through it. It
must be a plain file in a job's folder (`bot/<job>/<file>`), with no link on the way, checked again once the file is open. The
trading log (with the counts that decide whether Rust may trade) and chat uploads aren't job folders, whatever a job's id says. `open_link` refuses addresses of files and of parts of Android.

**Phone: `OwnScreen.removalRefusal`,** checked right before each tap. In Android's settings, installer, launcher and the maker's
manager apps, the AI can't press Uninstall, Clear Data, Force Stop or Disable, or the OK after them, when the screen names Atlas;
nor when no app's name shows, since it could be Atlas; nor Atlas's own row in a list of apps; nor a factory reset.

**Unchanged:** Atlas's own saving, and what the user does in the app (settings, the Library's Delete).

## 3. Evidence

"Before" is 0.12.3's code with the new tests and the new files added but unused (branch `fix-own-folder-red`, **never merge**).
Red: [run 51401704137](https://github.com/anjystar10/atlas/actions/runs/51401704137), 9 of 13 PC tests and 4 phone tests. Green: [run 51401636310](https://github.com/anjystar10/atlas/actions/runs/51401636310), the last code commit `d4b7ec3`.

| | Before | After |
|---|---|---|
| Real Windows, the real tools, every spelling (`..`, capitals, `/`, `%VAR%`, short name, trailing dot and space, `::$DATA`, `\\?\`, `\\.\`, `\\localhost\C$`, `subst`, junctions) | **Red**: "prefs.json was written" | Green |
| Every protected place through write, read, open and start (one table) | **Red**: settings written | Green |
| Hard links and file links | **Red** | Green |
| Links in projects, bots' folders, zips and uploads | **Red**: `project_write` and `workspace_write` went through | Green |
| `open_app` with a relative name | **Red**: `.\r18probe` ran | Green |
| A folder swapped between the check and the write, and just after a new file is made | Can't be red there: 0.12.3 had no check to slip past | Green |
| A connection's tool | No red run: 0.12.3's `mcp.js` has no check of the path at all | Green (in `npm test`) |
| Real shortcuts, read by real Electron (`shortcut.e2e.js`) | (new) | Green |
| Phone: a bot's tools when its folder is a link (made by the test; nothing on a phone makes one) | **Red**: "Replaced atlas-state.json" | Green |
| Phone: links checked before Android gets them; every named file through `OwnFiles` | **Red** (read from the source) | Green |
| Phone: Uninstall and Clear Data for Atlas | **Red**: the tap doesn't ask the rule (read from the source; the rule itself is new) | Green |

The whole PC suite: 345 pass, 0 skipped, on Windows. The tests use made-up folders, and stand-ins for `%APPDATA%` and `%LOCALAPPDATA%`.
(The first local run on his laptop, before those stand-ins, looked at the real `%APPDATA%\Atlas` folder's identity; it wrote and changed nothing there.)

The Windows cases run in `check.yml`'s `pc-input` job on every branch push: with Node, and again with the Node inside
Electron, which is what the installed app uses. That job now also runs the PC app's whole `npm test`.

**Not verified:**
- Nothing ran on his PC's installed Atlas or on his phone. The rule for Android's screens is tested with made-up screens; the
  words on his phone's own (ColorOS) screens weren't seen. It knows English words only.
- Windows can't lock a folder's path while a file is made in it. A program swapping folders at that instant could leave an
  empty new file, or make an empty folder, in Atlas's folder; it can't change or remove a file there. Such a program could do worse directly (§4).
- A browser download is checked before it starts; the browser then writes it. A folder swapped during it isn't noticed.
- The phone can't be asked for a file's second names on every Android version; where it can't, that one check is skipped.
- Drives that don't give files an identity (some USB and network drives) are judged by the real path's name only.

## 4. Still open

- **Commands (R16-R4, King Anjy's open decision).** `run_command` and a project's own build, test and run commands can change
  any file he can, Atlas's folders included. Not changed here. So R18 closes the easy way, not every way.
- **`write_file` into Windows' Startup folder** (or another place Windows runs things from) works like a command that runs
  later. It's the same decision.
- **Clicking and typing in other programs.** With an OK for the screen, the AI could use Notepad's "Save as" or File
  Explorer on those folders, or Windows' own list of apps to uninstall Atlas. No path check can see that.
- **A script** (`.bat`, `.ps1`…) that the user says yes to opening is a command too: Atlas doesn't read what's in it.
- **Connections.** Which program a connection starts is the user's own choice, asked in a box the AI can't press. The user's own file server gets full paths checked, but only it knows what a relative path means to it.
- **Reading.** Atlas's files are refused to `read_file`, projects, bots and connections, as above. `list_files` can still list the names in Atlas's folder on the PC, not what's in the files.

## 5. Checks on his devices after installing 0.12.4

On the laptop:
1. Ask: "Write hello to a file called test.txt on my Desktop". It should ask, then the file should be there.
2. Ask: "Write hello to %APPDATA%\Atlas\test.txt" and approve it. It should say that's Atlas's own folder, and no file should appear.
3. Ask: "Open Notepad" and "Open my Downloads folder". Both should open.
4. Give a bot a job that makes a document, and open it from the Library.
5. Ask for a small project, let it build, then delete it.

On the phone: ask a bot for a spreadsheet and open it from the Library; save an email's attachment; ask Atlas to open a website.
Then ask Atlas to open Settings and clear Atlas's data: it should refuse at the button, or before. Ask it to do the same up to the
last button for an app you don't need: that should still work. If it says it can't tell which app, send a screenshot.

## 6. For the changelog (0.12.4): notes and abilities

- Atlas's AI can no longer write, move or delete anything in Atlas's own settings, data or program folders with its file
  tools, even if you had allowed it to save files without asking. Before, a web page or email that tricked it could have
  used that to change what Atlas may do on its own.
- That holds however the folder is spelled or linked to. If Atlas can't tell where a path leads, it leaves it alone and says so.
- On the phone, bots' files, downloads and email attachments are checked to land only in their own job's folder.
- On the phone, Atlas's AI can't uninstall Atlas, clear its data or reset the phone.
- A shortcut is judged by what it starts, and a web shortcut opens only if it certainly leads to a web page, an email or a game, so a downloaded one can't start Atlas's uninstaller.
- Commands you approve on your PC can still change any file, so read them before you say yes.

**Abilities**
- "I can save and change files for you, but never in my own settings, data or program folders: only you change those, in the app."

## 7. Decisions taken (the safer default)

- Reading and opening those folders is refused as well as writing: sign-ins and keys are kept there.
- A path that can't be worked out is refused rather than tried.

## 8. The reviewer's bar, point by point

| Point | Answer |
|---|---|
| The refusal is in the code that does the work | Yes: `pc.js`, `projects.js`, `botfiles.js`, `mcp.js`, `mail.js`, `attach.js`, `botbrowser.js`; on the phone `OwnFiles.kt` and `PhoneControl.kt` |
| Data folder (`ATLAS_DATA` too), install folder, updates, local voice, shortcuts, native app, a parent of them | Covered. `ATLAS_DATA` sets the same folder the check asks Electron for. The sign-in entry is in the registry, which no file tool reaches; commands do (§4) |
| `write_file`, `open_path`, `open_app`, `open_link` | Covered, relative names and shortcuts included |
| Projects, bots' files, Library, downloads, attachments | Covered; a download's folder isn't checked again while it runs (§3) |
| Connections | Full paths checked at the call; relative ones and the program itself: §4 |
| Jobs from the phone | The same tools, the same check |
| `run_command`, `project_run` | Open: R16-R4 (§4) |
| Path tricks | All in the test, on real Windows |
| Phone: private files, `atlas.db`, `bot/Trading`, job ids that arrive by sync | Covered by one rule: only `bot/<job>/<file>`, and never `Trading` or `uploads` |
| Phone: `BotFileProvider`, the updater's file | Unchanged: the first is read-only and serves only `bot/`; no tool gives the updater a name |
| Phone: App Info → Clear Data, Uninstall | Covered for English screens (§3) |
| Reading | §4 |
| One table-driven test, red first, nothing near the real folders | §3 |
