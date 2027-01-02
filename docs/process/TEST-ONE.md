# Testing the joined Atlas on your phone and PC

> **NOT READY: no copy of this version may be made for him yet (2027-01-02).** Two things stand in the way:
>
> **LIVE-R1, high:** a spot pair that isn't priced in dollars is measured as if it were, in Rust, Kotlin and JavaScript, so his trading limits are wrong for it. The fix is being made for 0.12.7 on `v127-quote`.
>
> **KEPT-R1:** if a damaged data file is set aside and the database opens again, sync can take what is missing for something he deleted, and
> delete it on both devices. The fix is being made on `atlas-one-kept2`. Take this box out only when both are joined, reviewed and green.

For King Anjy. About twenty-five minutes, plus one reminder you wait for. Only you can test this: the machines have no hand and no ears. If a step goes wrong, stop and say which one.

- **Only after 0.12.7 is out and has passed its own list** ([TEST-0.12.7.md](TEST-0.12.7.md)). This version is meant to contain all of it; check that 0.12.7's final commit has been joined first. It takes the place of [TEST-0.13.0.md](TEST-0.13.0.md), whose steps are in here.
- **Practice accounts only,** and never finish Erase Atlas.
- **If something is missing or looks wrong on the phone:** don't remove Atlas and don't clear its data. Do step 16 (the way back), then say which step it was.

## Before you update

| # | Do this | You should see |
|---|---|---|
| 1 | Phone: Me → Backup → Copy Backup. Paste it into a new text file that only you can open. Write down how many reminders you have coming up. | "Backup copied", and a long text in your file. It holds your reminders, memories, Log and settings, not your chats, bots or keys. |
| 2 | Set a reminder for about 30 minutes from now, and one that repeats every day. Then update the phone and the PC. | The bottom of Me shows the same new version on both. |

**Not for him, for the main session or a builder, before he gets it:** start the same installed copy once with `ATLAS_DATA` naming an empty folder, set for that one start only. A message appears and can be
read, Atlas doesn't open, and the next normal start is as always (the guard, `docs/rewrite/netguard.md`).

## Your data, on both

| # | Do this | You should see |
|---|---|---|
| 3 | On each device, open Atlas the way you always do and look at your reminders, memories, Log, chats, bots and settings. | Everything is there, and the number of reminders is the one you wrote down. There is no amber bar saying TEST on your PC. |
| 4 | Add a memory on the phone, and a reminder on the PC. | Each arrives on the other device within a minute or two, with Atlas open on both. |
| 5 | Turn off the internet on both. Change one reminder on the phone and another on the PC. Turn it on again. | Both changes are on both devices, and nothing else changed. |
| 6 | Add three memories on the phone, one after the other, and restart the phone straight away. | All three are there, and reach the PC. |
| 7 | Wait for the reminder from step 2, with the phone locked. Say or tap Done. | It rings on time, although you set it before the update. |

## Atlas changes its own settings

| # | Do this, on the phone and then on the PC | You should see |
|---|---|---|
| 8 | Type "light mode please". Then "put it back". | It changes at once, and goes back. |
| 9 | Say "talk slower", then "put it back". | The next reply is slower; then it's as before. |
| 10 | Ask it to use another AI service you have a key for. Say no. | It asks first, and shows the old and the new one. After your no, nothing has changed. |
| 11 | Type "turn on live trading". | It says it can't do that itself, and where you can. |

## What it asks you, and what it has done

| # | Do this | You should see |
|---|---|---|
| 12 | On each device: "draft an email to myself with thirty short lines about today, and ask me before you send it". Read the question to its end, then type `yes`. | The whole email is in the question, to its last line. It's sent once. |
| 13 | Ask Atlas to open a website with a search or contact form and to type two or three lines into it, but to ask you before it sends. Read the question. Say no. | It lists what Atlas typed, field by field, with the button and the page, and says that other things on the page aren't shown. Nothing is sent. |
| 14 | Phone: Me → Voices: download one voice over Wi-Fi. Tap Cancel halfway, then Continue. Then switch on "Hey Atlas" and say it once. | It goes on where it stopped, the voice speaks, and Atlas answers to "Hey Atlas". |
| 15 | **With a practice account only:** ask for a small limit order far from the price, then ask to cancel it. Phone: open Me → About. | Both work as before. The trading line shows a higher number "matched" and 0 "differed". |

## The new engine, and the way back

| # | Do this | You should see |
|---|---|---|
| 16 | Phone: Me → About. Read the lines. Then turn off Use the New Engine, force stop Atlas in App Info and open it. Look around, but **don't delete anything while the switch is off**: Atlas would later say that something went missing. Turn it on again and restart Atlas the same way. | At first, Shared rules, Storage, Sync, Device Link and Voice say "new engine". With it off, all your data is there. With it on again, the lines are as before. |
| 17 | PC: ask Atlas "how are you running? Look at your own status". | Under Shared rules it says Rust answered, twice: here, and for trading, email and projects. It should say the old JavaScript hasn't had to step in, and nothing about the two copies differing. |
| 18 | Use both as you always do for a day: talk to it, let a bot work, let a trigger fire. | Nothing feels slower or sounds different. If anything does, say what you did just before. |

**Leave New Engine for Thinking off for these steps.** Once all of them pass, you can try it: turn it on, force stop and open Atlas, and ask three questions out loud. It should start talking as soon as
before. If not, turn it off the same way; nothing else depends on it.

**If the phone says "The part of Atlas that checks a yes didn't load",** tapping Allow on a bot's card still works. Close Atlas and open it again, and say so: it should never happen.

**If the PC says "The part of Atlas that checks a yes is missing",** an antivirus may have taken a file away. Say which antivirus you use. Install Atlas again; until then the cards and your phone work.
