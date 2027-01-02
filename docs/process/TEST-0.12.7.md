# Testing 0.12.7 on your phone and PC

For King Anjy. About twelve minutes. Only you can test this: the machines have no hand and no ears. If a step goes wrong, stop and say which one.

**If you already went through this list on a test copy, do only the steps marked ★ again on the final copies:** on each device, one press of your own (1, 9) and one spoken
question (15); on the PC, one long email (4) and one website (8); and one refused practice order, if you have a Bybit practice account (18). About five minutes.

- **0.12.7 contains all of 0.12.6,** so it goes over whichever version you have now.
- **Practice accounts only,** and never finish Erase Atlas.
- For something harmless to allow, ask a bot: "send a test email to myself".

## On the PC

| # | Do this | You should see |
|---|---|---|
| ★ 1 | Press Allow with the mouse. Ask again, and use the touchpad: once with a press, once with a tap. | It's allowed each time. |
| 2 | Ask again. Press Tab until Allow is lit, then Space. Once more with Enter. | It's allowed. |
| 3 | When Atlas asks in the chat, click the box, type `yes` and press Enter. | It's allowed. |
| ★ 4 | In the HUD, close the terminal (Esc). Then say to Atlas: "draft an email to myself with ten short lines about today, and ask me before you send it". When it asks, cut it off: press Space and say "yes". Then scroll through the whole question in the terminal and say "yes" again. | The terminal opens by itself at the question. If the whole question didn't fit, the first yes does nothing and Atlas says why. After you've read it to the end, yes works. |
| 5 | Ask again, and press **Deny** once. | It's refused at once, and nothing is sent. |
| 6 | Me → switch any setting, and pick something from a drop-down list. Then add a connection twice. In Windows' own box, press Add It once with the mouse, and once with Tab until Add It is lit, then Enter. | All of it works. |
| 7 | If you use them: the touch screen, a pen, or a second screen. | Allow works there too. |
| ★ 8 | Say to Atlas: "open httpbin.org/forms/post, type Test as the customer name, and press Submit order, but ask me first". It's a public page made for trying things out. When it asks, say no. | The question names the page and "Test", and says that nothing else on the page is shown. After your no, nothing is pressed. |

## On the phone

| # | Do this | You should see |
|---|---|---|
| ★ 9 | Tap Allow on Home. Then again in the floating panel. | It's allowed, with no PIN. |
| 10 | Tap Approve on a notification. | The question opens. Allow there works. Deny on a notification works at once. |
| 11 | When Atlas asks in the chat, type `yes` and tap Send. | It's allowed. |
| 12 | Me → Permissions: pick a freer level, then go back to yours. Do it once with a chat bubble on, if you use one, but not over the button. | It works each time, with no PIN. |
| 13 | Open Atlas in split screen or a floating window, and tap Allow there. | It's allowed, with no PIN. |
| 14 | From the phone, approve something the PC asks. Then say yes by voice. | Both count. |

## The voice, on both

| # | Do this | You should see |
|---|---|---|
| ★ 15 | Ask a question out loud, for example "what's on my list today?". Then again, and press Stop in the middle. | It starts with the first sentence, sooner than before, and the words appear as they're said. Stop silences it at once. |
| 16 | Say "remind me to drink water in ten minutes". | It says it's set only once it is, and the reminder is there. |
| 17 | Download Daniel (PC: Me → Voice → Backup Voice; phone: Me → Voices). Turn Natural Voice off, ask something, and turn it on again. | Daniel answers, not a computer voice. Then your own voice is back. |

The voice itself sounds as flat as before: that is a separate job, not part of 0.12.7.

## Trading, on both, practice account only

| # | Do this | You should see |
|---|---|---|
| ★ 18 | If you have a Bybit practice account: ask for a small order in ETHBTC. | No order is placed, and Atlas says why, or offers ETHUSDT instead. |
| 19 | Ask for a small practice order in ETHUSDT, then close it. | It goes through as before, both times, without a new question. |

**An app that dims or tints the whole phone screen stops every yes on the phone.** Atlas then says "Another app is showing something over Atlas, so nothing was allowed.
Close it, then tap again." That's right: turn the app off and tap again. Android's own dimming is fine.

**Two PIN pages are right.** One comes when you press Allow on the phone through Control Phone on the laptop. The other: if it says "Another app with accessibility access is on", an app on your phone that isn't a screen reader could draw over
Atlas. Atlas's own access doesn't cause it. Android's Settings → Accessibility shows which one it is.

**If Atlas says it "couldn't tell that this was your own hand", or asks for your PIN after your own tap, the check is refusing you.** Then this version doesn't go out,
and the step number says what to fix.
