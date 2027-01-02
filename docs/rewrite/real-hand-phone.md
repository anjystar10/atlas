# Only his own finger says yes (R32, the phone)

The PC's half is [real-hand.md](real-hand.md) (R31). Branch `duet-real-hand-phone`, from `fix-real-hand-phone` `b0cbbf39`, from `f3d575c9`.

## The idea, in simple words

Android lets two kinds of helper apps press things for you: one with **accessibility access** can press buttons on the screen, and one
that may **read notifications** can press the buttons on them. Atlas's Allow couldn't tell such a press from his finger. Android does
mark the difference on each touch: which screen or keyboard it came from (one a service makes comes from none), and whether
another app's window was over it. So Atlas now reads those marks before a yes counts (`RealHand.kt`).

| The press | What happens |
|---|---|
| His finger, a pen, a real keyboard | Counts at once, as before |
| The same, while an app that isn't an assistive tool has accessibility access | Asks for his fingerprint or PIN as well: such an app can draw over Atlas, and Android doesn't mark that |
| With another app's window over the button | Doesn't count; Atlas says why |
| Made by an app that says it's an assistive tool (TalkBack, Voice Access) | Android's own fingerprint or PIN page asks who is there. No app can answer that page |
| Made by any other app | Nothing in Atlas's windows takes it, and Atlas says so |
| A yes on a notification | Opens the question in Atlas (`AnswerActivity`); its Allow needs his finger |

Deny, Stop and Undo work from anywhere, on notifications too.

## What needs his finger

- **Every Allow** (`AllowTap.guard`), and the yes of every pop-up that also has a no.
- **Whatever lets Atlas, or another device, do more from now on** (`RealHand.guard`, `wider = true`): a freer level, "Let … Control This
  Phone", sharing keys, linking a device, a new connection or AI service, "Never Ask", trading accounts and limits, a sign-in that's allowed
  without asking, more budget for a bot, what a bot may do without asking or
  touch at all, what starts it by itself (a trigger, a routine, Resume, Duplicate, a new bot), and taking away a standing rule. Turning any of them down or off needs nothing.
- **A yes typed in the chat**: if another app put the words in, or pressed Send, the message still goes but approves nothing.

## What changed on 2026-12-30

1. **A message written while Atlas was busy lost whose hand wrote it.** It is read when Atlas has finished, and was then treated like
   spoken words, so it always counted as his. It now carries the answer along (`Conversation.Said.hand`).
2. **Settings that let Atlas do more weren't covered**, only single requests were. The list above is.
3. **A finger that slips a little off a button**, which Android allows, was taken for a made press, and Atlas would have asked for his PIN.
4. A pop-up's yes checked touches but not keys.
5. **An independent review** found two more: a chat bubble or screen dimmer anywhere over Atlas would have blocked every yes (now only one right
   under his finger does; one that covers the whole screen is always under it, so it still blocks every yes, and Atlas says why), and bots' own permissions, access and triggers weren't covered.
6. **A second look** found four more places without the check (Connect Email, a service's address, Link a New Device, and what starts a bot by
   itself), and that a bot's page could be older than the bot: it then saved the old copy over a newer change, and could take "more" for "the
   same". Now each choice changes one thing, on the bot as it is at that moment, and "is this more?" is asked at the press.
7. **The test on real Android found the worst one.** Android has a mark that sounds like "an accessibility service made this touch". In fact it
   is on every touch of a real finger while any service that may make gestures is on, Atlas's own control of the phone included (AOSP,
   `MotionEventInjector.onMotionEvent`). So with it on, Atlas would have asked for his PIN at every Allow, and with a stranger's service on it
   would have ignored his finger. Now the touch screen it came from decides. While a screen reader handles touches itself, none of them counts by itself.
8. The app's own tests couldn't load the check (one of Android's objects doesn't exist without a phone), and four older tests still
   looked for the words from before it.

## What is still possible

- What another app writes into the chat still reaches Atlas as a message. It approves nothing, but Atlas may do what needs no yes, such as
  adding a routine; the bot it starts still asks before anything risky.
- An app can lie and say it's an assistive tool. It then gets as far as the PIN page, not past it. It can still read Atlas's screen on Android 13.
- A keyboard app sees and writes everything typed with it. Only install one you trust.
- An app could show something misleading and get him to tap Allow with his own finger. The covered check stops only what is over the button.
- Without a screen lock there is no PIN page: then a made press never says yes.

## Checks for his own hand (an emulator has none)

On the installed test build, with something harmless waiting for an OK:

1. Tap Allow on Home. Then in the floating panel.
2. Tap Approve on a notification: the question opens, and Allow there works.
3. Type `yes` in the chat after Atlas asks, and send it.
4. Me → Permissions: choose a freer level, then go back to the one you had.
5. If the phone has a floating window or split screen he uses, tap Allow there too.

If one of them asks for the PIN, or says it couldn't tell it was his finger, don't release: say which one. OPPO's own touch features
have never been tried with this.

## Tests

`RealHandTest.kt` (the rules, and every place that says yes) runs on each push. `HandOnDevice.kt` with `tools/hand-device.sh` (workflow "Real
hand on device") runs the real app on Android 13 and 14 emulators, with another app that has each kind of access, as an ordinary app and
as an assistive tool, and a touch on the emulator's own screen that must still work.
