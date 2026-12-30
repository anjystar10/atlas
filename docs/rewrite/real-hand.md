# Only his own hand says yes (R31, the PC app)

Finding R31-R1 (high). Branch `fix-real-hand`, from `v126-release-notes` `f3d575c9`.

## The idea, in simple words

When you press Allow, your mouse tells Windows, Windows tells Atlas's window, and the page inside it hears "click".
Another program can also make the page hear "click". The page can't tell the two apart, but Windows can: for every press
it knows whether real hardware made it. So Atlas now asks Windows before a yes counts.

- `desktop/hand/hand.c` is a small piece of C inside Atlas. It notes each press on Atlas's own windows, with the source
  Windows gives. It sees no other program's keys, and saves nothing.
- `desktop/realhand.js` decides. A yes needs a press from **hardware**, at the same place (or the same key), just now,
  with nothing made up pressed within the last second. "Not known to be fake" isn't enough.
- No answer, no native part, or doubt: no yes, and a message that says what to do.

## What needs his hand

| Where | What |
|---|---|
| Any box or sheet; everything on Bots and Me | every control, unless marked `data-free`, `data-safe` or `data-stops` |
| Home, Chat, the Log, the HUD | whatever is marked `data-yes` |
| Atlas's own question boxes (open a program, add a connection, LIVE, trading back on, install) | the press must be on the very button that was answered |
| A yes typed in the chat or the HUD's terminal | sent by his hand, and all of it typed or pasted by his hand. Otherwise the message still goes, but approves nothing |
| "Control Phone" on the PC | taps and keys passed on to the phone |

A key works one of these controls only when he went there himself, by his own Tab or press (or the page put the keyboard
there). In typed text, each change is tied to the key that made it: one key, one change. (R31-R2, R31-R3)

A no, Stop, Deny and Cancel count from anywhere. `test/realhand.test.mjs` counts every place a yes is taken and fails
when a new one appears.

## What still works, and what doesn't

- As before: his linked phone, spoken yeses, Windows Hello.
- **In a typed yes, only keys and Ctrl+V count.** Text dropped in, a spelling suggestion or another app's paste menu makes it approve nothing: empty the box and type it.
- **Refused, with a message:** Windows dictation and the emoji panel in a typed yes, on-screen and touch keyboards typing a yes, remote-control programs, Remote Desktop, "Control PC"
  from the phone pressing Atlas's buttons, tools that remap a mouse button or key. He answers on the phone or by voice.
- **Screen readers:** the reader's own "press this" command is refused. Tab to the button and press Space.

## What is still possible

- A program that runs as him can still change Atlas's files or Atlas itself, or play a recorded "yes" at the microphone. This check is about presses only.
- A program could put something misleading over or around Atlas's window and get him to press Allow with his own hand.
- A driver that pretends to be a keyboard counts as hardware. Installing one needs administrator rights.

## A second layer, tried and not used

Windows can put the programs Atlas starts in a group that can't touch other programs' windows. On CI it stopped sent
messages, but not made-up mouse and keyboard input, which is the main danger. And it broke ordinary use for anything started
from a command: no icon by the clock, no bringing a window forward. It cost more than it gave, so it isn't in.

## Why a native part

Electron has no way to ask Windows this, and Windows answers only inside the program and at the moment the press is
handled, so a separate helper can't ask. The other way, a helper that watches every key on the PC, is what a
keylogger does: antivirus would be right to stop it, and it could be killed. So: 150 lines of our own C, built by
`npm ci` with Microsoft's compiler. No admin rights and nothing new in the installer but that file. `node-api-headers`
(from the Node project, pinned) is used only to build it.

## Checks for his own hand (CI has none)

On the installed test build, with something harmless waiting for an OK:

1. Allow with the mouse. Then again with the touchpad: a press and a tap.
2. Tab to Allow, then Space. Again with Enter.
3. The touch screen or a pen, if the laptop has one.
4. Type `yes` in the chat after Atlas asks.
5. Me → switch any setting. Then add a connection, and press Add It in Windows' box.
6. The same Allow on a second screen, if he uses one.
7. From the phone: approve. Then by voice.

If one of 1 to 5 says "couldn't tell that this was your own hand", don't release: tell the main session which one.

## The phone

It had a similar gap, fixed as R32: [real-hand-phone.md](real-hand-phone.md).

## His typed yes, refused by mistake (fixed 2026-12-29)

The first version of "he went there himself" also refused him. The keyboard is usually in the chat box already, put there by the page or by
Windows, so clicking it moved nothing and the click wasn't noticed. Now his own press on a box that already has the keyboard counts as going
there. That opened a new gap for a moment: any press of his, anywhere, vouched for a button a tool had just worked. So the press has to be at
that very place. `realhand.test.mjs` "both halves together" fails on each of the two older versions.

## Proof (CI, a real Windows desktop, the whole app)

`desktop/test/realhand.e2e.js`, workflow "Real hand", at 100 % and 150 %. Against the app as it was, 14 of 16 kinds of made-up press
said yes ([run](https://github.com/anjystar10/atlas/actions/runs/52620320610)). With the fix all are refused, also right
after a stood-in press of his own. The packed app is checked too: the native part is in it and runs.

## Not done / Next

- Never seen: what Windows says about his real mouse, touchpad, touch screen, pen and keyboard. CI has none, so the checks above decide.
- Not tried: two screens with different scales, a real screen reader, Remote Desktop.
- An independent test pass by a reviewer.
