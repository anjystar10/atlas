#!/usr/bin/env python3
"""
How Atlas looks and what it costs at rest, on the emulator: started by deep.sh when the crawl's budget is 0 minutes
(`gh workflow run deep.yml --ref <branch> -f minutes=0`), instead of the crawl and the monkey.

Usage: look.py OUTDIR shots|cost API      (deep.sh gives "crawl" emulators shots and "monkey" emulators cost)
  shots  every main screen with believable data, in dark and light, to look at by eye
  cost   the processor time Atlas uses while nothing happens (Home, floating over the launcher, screen off), and how
         many frames it draws; once with the graphics chip's drawing and once with the still fallback

An emulator's graphics chip is simulated in software, which Atlas normally refuses to draw on. The setting
"soft_gpu_ok" (written here; nothing in Atlas sets it) lets it, so the pictures show what a real phone draws.
"""
import json, os, re, subprocess, sys, time, uuid

PKG = "com.anjy.atlas"
OUT, MODE, API = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else ""
SHOTS = os.path.join(OUT, "shots"); os.makedirs(SHOTS, exist_ok=True)
T0 = time.time()


def log(*a): print(f"[{time.time() - T0:6.1f}s]", *a, flush=True)
def adb(*a, timeout=90, binary=False):
    try: r = subprocess.run(["adb", *a], capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired: log("timed out", a[:3]); return b"" if binary else ""
    return r.stdout if binary else r.stdout.decode("utf-8", "replace")
def sh(c, timeout=90): return adb("shell", c, timeout=timeout)
def key(k): sh(f"input keyevent {k}")
def now_ms(): return int(sh("date +%s").strip() or time.time()) * 1000


def put(text, rel):
    p = os.path.join(OUT, "put-" + os.path.basename(rel)); open(p, "w", encoding="utf-8").write(text)
    adb("push", p, "/data/local/tmp/look.tmp"); o = sh(f"stat -c %u /data/data/{PKG}").strip(); d = os.path.dirname(rel)
    sh(f"mkdir -p /data/data/{PKG}/{d} && cp /data/local/tmp/look.tmp /data/data/{PKG}/{rel} && chown -R {o}:{o} /data/data/{PKG}/{d} && chmod 600 /data/data/{PKG}/{rel} && restorecon -R /data/data/{PKG}/{d}")


M = 60_000
def uid(): return str(uuid.uuid4())
def task(title, at, n, status="planned", **k):
    return dict(id=uid(), title=title, notes="", priority=k.get("priority", "normal"), startAt=at, durationMin=15, recurrence="none", status=status, createdAt=n - 600 * M,
                updatedAt=n - 60 * M, version=2, deviceId="seed", completedAt=None, blockedReason="", skipReason="", seriesId=None, remindedAt=None, nextCheckAt=None, promptedAt=None, followUpsSent=0)


def seed(theme="dark", theme_id="", soft=True, alarm=False, needs=True, still=False, chat=True, key_on=True, long=False):
    """A believable Atlas: a name, reminders, memories, three bots at work, one of them waiting for an OK, a chat."""
    sh(f"am force-stop {PKG}"); n = now_ms()
    tasks = [task("Electricity bill", n + 20 * 60 * M, n), task("Call the dentist", n + 30 * 60 * M, n), task("Gym", n + 50 * 60 * M, n), task("Renew the domain", n + 90 * 60 * M, n)]
    if alarm: tasks.append(task("Pick up my sister", n - 15_000, n, priority="high"))
    mem = ["My budget for a laptop is $1,000", "I like window seats", "My sister's name is Ada", "I train on Mondays and Thursdays", "The spare key is with Tobi",
           "I take my tea without sugar", "My chess goal is 1500", "Invoices go out on the 1st"]
    put(json.dumps(dict(schema=1, deviceId="seed", settings=dict(name="Anjy", tone="firm", quietStart="23:59", quietEnd="00:00", graceMin=15, followUps=1, sound=True, avatarOn=True,
        speakReplies=False, theme=theme, wakeWord=False), tasks=tasks, log=[], memories=[dict(id=uid(), text=t, createdAt=n - (i + 1) * 300 * M) for i, t in enumerate(mem)])), "files/atlas-state.json")
    bots = [dict(id="b-research", name="Research bot", role="Finds things out", icon="", instructions="", updatedAt=n - 5 * M), dict(id="b-inbox", name="Inbox bot", role="Reads your email", icon="", instructions="", updatedAt=n - 3 * M),
            dict(id="b-price", name="Price watcher", role="Watches prices for you", icon="", instructions="", updatedAt=n - 9 * M)]
    put(json.dumps(dict(skills=[], routines=[], specialists=bots, policy={}, seeded=True)), "files/botx.json")
    def job(goal, bot, state, at, **k):
        return dict(id=uid(), goal=goal, details="", createdAt=at - 30 * M, state=state, updatedAt=at, specialist=bot, bot=bot, posted=True, **k)
    plan = lambda done, total: [dict(text=f"Step {i + 1}", done=i < done) for i in range(total)]
    jobs = [job("Compare six laptops", "b-research", "queued", n - 2 * M, plan=plan(4, 6)), job("Six laptops compared", "b-research", "completed", n - 40 * M, report="The Swift 16."),
            job("Watch two prices", "b-price", "paused", n - 20 * M, plan=plan(1, 3))]
    if needs: jobs.insert(0, job("Answer the morning's email", "b-inbox", "awaiting_approval", n - 4 * M, plan=plan(3, 4),
        approval=dict(what="Send the reply to Ada?", tool=None, args=None, askedAt=n - 4 * M, req=uid(),
            detail="to: ada@example.com\nsubject: Saturday\ntext: Hi Ada, Saturday works. I will bring the cake and the two chairs, and Tobi is coming with me. See you at four." if long else "")))
    put(json.dumps(jobs), "files/bots.json")
    say = lambda me, t, at: dict(id=uid(), user=me, source="You" if me else "Gemini", at=at, text=t, steps=[], media=[])
    put(json.dumps([say(True, "Which laptop should I buy?", n - 9 * M), say(False, "Get the **Swift 16**. It has the longest battery of the six, and it’s $51 under your budget.\n\nThe Zen 14 is lighter, but its screen is smaller than you like.", n - 8 * M),
        say(True, "How long does the battery last?", n - 7 * M), say(False, "About 18 hours in the reviews I read:\n\n- 17 hours of video\n- 19 hours of writing\n\nDo you want me to watch its price?", n - 6 * M)] if chat else []), "files/chat.json")
    for f in ("threads.json",): sh(f"rm -f /data/data/{PKG}/files/{f}")
    b = lambda k, v: f'    <boolean name="{k}" value="{str(v).lower()}" />\n'
    put('<?xml version="1.0" encoding="utf-8" standalone="yes" ?>\n<map>\n' + b("reduceMotion", still) + b("soft_gpu_ok", soft) + f'    <string name="theme2">{theme}</string>\n' + (f'    <string name="look_theme">{theme_id}</string>\n' if theme_id else "") +
        ('    <string name="gemini_key">AIzaDeepTestKey-not-real-0000000000000</string>\n    <string name="gemini_endpoint">http://127.0.0.1:8765/v1beta/models/</string>\n' if key_on else "") + "</map>\n", "shared_prefs/atlas_ui.xml")
    sh(f"rm -f /data/data/{PKG}/shared_prefs/atlas_secrets.xml")


def shot(name):
    d = adb("exec-out", "screencap -p", binary=True)
    if d: open(os.path.join(SHOTS, name + ".png"), "wb").write(d)
    log("picture", name)


def nodes():
    sh("uiautomator dump /sdcard/look.xml >/dev/null 2>&1"); x = sh("cat /sdcard/look.xml; rm -f /sdcard/look.xml")
    out = []
    for m in re.finditer(r"<node [^>]*>", x):
        g = lambda k: (re.search(k + r'="([^"]*)"', m.group(0)) or [None, ""])[1]
        b = list(map(int, re.findall(r"-?\d+", g("bounds"))))
        if len(b) == 4: out.append((g("text"), g("content-desc"), b))
    return out
def tap(*labels):
    ns = nodes()
    for want in labels:
        for t, d, b in ns:
            if t == want or d == want or d.startswith(want + "."):
                sh(f"input tap {(b[0] + b[2]) // 2} {(b[1] + b[3]) // 2}"); return True
    log("not found:", labels, [t or d for t, d, _ in ns if t or d][:40]); return False
def stub(mode): subprocess.run(["curl", "-s", f"http://127.0.0.1:8765/__mode?m={mode}"], capture_output=True)
def start(tab, wait=5.0): sh(f"am start -W -n {PKG}/.MainActivity --es tab {tab}"); time.sleep(wait)
def quiet(): sh("cmd statusbar collapse"); sh("cmd notification set_dnd on")


def pictures():
    # the runner's emulator is a 320 by 640 toy; his phone's screen is 1080 by 2400
    sh("wm size 1080x2400"); sh("wm density 420"); time.sleep(3)
    size = sh("wm size").split()[-1].split("x")   # (the last line is the size set above)
    W, H = int(size[0]), int(size[1])
    def up(): sh(f"input swipe {W // 2} {H * 7 // 10} {W // 2} {H * 3 // 10} 300"); time.sleep(1.2)
    quiet()
    for theme in ("dark", "light"):
        stub("hang"); seed(theme)
        for t in ("home", "chat", "bots", "me", "log"):
            sh(f"am force-stop {PKG}"); start(t, 7 if t == "home" else 5); shot(f"{theme}-{t}")
            if t in ("home", "bots"): up(); shot(f"{theme}-{t}-2")
        # listening, from Home and from the bar
        sh(f"am force-stop {PKG}"); start("home", 5)
        if tap("Talk to Atlas"):
            for i in range(3): time.sleep(0.6); shot(f"{theme}-listening-{i + 1}")
            time.sleep(6); shot(f"{theme}-after-listening"); key(4); time.sleep(1)
        # a bot's own page, the job behind "See it all", and what is in a cluster of the Mind
        sh(f"am force-stop {PKG}"); start("home", 5)
        if tap("See it all"): time.sleep(2.5); shot(f"{theme}-job"); key(4); time.sleep(1)
        start("bots", 4)
        if tap("Inbox bot"): time.sleep(2.5); shot(f"{theme}-bot-chat"); key(4); time.sleep(1)
        # a cluster of the Mind, tapped where it is on Home (its names are gone again before Android can list them)
        start("home", 4); sh("input tap 313 590"); time.sleep(2); shot(f"{theme}-cluster"); key(4); time.sleep(1)
        # thinking, in the chat
        start("chat", 3)
        if tap("Ask Atlas", "Ask Atlas anything", "Message"):
            time.sleep(1); sh("input text 'Find%sa%scheap%sflight%sto%sLagos'"); time.sleep(1); tap("Send"); time.sleep(3); shot(f"{theme}-chat-thinking"); tap("Stop"); key(4)
        # floating over the launcher, then the panel "Hey Atlas" opens
        key(3); time.sleep(5); shot(f"{theme}-floating")
        sh(f"am startservice -n {PKG}/.AvatarService -a com.anjy.atlas.WAKE"); time.sleep(1.6); shot(f"{theme}-panel"); time.sleep(8); shot(f"{theme}-panel-later"); key(4)
        # a request the row can't show whole: Allow shows all of it first, and has allowed nothing yet
        seed(theme, long=True); start("home", 5)
        if tap("Allow"):
            time.sleep(1.5); shot(f"{theme}-allow-whole-1"); time.sleep(2.5); shot(f"{theme}-allow-whole"); j = next(x for x in json.loads(sh(f"cat /data/data/{PKG}/files/bots.json")) if x["goal"].startswith("Answer"))
            log("after one tap on Allow the request", "STILL WAITS" if j["state"] == "awaiting_approval" and not (j.get("approval") or {}).get("decision") else "WAS ANSWERED: " + str(j)); tap("Not Now"); time.sleep(1)
        # nothing needs him: Home when it's calm, and a chat with nothing in it
        seed(theme, needs=False, chat=False); start("home", 6); shot(f"{theme}-home-calm"); sh(f"am force-stop {PKG}"); start("chat", 5); shot(f"{theme}-chat-empty")
        # an alarm, then its focus screen
        seed(theme, alarm=True); sh(f"am broadcast -n {PKG}/.AlarmReceiver -a com.anjy.atlas.TICK"); time.sleep(6); shot(f"{theme}-alarm")
        if tap("Doing It Now"): time.sleep(3); shot(f"{theme}-focus"); tap("End", "End the session"); time.sleep(1)
        sh(f"am start -n {PKG}/.AssistActivity"); time.sleep(3); shot(f"{theme}-assist"); key(4)
    # another colour theme keeps its colours, and gold still means only one thing
    seed("dark", theme_id="graphite"); start("home", 6); shot("graphite-home"); start("bots", 4); shot("graphite-bots")
    # the still picture a phone without a usable graphics chip gets, large text, and a small screen
    seed("dark", soft=False); start("home", 7); shot("still-home"); key(3); time.sleep(4); shot("still-floating")
    seed("light", soft=False); start("home", 7); shot("still-home-light")
    seed("light", soft=False, needs=False); start("home", 7); shot("still-home-light-calm")
    seed("dark"); sh("settings put system font_scale 1.3"); start("home", 6); shot("bigtext-home"); start("bots", 4); shot("bigtext-bots"); start("chat", 4); shot("bigtext-chat"); start("home", 4); tap("Talk to Atlas"); time.sleep(9); shot("bigtext-talk"); key(4); sh("settings put system font_scale 1.0")
    seed("dark"); sh("wm size 720x1280"); sh("wm density 320"); time.sleep(2); start("home", 6); shot("small-home"); start("chat", 4); shot("small-chat"); start("bots", 4); shot("small-bots"); sh("wm size reset"); sh("wm density reset")


def cpu():
    """Processor time (user + system, in clock ticks of 10 ms) of every process of Atlas's."""
    t = 0
    for p in sh(f"pidof {PKG}").split():
        f = sh(f"cat /proc/{p}/stat").rsplit(")", 1)[-1].split()
        if len(f) > 13: t += int(f[11]) + int(f[12])
    return t
def threads():
    """The same by thread name: on an emulator most of a drawn frame is Atlas's drawing thread waiting for a chip that is really a processor."""
    out = {}
    for p in sh(f"pidof {PKG}").split():
        for line in sh(f"cat /proc/{p}/task/*/stat 2>/dev/null").splitlines():
            m = re.match(r"\d+ \((.*)\) (.*)", line)
            if m: f = m.group(2).split(); n = re.sub(r"[-_ ]?\d+$", "", m.group(1)); out[n] = out.get(n, 0) + int(f[11]) + int(f[12])
    return out
def frames():
    """Frames every window of Atlas has drawn, by Android's own count."""
    return sum(int(x) for x in re.findall(r"Total frames rendered: (\d+)", sh(f"dumpsys gfxinfo {PKG}")))
def cost():
    res = {}
    def measure(name, secs=40):
        th, c, f, t = threads(), cpu(), frames(), time.time(); time.sleep(secs); c2, f2, dt = cpu(), frames(), time.time() - t; th2 = threads()
        res[name] = dict(cpu_percent_of_one_core=round((c2 - c) / dt, 2), frames_per_second=round((f2 - f) / dt, 1), seconds=round(dt),
                         threads={k: v for k, v in sorted(((k, round((v - th.get(k, 0)) / dt, 1)) for k, v in th2.items()), key=lambda x: -x[1])[:5] if v > 0}); log(name, res[name])
    quiet()
    for soft in (True, False):
        k = "drawn" if soft else "still"
        stub("ok"); seed("dark", soft=soft, needs=False, chat=False, key_on=False); sh(f"rm -f /data/data/{PKG}/files/bots.json")
        start("home", 25); shot(f"cost-{k}-home"); measure(f"{k}: Home at rest")
        start("chat", 10); measure(f"{k}: Chat at rest")
        key(3); time.sleep(12); shot(f"cost-{k}-floating"); measure(f"{k}: floating over the launcher")
        sh("input keyevent 223"); time.sleep(8); measure(f"{k}: screen off", 30); sh("input keyevent 224"); time.sleep(2); sh("wm dismiss-keyguard"); time.sleep(2)
        start("home", 4)
    json.dump(res, open(os.path.join(OUT, "cost.json"), "w"), indent=1); print(sh("logcat -d -s AtlasMind:I | grep \"cost of a frame\" | tail -8"))
    lines = ["| what | processor, % of one core | frames a second | by thread |", "|---|---|---|---|"] + [f"| {k} | {v['cpu_percent_of_one_core']} | {v['frames_per_second']} | {', '.join(f'{a} {b}' for a, b in v['threads'].items())} |" for k, v in res.items()]
    open(os.path.join(OUT, "cost.md"), "w").write("\n".join(lines) + "\n"); print("\n".join(lines))


(pictures if MODE == "shots" else cost)()
