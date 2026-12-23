# Report: R17, a yes only approves the request it was given for (for 0.12.3)

Branch `fix-self-approve`, on top of R16 ([R16-REPORT.md](R16-REPORT.md)). Reviewer findings: `REVIEW.md` on
`rewrite-review`, R16-R8 to R16-R11. Same rules kept: nothing pushed to `main` or `v08`, no release build started, the
live database untouched, no version or `CHANGELOG.json` changed.

**In one line:** an answer used to say only "yes" and which job, so a late yes approved whatever that job was asking by
then, a payment included. Now every request has its own number and a fingerprint of what was shown, and a yes counts only
if both match the request waiting at that moment, once.

**Both devices need this update.** Until both have it, a yes given on one can't approve a job on the other. Each says
"Update Atlas on both devices", the request keeps waiting, and it can be allowed on the device doing the job. A no
still works.

## 1. How it works

- **The request** gets a random number when the bot asks. With the sentence goes a **detail**: everything the sentence
  leaves out (the whole command, the whole text, the whole email with who it's to).
- **The fingerprint** is a SHA-256 hash (a short code that changes if anything in the text changes) of the sentence, the detail and the action with all its arguments.
- **A button carries both**, taken when it was drawn. `bots.approve` / `Bots.approve` refuses a yes without them.
- **Between the devices:** `task_approval` carries the sentence, detail, action hash and number. The other device works out
  the fingerprint from what it shows, and `task_decide` sends back the number and that fingerprint. The device doing the job
  compares them with the request waiting now, worked out afresh.
- **Just before it runs**, the action is checked again: same number and fingerprint, and Atlas would still describe it the
  same way (the page's button, the email draft, the project's start command). If not, it isn't done, and the bot is told.

Code: `desktop/renderer/approvalid.js` and `ApprovalId.kt`, held to the same answers by `tools/link-fixtures.json`
("approvals", written by `desktop/test/make-approval-fixtures.mjs`).

## 2. Every way to say yes

| Way | Before | Now |
|---|---|---|
| **From the other device**: PC sheet, phone notification, Me → Your Devices | Named only the job | Names the request. The question closes when it's answered elsewhere or a newer one comes |
| **Phone notifications**, also on the lock screen: Approve, Approve Whole Plan, Allow Today | Named only the job, and Android gave an old button the new request's data | Each button is tied to its own request. Offered only when the notification shows all of it (600 characters); otherwise it opens Atlas |
| **"Approve All"** (phone notification, PC bar) | Phone: the jobs listed. PC: everything waiting at the click | Exactly the requests that were listed. Never money or the always-ask kinds (unchanged) |
| **Job page and group-chat card**, both devices | The job | The request, shown whole |
| **HUD** card | The job, with the text cut at 110 characters | The request; a longer one is shown whole first |
| **HUD terminal** `/approve` | Whatever waited | Shows it whole; a second `/approve` allows exactly that |
| **Mini panel and orb** | The first bot waiting at the tap | What the panel showed; a longer one opens the job page |
| **Chat and voice yes** | The only thing waiting | §3 |
| **LIVE trades** | Held to a one-time ticket for that exact order | The same, plus all of the above |
| **Yes/no boxes** (run a command, save a file, send an email, connections, projects, trading) | Already tied to one action | The same; a project command or email draft that changed meanwhile is refused |
| **Undo** (10 seconds) and standing permissions | No yes involved | The action is checked again before it runs |
| **"Let … control this device"** | Already names its own request | Unchanged |

There are no home-screen widgets, and none of the PC's notifications has an Approve button.

## 3. A plain yes in the chat, typed or spoken (R16-R10)

It counts only if Atlas's last reply put **exactly one** request to the user, and that one still waits unchanged.
Otherwise nothing is approved, and Atlas asks again about that one alone. The same check covers a yes to more budget.

- **What counts as put:** the AI ends its reply with the request's own id, or gives its whole sentence on a line or in
  quotes. Words inside a longer sentence never count: "Pay 50" isn't found in "Pay 500 dollars". The app takes the id
  out and shows "**Waiting for your OK:** …" with the exact words and the detail.
- **When it was said counts, not when it arrives.** A spoken yes answers what had been asked when the microphone opened. On the
  phone, something said while Atlas is still working can only answer what had been asked by then, even if it's read later.
- **Allow in the phone's mini panel**, for something asked in the chat, answers only the request the panel showed.
- "Approve all" in the chat needs the user to say so ("all", "both"), and covers only what the last reply put to them.
- A yes to something else can't raise the autonomy level or a budget: the user's own message has to be about that.

**What the user will notice:** sometimes one more question, naming the thing, before a yes in the chat counts.

## 4. Evidence

| | 0.12.2's code with these tests | Now |
|---|---|---|
| `approvals.test.mjs`: the app's real link, bots, chat and AI loop, a stand-in relay, a scripted AI. Bob then the payment; the older version; the same request twice; answering from the PC; the chat; changed arguments; a saved request | 9 of 10 fail, among them "Bob, then the payment" (run locally at `3d6e21b`) | 10 of 10 |
| `ApprovalIdTest.kt`: the shared answers; Bob then the payment **with the phone doing the job**; an older laptop; saving and loading; every place that says yes, in the source | New code, so it can't run there | See CI |

`npm test`: 323 pass, 1 skipped (needs Windows). The older tests that approved without naming a request now name it.

**Not verified:** two real devices; an old and a new version talking to each other for real (the old side is played by
messages without the new fields); how the phone's notifications look. On the phone, the receiving rule is tested with
real request objects, but `Bots.approve` itself is checked by reading the source.

**CI:** the Compile check on the last code commit, `4a9cf8f`, with `journalRoundTrips` and the real-Windows tests:
[run 51012962892](https://github.com/anjystar10/atlas/actions/runs/51012962892). The PC app also starts and opens its
Bots and Me pages on Linux with no script errors.

## 5. Reviewer findings

| Finding | Answer |
|---|---|
| R16-R8 (high) | Fixed on both devices, §1 and §2 |
| R16-R9 (low): pop-up dialogs without the touch filter | Fixed: all go through `OwnScreen.show`; a test holds it |
| R16-R10 (medium) | Fixed on both, §3 |
| R16-R12 (medium): one request found inside another | Fixed on both: matched by id or whole text, and only one may have been put |
| R16-R13 (medium): a late or tapped yes on the phone | Fixed, §3 |
| R16-R14: `journalRoundTrips` red | Fixed: a request has its number from the start; one saved without a number gets the same one at every read. Passes in CI (below) |
| R16-R11 (low): a request already waiting at the update | Fixed on both: when it's loaded it gets a number and its detail, and can be allowed on the device doing the job |

## 6. Checks on his devices, with 0.12.3 on both

1. From the phone, send the laptop a job that needs an OK, such as saving a file on the Desktop. Tap **Allow** in the
   notification: it should carry on.
2. Do the same from the laptop to the phone.
3. Send another, answer it on the device doing the job, and check that the question on the other one goes away.
4. In the chat, ask what's waiting, then say "yes". It should allow only what Atlas just named.

## 7. For the changelog (0.12.3), with R16's notes

- **Update Atlas on both your phone and your PC.** Until both have 0.12.3, you can't allow a job on one from the other.
  You can still say no, and you can always allow it on the device doing the job.
- Your yes now counts only for the exact thing you were shown. Before, a yes that arrived late could approve the bot's next
  request instead, even a payment.
- Approvals now show all of it: the whole command, message or email.
- When you say "yes" in the chat, it's for what Atlas just asked you about. If that isn't clear, it asks again by name.
- If something changes between your yes and Atlas doing it, it isn't done.

**Abilities**
- "When I ask for your OK, I show you exactly what I'll do, and your yes counts only for that."
