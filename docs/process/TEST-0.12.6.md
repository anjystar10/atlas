# Testing 0.12.6 on your phone and PC

For King Anjy. Twelve steps, in this order. If something looks different from "You should see", stop and tell Atlas's builders which step.

- **Practice accounts only.** Don't use a LIVE trading account for any step.
- **Never finish Erase Atlas on your real phone or PC.** It can't be undone.
- The phone app grows by about **14.7 MB** (from about 29 to 44 MB), because of the engine for the downloadable voices.

| # | Do this | You should see |
|---|---|---|
| 1 | **Make a backup, before you update.** Phone: Me → Backup → Copy Backup. Paste it into a new text file that only you can open. | "Backup copied", and a long text in your file. It holds your reminders, memories, Log and settings. It does **not** hold chats, bots or keys. |
| 2 | **Update both devices, one right after the other.** | The very bottom of Me says 0.12.6 on the phone and on the PC. |
| 3 | **If you use trading: cancel any plan that is still running.** A plan you confirmed on your phone in 0.12.5 can cover more than its sheet said, for up to a week. Phone: Me → Trading → Stop All Trading, then Turn Trading Back On. If your PC says Stopped too, turn it back on there. The app has no button for only the plan, so this **also cancels open orders and your pre-approved limits**. Open positions stay open, and so do the orders that protect a futures position. | "Trading stopped", then "Trading is back on". Ask Atlas about the account: it says there is no confirmed plan. You can make a new one now; its sheet says exactly what it covers. |
| 4 | Look around on both: reminders, memories, chats, bots, trading accounts. Then, on the phone, set a reminder for two minutes from now and lock the phone. | Everything is still there. The reminder rings on time, and it shows on the PC too. |
| 5 | Ask Atlas something out loud on each device. | The **same voice as before** answers. |
| 6 | Phone, on Wi-Fi: Me → Voices → See the Voices. Press Hear on one, then Download (about 102 MB), then Use. Ask two questions. Then press Stop Using. | The new voice answers without long gaps. The card says how long it took to make the speech; the second number should be clearly smaller than the first. After Stop Using, your usual voice is back. |
| 7 | (Needs a Groq, OpenAI or Gemini key, or the laptop's hearing from step 8. The phone's own recogniser can't take long talk or keep a recording.) Talk to Atlas for about a minute, with a few pauses. Then start again and press Cancel. | "Listening…" shows once it hears you, the whole minute is written down, and the cancelled one sends nothing. |
| 8 | PC (optional, about 7 GB to download): Me → Voice → Set Up Hearing. If it says Get Python, install Python 3.12 first. | After a while it says "Running". Say a few sentences: they are written down, with a mistake now and then. |
| 9 | **One real recording from phone to laptop and back** (needs step 8). Keep the PC awake with Atlas open. Phone: Me → Voice, with Hearing on My Laptop on. Say one sentence with a name and an amount. Then quit Atlas on the PC (right-click its icon by the clock), wait two minutes and say it again. | Before: the text under the switch starts with "Your laptop writes down what you say", and your words come back within a few seconds. After: your words still arrive, now through the cloud. |
| 10 | Ask a bot to send a test email **to yourself**. When it asks for your OK, say "yes, but not now". Then press Deny. | Nothing is sent. Atlas asks again instead of taking it as a yes. |
| 11 | With a **practice** account: ask Finance Bot to buy the smallest amount of something (its Trading must not be on Act). Then ask Atlas itself for a small practice limit order with a stop loss, and look at it in your broker's practice app. Cancel it after. **If you have a practice prop firm account (ProjectX):** ask for one small order there with a stop loss. | Finance Bot says "Trading is off for this bot. Turn it on in Bots." and places nothing. Atlas's own order shows the stop loss you asked for. The prop firm order either has its stop loss attached, or nothing is sent and Atlas tells you to turn on Auto OCO Brackets on the firm's platform (Settings, then Risk Settings). Turn it on there and try again. |
| 12 | Give two bots something that needs your OK, so two requests wait on the phone. Answer only one of them. Then look at the very bottom of Me: Erase Atlas is there. **Leave it alone.** | Two separate notifications. Answering one leaves the other waiting. |

**Not on this list, because you can't safely cause it:** a damaged file, a full phone, a device that loses its data, and a stop loss Atlas can't read. Those
are tested on made-up data only, and so is Erase Atlas.
