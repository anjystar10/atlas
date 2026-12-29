# Testing 0.13.0 on your phone and PC

For King Anjy. Ten steps, in this order. **Only after 0.12.6 is out and works on both your devices.**

- **Practice accounts only.** Don't use a LIVE trading account for any step.
- **If something is missing or looks wrong:** don't remove Atlas and don't clear its data. Do step 10 (the way back), then tell Atlas's builders which step it was.

| # | Do this | You should see |
|---|---|---|
| 1 | **Make a backup, before you update.** Phone: Me → Backup → Copy Backup. Paste it into a new text file that only you can open. Write down how many reminders you have coming up. | "Backup copied", and a long text in your file. It holds your reminders, memories, Log and settings, not your chats, bots or keys. |
| 2 | Set a reminder for about 20 minutes from now. Then update the phone and the PC. | The bottom of Me says 0.13.0 on both. |
| 3 | Open Atlas on the phone. Look at your reminders, memories, Log, chats, bots and settings. | Everything is there. Me → About says "Storage: new engine", and the same for Sync and Device Link. |
| 4 | Lock the phone and wait for the reminder from step 2. | It rings on time, although you set it before the update. |
| 5 | **Sync both ways.** Add a memory on the phone, then a reminder on the PC. | Each one arrives on the other device within a minute or two, with Atlas open on both. |
| 6 | **Sync after being offline.** Turn off the internet on both. Change one reminder on the phone and a different one on the PC. Turn the internet on again. | Both changes are on both devices, and nothing else changed. |
| 7 | **A restart in the middle.** Add three memories on the phone, one after the other, and restart the phone straight away. Set one more reminder before you do, for ten minutes later. | All three memories are there and reach the PC. The reminder still rings. |
| 8 | Device Link: from the phone, give your PC a small job and look at its screen. | It works as before. |
| 9 | **With a practice account only:** ask Atlas for a small limit order far from the price, then ask it to cancel that order. Open Me → About. | The trading line shows a higher number "matched" and 0 "differed". If anything differed, tell Atlas's builders. The new engine only compares, so your orders weren't affected. |
| 10 | **The way back.** Me → About: turn off Use the New Engine. Force stop Atlas in the phone's App Info and open it. Look around, but **don't delete anything while the switch is off**: Atlas would later say that something went missing. Then turn the switch on again and restart Atlas the same way. | With it off, About says "old code" and all your data is there. With it on again, it says "new engine" and everything is still there. |

**After two weeks,** look at Me → About again. If the old code hasn't had to step in, it can be removed in a later version.
