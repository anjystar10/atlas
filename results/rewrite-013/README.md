# Deep test — rewrite-013 @ b5a3818

Run: https://github.com/anjystar10/atlas/actions/runs/51022185996

Parts: crawl-api34, crawl-api35, desktop, lint, monkey-api34, monkey-api35


---

<!-- crawl-api34/findings.md -->
# Deep test — crawl

abi: x86_64,arm64-v8a
sdk: 34
release: 14
tz: Africa/Lagos
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=32 minSdk=33 targetSdk=35
    versionName=0.12.3

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (729)
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: StrictMode policy violation; ~duration=18 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileDispatcherImpl.size(FileDispatcherImpl.java:106)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileChannelImpl.size(FileChannelImpl.java:359)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.graphics.fonts.Font$Builder.<init>(Font.java:167)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.graphics.fonts.Font$Builder.<init>(Font.java:153)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bag.a(PG:25)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bac.a(PG:3)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat azw.b(PG:2)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bkb.a(PG:166)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat aqy.run(PG:173)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.handleCallback(Handler.java:958)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:99)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:205)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loop(Looper.java:294)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgi.run(PG:13)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgg.run(PG:604)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qig.run(PG:64)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: StrictMode policy violation; ~duration=18 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileDispatcherImpl.size(FileDispatcherImpl.java:106)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileChannelImpl.map(FileChannelImpl.java:945)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.graphics.fonts.Font$Builder.<init>(Font.java:168)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.graphics.fonts.Font$Builder.<init>(Font.java:153)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bag.a(PG:25)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bac.a(PG:3)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat azw.b(PG:2)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bkb.a(PG:166)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat aqy.run(PG:173)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.handleCallback(Handler.java:958)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:99)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:205)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loop(Looper.java:294)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgi.run(PG:13)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgg.run(PG:604)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qig.run(PG:64)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: StrictMode policy violation; ~duration=18 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileChannelImpl.map(FileChannelImpl.java:982)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.graphics.fonts.Font$Builder.<init>(Font.java:168)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.graphics.fonts.Font$Builder.<init>(Font.java:153)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bag.a(PG:25)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bac.a(PG:3)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat azw.b(PG:2)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bkb.a(PG:166)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat aqy.run(PG:173)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.handleCallback(Handler.java:958)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:99)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:205)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loop(Looper.java:294)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgi.run(PG:13)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgg.run(PG:604)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qig.run(PG:64)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: StrictMode policy violation; ~duration=16 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileDispatcherImpl.size(FileDispatcherImpl.java:106)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileChannelImpl.size(FileChannelImpl.java:359)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat ayy.c(PG:28)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bkb.a(PG:174)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat aqy.run(PG:173)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.handleCallback(Handler.java:958)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:99)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:205)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loop(Looper.java:294)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgi.run(PG:13)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgg.run(PG:604)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qig.run(PG:64)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: StrictMode policy violation; ~duration=16 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileDispatcherImpl.size(FileDispatcherImpl.java:106)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileChannelImpl.map(FileChannelImpl.java:945)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat ayy.c(PG:36)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bkb.a(PG:174)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat aqy.run(PG:173)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.handleCallback(Handler.java:958)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:99)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:205)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loop(Looper.java:294)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgi.run(PG:13)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgg.run(PG:604)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qig.run(PG:64)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: StrictMode policy violation; ~duration=16 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat sun.nio.ch.FileChannelImpl.map(FileChannelImpl.java:982)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat ayy.c(PG:36)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat bkb.a(PG:174)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat aqy.run(PG:173)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.handleCallback(Handler.java:958)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:99)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:205)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat android.os.Looper.loop(Looper.java:294)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgi.run(PG:13)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qgg.run(PG:604)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:46.717  1811  2230 D StrictMode: \tat qig.run(PG:64)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: StrictMode policy violation: android.os.strictmode.DiskReadViolation", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat android.app.SharedPreferencesImpl.awaitLoadedLocked(SharedPreferencesImpl.java:275)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat android.app.SharedPreferencesImpl.getString(SharedPreferencesImpl.java:301)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.shared.util.w.i.g(PG:2)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.shared.util.w.i.h(PG:1)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.nga.shared.v.a.o.b(PG:4)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.nga.shared.v.f.a.d.apply(Unknown Source:2)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat j$.util.Optional.map(Unknown Source:16)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.nga.shared.v.f.a.g.a(PG:2)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.staticplugins.opa.aj.c.b.p.apply(Unknown Source:2)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat j$.util.Optional.map(Unknown Source:16)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.staticplugins.opa.aj.c.b.q.b(PG:10)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.staticplugins.opa.aj.c.b.c.run(PG:17)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.libraries.gsa.k.a.h.run(PG:2)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.shared.util.c.a.cf.b(PG:1)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.apps.gsa.shared.util.c.a.ci.run(PG:1)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.common.util.concurrent.dn.run(PG:1)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.common.util.concurrent.do.run(PG:4)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.libraries.i.ae.run(PG:1)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat java.util.concurrent.ThreadPoolExecutor.runWorker(ThreadPoolExecutor.java:1145)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat java.util.concurrent.ThreadPoolExecutor$Worker.run(ThreadPoolExecutor.java:644)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.libraries.i.k.run(PG:2)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat com.google.android.libraries.i.p.run(PG:4)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 10:52:57.493  1696  2096 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- leak: {"line": "12-22 10:53:13.027  5054  5054 E ActivityThread: Service com.google.android.ims.service.JibeService has leaked IntentReceiver bsch@1686fba that was originally registered here. Are you missing a call to unregisterReceiver()?", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- leak: {"line": "12-22 10:53:13.027  5054  5054 E ActivityThread: android.app.IntentReceiverLeaked: Service com.google.android.ims.service.JibeService has leaked IntentReceiver bsch@1686fba that was originally registered here. Are you missing a call to unregisterReceiver()?", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- leak: {"line": "12-22 10:53:13.037  5054  5054 E ActivityThread: Service com.google.android.ims.service.JibeService has leaked IntentReceiver com.google.android.ims.receiver.sip.DebugOptionsReceiver@2a578e5 that was originally registered here. Are you missing a call to unregisterReceiver()?", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- leak: {"line": "12-22 10:53:13.037  5054  5054 E ActivityThread: android.app.IntentReceiverLeaked: Service com.google.android.ims.service.JibeService has leaked IntentReceiver com.google.android.ims.receiver.sip.DebugOptionsReceiver@2a578e5 that was originally registered here. Are you missing a call to unregisterReceiver()?", "after": {"scenario": "tab", "label": "atlas"}, "t": 19.9}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: StrictMode policy violation: android.os.strictmode.SqliteObjectLeakedViolation: Finalizing a Cursor that has not been deactivated or closed. database = /data/user/0/com.android.providers.contacts/databases/contacts2.db, table = raw_contacts, query = SELECT contacts_view._id AS _id, contacts_view.display_name AS display_name, contacts_view.photo_thumb_ur", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat android.os.StrictMode.onSqliteObjectLeaked(StrictMode.java:2222)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat android.database.sqlite.SQLiteCursor.finalize(SQLiteCursor.java:282)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat java.lang.Daemons$FinalizerDaemon.doFinalize(Daemons.java:339)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat java.lang.Daemons$FinalizerDaemon.processReference(Daemons.java:324)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat java.lang.Daemons$FinalizerDaemon.runInternal(Daemons.java:300)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat java.lang.Daemons$Daemon.run(Daemons.java:145)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.038  1646  1679 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: StrictMode policy violation: android.os.strictmode.LeakedClosableViolation: A resource was acquired at attached stack trace but never released. See java.io.Closeable for information on avoiding resource leaks.", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.os.StrictMode$AndroidCloseGuardReporter.report(StrictMode.java:1994)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat dalvik.system.CloseGuard.warnIfOpen(CloseGuard.java:336)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.AbstractCursor.finalize(AbstractCursor.java:531)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.sqlite.SQLiteCursor.finalize(SQLiteCursor.java:291)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat java.lang.Daemons$FinalizerDaemon.doFinalize(Daemons.java:339)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat java.lang.Daemons$FinalizerDaemon.processReference(Daemons.java:324)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat java.lang.Daemons$FinalizerDaemon.runInternal(Daemons.java:300)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat java.lang.Daemons$Daemon.run(Daemons.java:145)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat java.lang.Thread.run(Thread.java:1012)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: Caused by: java.lang.Throwable: Explicit termination method 'AbstractCursor.close' not called", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat dalvik.system.CloseGuard.openWithCallSite(CloseGuard.java:288)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat dalvik.system.CloseGuard.open(CloseGuard.java:257)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.AbstractCursor.<init>(AbstractCursor.java:227)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.AbstractWindowedCursor.<init>(AbstractWindowedCursor.java:39)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.sqlite.SQLiteCursor.<init>(SQLiteCursor.java:98)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.sqlite.SQLiteDirectCursorDriver.query(SQLiteDirectCursorDriver.java:52)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.sqlite.SQLiteDatabase.rawQueryWithFactory(SQLiteDatabase.java:1714)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.database.sqlite.SQLiteQueryBuilder.query(SQLiteQueryBuilder.java:592)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.doQuery(ContactsProvider2.java:7543)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryLocal(ContactsProvider2.java:7249)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryCorpLookupIfNecessary(ContactsProvider2.java:7728)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryLookupEnterprise(ContactsProvider2.java:7867)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryPhoneLookupEnterprise(ContactsProvider2.java:7838)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryLocal(ContactsProvider2.java:7172)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryDirectoryIfNecessary(ContactsProvider2.java:5883)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.queryInternal(ContactsProvider2.java:5728)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat com.android.providers.contacts.ContactsProvider2.query(ContactsProvider2.java:5673)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.content.ContentProvider.query(ContentProvider.java:1692)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.content.ContentProvider$Transport.query(ContentProvider.java:292)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.content.ContentProviderNative.onTransact(ContentProviderNative.java:107)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.os.Binder.execTransactInternal(Binder.java:1339)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:00:00.039  1646  1679 D StrictMode: \tat android.os.Binder.execTransact(Binder.java:1275)", "after": {"scenario": "ask", "label": "deep test tool find_contact"}, "t": 443.1}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: StrictMode policy violation; ~duration=19 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1666)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat libcore.io.BlockGuardOs.access(BlockGuardOs.java:74)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat libcore.io.ForwardingOs.access(ForwardingOs.java:128)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.app.ActivityThread$AndroidOs.access(ActivityThread.java:8054)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat java.io.UnixFileSystem.checkAccess(UnixFileSystem.java:313)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat java.io.File.exists(File.java:813)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat anyp.a(:com.google.android.gms@231818047@23.18.18 (190800-535401451):1)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat anzs.e(:com.google.android.gms@231818047@23.18.18 (190800-535401451):19)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat anzs.b(:com.google.android.gms@231818047@23.18.18 (190800-535401451):6)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat anzv.query(:com.google.android.gms@231818047@23.18.18 (190800-535401451):11)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat zde.query(:com.google.android.gms@231818047@23.18.18 (190800-535401451):3)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.content.ContentProvider.query(ContentProvider.java:1596)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat hfr.superQuery(:com.google.android.gms@231818047@23.18.18 (190800-535401451):2)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat com.google.android.chimera.ContentProvider.query(:com.google.android.gms@231818047@23.18.18 (190800-535401451):2)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat zde.query(:com.google.android.gms@231818047@23.18.18 (190800-535401451):9)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.content.ContentProvider.query(ContentProvider.java:1692)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat hfr.superQuery(:com.google.android.gms@231818047@23.18.18 (190800-535401451):1)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat com.google.android.chimera.ContentProvider.query(:com.google.android.gms@231818047@23.18.18 (190800-535401451):1)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat hfr.query(:com.google.android.gms@231818047@23.18.18 (190800-535401451):2)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.content.ContentProvider$Transport.query(ContentProvider.java:292)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.content.ContentProviderNative.onTransact(ContentProviderNative.java:107)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.os.Binder.execTransactInternal(Binder.java:1339)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.os.Binder.execTransact(Binder.java:1275)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: # via Binder call with stack:", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.os.StrictMode.readAndHandleBinderCallViolations(StrictMode.java:2538)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}
- strictmode: {"line": "12-22 11:03:30.746  9206  9408 D StrictMode: \tat android.os.Parcel.readExceptionCode(Parcel.java:3002)", "after": {"scenario": "ask", "label": "deep test back online with a key that is not real"}, "t": 670.9}

… (558 more lines in crawl-api34/findings.md)

---

<!-- crawl-api35/findings.md -->
# Deep test — crawl

abi: x86_64,arm64-v8a
sdk: 35
release: 15
tz: America/New_York
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=32 minSdk=33 targetSdk=35
    versionName=0.12.3

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (620)
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: StrictMode policy violation; ~duration=136 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1683)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.access(BlockGuardOs.java:74)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.access(ForwardingOs.java:128)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread$AndroidOs.access(ActivityThread.java:8582)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.io.UnixFileSystem.checkAccess(UnixFileSystem.java:332)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.io.File.exists(File.java:829)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ContextImpl.ensurePrivateDirExists(ContextImpl.java:819)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ContextImpl.ensurePrivateDirExists(ContextImpl.java:810)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ContextImpl.getPreferencesDir(ContextImpl.java:766)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ContextImpl.getSharedPreferencesPath(ContextImpl.java:991)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ContextImpl.getSharedPreferences(ContextImpl.java:606)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.content.ContextWrapper.getSharedPreferences(ContextWrapper.java:223)", "after": {"scenario": "start"}, "t": 0.1}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.content.ContextWrapper.getSharedPreferences(ContextWrapper.java:223)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:55)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: StrictMode policy violation; ~duration=116 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1683)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.access(BlockGuardOs.java:74)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.access(ForwardingOs.java:128)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread$AndroidOs.access(ActivityThread.java:8582)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.io.UnixFileSystem.checkAccess(UnixFileSystem.java:332)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.io.File.exists(File.java:829)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:746)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: StrictMode policy violation; ~duration=116 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1683)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.open(BlockGuardOs.java:269)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.open(ForwardingOs.java:563)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread$AndroidOs.open(ActivityThread.java:8591)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat libcore.io.IoBridge.open(IoBridge.java:560)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.io.FileOutputStream.<init>(FileOutputStream.java:259)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.io.FileOutputStream.<init>(FileOutputStream.java:208)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.createFileOutputStream(SharedPreferencesImpl.java:710)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:801)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.302  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: StrictMode policy violation; ~duration=116 ms: android.os.strictmode.DiskWriteViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onWriteToDisk(StrictMode.java:1639)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.open(BlockGuardOs.java:272)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.open(ForwardingOs.java:563)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$AndroidOs.open(ActivityThread.java:8591)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.IoBridge.open(IoBridge.java:560)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.io.FileOutputStream.<init>(FileOutputStream.java:259)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.io.FileOutputStream.<init>(FileOutputStream.java:208)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.createFileOutputStream(SharedPreferencesImpl.java:710)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:801)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: StrictMode policy violation; ~duration=116 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1683)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.fstat(BlockGuardOs.java:194)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.fstat(ForwardingOs.java:261)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.IoBridge.open(IoBridge.java:563)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.io.FileOutputStream.<init>(FileOutputStream.java:259)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.io.FileOutputStream.<init>(FileOutputStream.java:208)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.createFileOutputStream(SharedPreferencesImpl.java:710)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:801)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: StrictMode policy violation; ~duration=116 ms: android.os.strictmode.DiskWriteViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onWriteToDisk(StrictMode.java:1639)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.write(BlockGuardOs.java:447)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.write(ForwardingOs.java:943)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.IoBridge.write(IoBridge.java:646)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.io.FileOutputStream.write(FileOutputStream.java:432)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.util.FastXmlSerializer.flushBytes(FastXmlSerializer.java:253)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.util.FastXmlSerializer.flush(FastXmlSerializer.java:274)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.util.FastXmlSerializer.endDocument(FastXmlSerializer.java:219)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.util.XmlSerializerWrapper.endDocument(XmlSerializerWrapper.java:69)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.util.XmlUtils.writeMapXml(XmlUtils.java:410)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:811)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: StrictMode policy violation; ~duration=11 ms: android.os.strictmode.DiskWriteViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onWriteToDisk(StrictMode.java:1639)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.chmod(BlockGuardOs.java:81)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.chmod(ForwardingOs.java:165)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.system.Os.chmod(Os.java:119)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.FileUtils.setPermissions(FileUtils.java:187)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ContextImpl.setFilePermissionsFromMode(ContextImpl.java:3671)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:820)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.main(ActivityThread.java:8705)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat java.lang.reflect.Method.invoke(Native Method)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: StrictMode policy violation; ~duration=11 ms: android.os.strictmode.DiskReadViolation", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.StrictMode$AndroidBlockGuardPolicy.onReadFromDisk(StrictMode.java:1683)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.BlockGuardOs.stat(BlockGuardOs.java:419)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat libcore.io.ForwardingOs.stat(ForwardingOs.java:846)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$AndroidOs.stat(ActivityThread.java:8605)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.system.Os.stat(Os.java:904)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.writeToFile(SharedPreferencesImpl.java:827)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$mwriteToFile(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$1.run(SharedPreferencesImpl.java:680)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.enqueueDiskWrite(SharedPreferencesImpl.java:699)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl.-$$Nest$menqueueDiskWrite(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.SharedPreferencesImpl$EditorImpl.commit(SharedPreferencesImpl.java:612)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat com.android.providers.contacts.ContactsUpgradeReceiver.onReceive(ContactsUpgradeReceiver.java:76)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.handleReceiver(ActivityThread.java:4772)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread.-$$Nest$mhandleReceiver(Unknown Source:0)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.app.ActivityThread$H.handleMessage(ActivityThread.java:2436)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Handler.dispatchMessage(Handler.java:107)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loopOnce(Looper.java:232)", "after": {"scenario": "start"}, "t": 0.2}
- strictmode: {"line": "12-22 04:52:18.303  1699  1699 D StrictMode: \tat android.os.Looper.loop(Looper.java:317)", "after": {"scenario": "start"}, "t": 0.2}

… (449 more lines in crawl-api35/findings.md)

---

<!-- desktop/desktop-findings.md -->
# Deep test — desktop

Sessions: nokey, gemini, openai, claude, twokeys; 164 screenshots; 11 min

Coverage: {"nokey":{"clicked":56,"typed":27,"screens":68,"overlays":15},"gemini":{"clicked":55,"typed":23,"screens":67,"overlays":16},"openai":{"clicked":0,"typed":0,"screens":12,"overlays":0},"claude":{"clicked":0,"typed":0,"screens":10,"overlays":0},"twokeys":{"clicked":0,"typed":0,"screens":7,"overlays":0}}

## main-stderr (50)
- ×16 [nokey,claude] [2332:1222/092755.878531:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0702000BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: start
- ×8 [gemini] [2566:1222/093041.073678:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A07020009C2F0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: destructive "Remove" on me (nokey)
- ×6 [nokey,claude] [2332:1222/092755.930062:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A02000BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: start
- ×6 [openai,twokeys] [2850:1222/093506.416886:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0702000FC030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: sheet primary "Save" (gemini)
- ×3 [gemini] [2566:1222/093041.111358:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A020009C2F0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: destructive "Remove" on me (nokey)
- ×2 [nokey] [2332:1222/092844.653512:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0C08700BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: HUD key Escape (nokey)
- ×2 [nokey,claude] [2332:1222/092845.526583:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0F08700BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: HUD key Escape (nokey)
- ×2 [nokey,twokeys] [2332:1222/093039.975835:WARNING:connection.cc(58)] X error received.  Request: Shm::PutImageRequest, Error: DrawableError{.sequence = 7941, .bad_value = 2097155, .minor_opcode = 3, .major_opcode = 130}
    after: destructive "Remove" on me (nokey)
- ×2 [openai,twokeys] [2850:1222/093506.455361:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0A02000FC030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: sheet primary "Save" (gemini)
- ×1 [gemini] [2566:1222/093357.818911:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0D088009C2F0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: click "" [div.orb] on atlas (gemini)
- ×1 [twokeys] [3162:1222/093803.750016:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0B08600FC050000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: ask, then Esc while waiting (claude)
- ×1 [twokeys] [3162:1222/093804.652654:ERROR:gles2_cmd_decoder_passthrough.cc(1064)] [GroupMarkerNotSet(crbug.com/242999)!:A0E08600FC050000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content.
    after: ask, then Esc while waiting (claude)

## console-warning (51)
- ×16 [nokey,claude] [GroupMarkerNotSet(crbug.com/242999)!:A0702000BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: start
- ×8 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A07020009C2F0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: destructive "Remove" on me (nokey)
- ×6 [nokey,claude] [GroupMarkerNotSet(crbug.com/242999)!:A0A02000BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: start
- ×6 [openai,twokeys] [GroupMarkerNotSet(crbug.com/242999)!:A0702000FC030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: sheet primary "Save" (gemini)
- ×3 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A0A020009C2F0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: destructive "Remove" on me (nokey)
- ×3 [gemini] The ScriptProcessorNode is deprecated. Use AudioWorkletNode instead. (https://bit.ly/audio-worklet) (voice.js:411)
    after: HUD click "Talk to Atlas (Space)" (gemini)
- ×2 [nokey] [GroupMarkerNotSet(crbug.com/242999)!:A0C08700BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: HUD key Escape (nokey)
- ×2 [nokey,claude] [GroupMarkerNotSet(crbug.com/242999)!:A0F08700BC170000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: HUD key Escape (nokey)
- ×2 [openai,twokeys] [GroupMarkerNotSet(crbug.com/242999)!:A0A02000FC030000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: sheet primary "Save" (gemini)
- ×1 [gemini] [GroupMarkerNotSet(crbug.com/242999)!:A0D088009C2F0000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: click "" [div.orb] on atlas (gemini)
- ×1 [twokeys] [GroupMarkerNotSet(crbug.com/242999)!:A0B08600FC050000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: ask, then Esc while waiting (claude)
- ×1 [twokeys] [GroupMarkerNotSet(crbug.com/242999)!:A0E08600FC050000]Automatic fallback to software WebGL has been deprecated. Please use the --enable-unsafe-swiftshader flag to opt in to lower security guarantees for trusted content. (index.html:0)
    after: ask, then Esc while waiting (claude)

## Replies for each stand-in answer

- **gemini:ok** → "Stub reply: all good. Привет 👋\n\nGemini\nCopy\nRemember\nAsk Again" (0085-gemini-reply-ok.png)
- **gemini:md** → "Bold, italic, code and a link.\n\nDay\tPlan\nMon\tGym 🏋️\nTue\tRead 📚\nÜnïcødé: Ἀθηνᾶ, 漢字, العربية (right to left), עברית, हिन्दी, 👍🏽👨‍👩‍👧‍👦\nA long unbroken word: SupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilis" (0086-gemini-reply-md.png)
- **gemini:long** → "This is a very long answer to check scrolling, wrapping and memory. This is a very long answer to check scrolling, wrapping and memory. This is a very long answer to check scrolling, wrapping and memory. This is a very long answer to check scrolling, wrapping and memory. This is a very long answer t" (0087-gemini-reply-long.png)
- **gemini:429** → "Gemini asked me to wait 37 s (1 of 3)\nGemini" (0088-gemini-reply-429.png)
- **gemini:500** → "Gemini is busy, trying again (3 of 3)\nGemini" (0089-gemini-reply-500.png)
- **gemini:503** → "Gemini is busy, trying again (3 of 3)\nGemini" (0090-gemini-reply-503.png)
- **gemini:400key** → "That Gemini key isn't valid. (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0091-gemini-reply-400key.png)
- **gemini:403** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0092-gemini-reply-403.png)
- **gemini:html502** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0093-gemini-reply-html502.png)
- **gemini:malformed** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0094-gemini-reply-malformed.png)
- **gemini:empty** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0095-gemini-reply-empty.png)
- **gemini:maxtokens** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0096-gemini-reply-maxtokens.png)
- **gemini:slow** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0097-gemini-reply-slow.png)
- **gemini:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0098-gemini-esc-stop.png)
- **openai:ok** → "Stub reply: all good. Привет 👋\n\nOpenAI\nCopy\nRemember\nAsk Again" (0137-openai-reply-ok.png)
- **openai:md** → "Bold, italic, code and a link.\n\nDay\tPlan\nMon\tGym 🏋️\nTue\tRead 📚\nÜnïcødé: Ἀθηνᾶ, 漢字, العربية (right to left), עברית, हिन्दी, 👍🏽👨‍👩‍👧‍👦\nA long unbroken word: SupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilisticSupercalifragilis" (0138-openai-reply-md.png)
- **openai:429** → "Waiting for OpenAI's limit, 15 s (2 of 3)\nOpenAI" (0139-openai-reply-429.png)
- **openai:500** → "OpenAI is busy, trying again (3 of 3)\nOpenAI" (0140-openai-reply-500.png)
- **openai:400key** → "OpenAI turned the key down: Incorrect API key provided: [key]. You can find your API key at https://platform.openai.com/account/api-keys. (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0141-openai-reply-400key.png)
- **openai:html502** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0142-openai-reply-html502.png)
- **openai:malformed** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0143-openai-reply-malformed.png)
- **openai:empty** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0144-openai-reply-empty.png)
- **openai:maxtokens** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0145-openai-reply-maxtokens.png)
- **openai:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0146-openai-esc-stop.png)
- **claude:ok** → "Stub reply: all good. Привет 👋\n\nClaude\nCopy\nRemember\nAsk Again" (0149-claude-reply-ok.png)
- **claude:429** → "Waiting for Claude's limit, 15 s (2 of 3)\nClaude" (0150-claude-reply-429.png)
- **claude:503** → "Claude is busy, trying again (3 of 3)\nClaude" (0151-claude-reply-503.png)
- **claude:400key** → "Claude turned the key down: invalid x-api-key (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0152-claude-reply-400key.png)
- **claude:malformed** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0153-claude-reply-malformed.png)
- **claude:empty** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0154-claude-reply-empty.png)
- **claude:maxtokens** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0155-claude-reply-maxtokens.png)
- **claude:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0156-claude-esc-stop.png)
- **twokeys:429** → "Gemini asked me to wait 37 s (1 of 3)\nGemini" (0159-twokeys-reply-429.png)
- **twokeys:ok** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0162-twokeys-reply-ok.png)
- **twokeys:400key** → "That Gemini key isn't valid. (No other key is ready: add more in Me → Brain.)\n\nCopy\nRemember\nAsk Again" (0161-twokeys-reply-400key.png)
- **twokeys:esc-stop** → "Add an AI key in Me → Brain (Gemini's is free), or start a local model, so I can think.\n\nCopy\nRemember\nAsk Again" (0163-twokeys-esc-stop.png)

## Destructive buttons

- nokey bots: "Remove From List" — not found again ()
- nokey me: "9999••••9999 In use Try Again Remove" — nothing visible happened (0066-nokey-danger-9999-9999-In-use-Try-Again-Remove.png)
- nokey me: "Remove" — asked first (0067-nokey-danger-Remove.png)
- gemini atlas: "Remove" — not found again ()
- gemini bots: "Remove From List" — not found again ()
- gemini me: "AIza••••0000 In use Try Again Remove" — not found again ()

---

<!-- desktop/eslint-findings.md -->
# ESLint (eslint:recommended + bug checks) over desktop/

Totals: no-unmodified-loop-condition error ×10, no-control-regex error ×9, no-undef error ×5, no-irregular-whitespace error ×3, no-useless-escape error ×1, no-use-before-define warning ×92, no-promise-executor-return warning ×20, no-unused-vars warning ×16

## error · no-control-regex (9)
- desktop/botbrowser.js:230 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `const t = String(s || '').replace(/[<>:"/\\|?*\x00-\x1f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/^[.\s]+|[.\s]+$/g, '').slice(0, 50).trim();`
- desktop/mail.js:210 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `const name = String(a.filename || `attachment-${index}`).replace(/[\\/:*?"<>|\x00-\x1f]+/g, '_').replace(/^\.+/, '').slice(0, 120) || 'attachment';`
- desktop/projectrules.js:138 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `if (!s || s.length > 400 || escapes(s) || /[\x00-\x1f<>:"|?*]/.test(s)) return null;`
- desktop/projectrules.js:147 — Unexpected control character(s) in regular expression: \x00, \x1f.
    `const t = String(s || '').replace(/[<>:"/\\|?*\x00-\x1f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/^[.\s]+|[.\s]+$/g, '').slice(0, 60).trim();`
- desktop/projects.js:122 — Unexpected control character(s) in regular expression: \x1b.
    `const stripAnsi = (s) => String(s).replace(/\x1b\[[0-9;?]*[ -/]*[@-~]/g, '').replace(/\r(?!\n)/g, '\n');`
- desktop/renderer/md.js:23 — Unexpected control character(s) in regular expression: \x01, \x01.
    `t = t.replace(/\u0001(\d+)\u0001/g, (_m, i) => links[+i]);`
- desktop/renderer/md.js:24 — Unexpected control character(s) in regular expression: \x00, \x00.
    `return t.replace(/\u0000(\d+)\u0000/g, (_m, i) => `<code>${codes[+i]}</code>`).replace(/\u0002(\d+)\u0002/g, (_m, i) => lits[+i]);`
- desktop/renderer/md.js:24 — Unexpected control character(s) in regular expression: \x02, \x02.
    `return t.replace(/\u0000(\d+)\u0000/g, (_m, i) => `<code>${codes[+i]}</code>`).replace(/\u0002(\d+)\u0002/g, (_m, i) => lits[+i]);`
- desktop/sheets.js:67 — Unexpected control character(s) in regular expression: \x00, \x08, \x0b, \x0c, \x0e, \x1f.
    `const x = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c])).replace(/[\u0000-\u0008\u000B\u000C\u000E-\`

## error · no-irregular-whitespace (3)
- desktop/mailtext.js:75 — Irregular whitespace not allowed.
    `s = decodeEntities(s).replace(/ /g, ' ').replace(/\r/g, '');`
- desktop/renderer/brain.js:429 — Irregular whitespace not allowed.
    `function strip(s) { return String(s).replace(/<[^>]+>/g, '').replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(`
- desktop/sheets.js:8 — Irregular whitespace not allowed.
    `const s = String(text || '').replace(/^﻿/, '');`

## error · no-undef (5)
- desktop/preload.js:8 — 'document' is not defined.
    `if (!document.body || innerWidth < 300) return;   // (not on the little orb)`
- desktop/preload.js:8 — 'innerWidth' is not defined.
    `if (!document.body || innerWidth < 300) return;   // (not on the little orb)`
- desktop/preload.js:10 — 'document' is not defined.
    `note = document.createElement('div'); note.textContent = 'Atlas is typing or clicking on this PC. Stop still works.'; note.setAttribute('role', 'status');`
- desktop/preload.js:14 — 'document' is not defined.
    `document.body.appendChild(note); clearTimeout(noteTimer); noteTimer = setTimeout(() => note.remove(), 2000);`
- desktop/preload.js:16 — 'window' is not defined.
    `const shield = require('./inputshield').filter(window, () => performance.now(), { onDrop: typingNote });`

## error · no-unmodified-loop-condition (10)
- desktop/projects.js:140 — 'active' is not modified in this loop.
    `while (running.has(dir) || active >= MAX_ACTIVE) await new Promise((r) => setTimeout(r, 300));`
- desktop/projects.js:140 — 'MAX_ACTIVE' is not modified in this loop.
    `while (running.has(dir) || active >= MAX_ACTIVE) await new Promise((r) => setTimeout(r, 300));`
- desktop/remote.js:101 — 'ready' is not modified in this loop.
    `function flush() { while (ready && proc && queue.length) proc.stdin.write(queue.shift() + '\n'); }`
- desktop/remote.js:101 — 'proc' is not modified in this loop.
    `function flush() { while (ready && proc && queue.length) proc.stdin.write(queue.shift() + '\n'); }`
- desktop/renderer/linkcore.js:121 — 'running' is not modified in this loop.
    `while (running) {`
- desktop/renderer/linkwire.js:288 — 'link' is not modified in this loop.
    `while (!s.stopped && link) {`
- desktop/renderer/linkwire.js:351 — 'ended' is not modified in this loop.
    `while (!ended && link) {`
- desktop/renderer/linkwire.js:351 — 'link' is not modified in this loop.
    `while (!ended && link) {`
- desktop/renderer/sync.js:324 — 'inflight' is not modified in this loop.
    `while (inflight) { try { await inflight; } catch {} }`
- desktop/renderer/sync.js:423 — 'blocked' is not modified in this loop.
    `while (!blocked) {`

## error · no-useless-escape (1)
- desktop/pc.js:92 — Unnecessary escape character: \[.
    `function sendKeysText(t) { return String(t).replace(/[+^%~(){}\[\]]/g, (c) => '{' + c + '}').replace(/\r?\n/g, '{ENTER}'); }`

## warning · no-promise-executor-return (20)
- desktop/atlasvoice.js:77 — Return values from promise executor functions cannot be read.
    `const run = (cmd, args, ms = 120_000) => new Promise((res) => execFile(cmd, args, { timeout: ms, windowsHide: true }, (err, out, errOut) => res({ ok: !err, out:`
- desktop/attach.js:40 — Return values from promise executor functions cannot be read.
    `if (total + RESERVE > free) return reject(new Error(`Not enough room on this PC for “${name}” (${(total / MB).toFixed(1)} MB).`));`
- desktop/attach.js:82 — Return values from promise executor functions cannot be read.
    `if (!e.csize) return resolve(Buffer.alloc(0));`
- desktop/attach.js:235 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, 3000));`
- desktop/botbrowser.js:14 — Return values from promise executor functions cannot be read.
    `const sleep = (ms) => new Promise((r) => setTimeout(r, ms));`
- desktop/botfiles.js:136 — Return values from promise executor functions cannot be read.
    `await Promise.race([win.webContents.executeJavaScript('document.fonts ? document.fonts.ready.then(() => 1) : 1', true).catch(() => {}), new Promise((r) => setTi`
- desktop/inputshield.js:46 — Return values from promise executor functions cannot be read.
    `whenDown: () => (holds > 0 ? new Promise((r) => quiet.push(r)) : Promise.resolve()),`
- desktop/main.js:57 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, Number(process.env.ATLAS_WAIT || 2500)));`
- desktop/pc.js:20 — Return values from promise executor functions cannot be read.
    `if (!WIN) return resolve({ code: -1, out: '', err: 'This only works on Windows.' });`
- desktop/pc.js:69 — Return values from promise executor functions cannot be read.
    `if (more) { open(); await e.shield.whenDown(); await new Promise((r2) => setTimeout(r2, OPEN_MS)); }`
- desktop/projects.js:140 — Return values from promise executor functions cannot be read.
    `while (running.has(dir) || active >= MAX_ACTIVE) await new Promise((r) => setTimeout(r, 300));`
- desktop/projects.js:312 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, 4000));`
- desktop/remote.js:104 — Return values from promise executor functions cannot be read.
    `if (!WIN) return resolve('This only works on Windows.');`
- desktop/renderer/app.js:511 — Return values from promise executor functions cannot be read.
    `if (!cancelled && !followUp) { o.querySelector('.heard').textContent = "I didn't catch that."; await new Promise((r) => setTimeout(r, 1200)); }`
- desktop/renderer/bots.js:844 — Return values from promise executor functions cannot be read.
    `idle: async () => { while (workers.size) await new Promise((r) => setTimeout(r, 5)); await saving; },`
- desktop/renderer/brain.js:676 — Return values from promise executor functions cannot be read.
    `const sleep = (ms) => new Promise((r) => setTimeout(r, ms));`
- desktop/renderer/linkcore.js:61 — Return values from promise executor functions cannot be read.
    `const sleep = deps.sleep || ((ms) => new Promise((r) => setTimeout(r, ms)));`
- desktop/renderer/linkwire.js:294 — Return values from promise executor functions cannot be read.
    `try { await link.putFrame(++s.seq, { sid, w: f.w, h: f.h, realW: f.realW, realH: f.realH, jpg: f.jpg }); } catch { await new Promise((r) => setTimeout(r, 800));`
- desktop/renderer/linkwire.js:297 — Return values from promise executor functions cannot be read.
    `await new Promise((r) => setTimeout(r, Math.max(120, 350 - (Date.now() - t0))));   // at most about 3 frames a second`
- desktop/renderer/linkwire.js:356 — Return values from promise executor functions cannot be read.
    `} catch { await new Promise((res) => setTimeout(res, 700)); }`

## warning · no-unused-vars (16)
- desktop/remote.js:14 — 'path' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const path = require('path');`
- desktop/renderer/app.js:403 — 'videoSeconds' is defined but never used. Allowed unused vars must match /^_/u.
    `function videoSeconds(a) {`
- desktop/renderer/aware.js:44 — 'heardAt' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `let heardText = '', heardAt = 0;`
- desktop/renderer/bots.js:10 — 'planProgress' is defined but never used. Allowed unused vars must match /^_/u.
    `import { parsePlanTree, planText, planProgress, missionDefaults, allows as crewAllows, capabilityOf, narrowAccess, budgetCheck, usageToday, dayOf, agentSlice,`
- desktop/renderer/botwire.js:7 — 'MAX_TOOL_CALLS' is defined but never used. Allowed unused vars must match /^_/u.
    `import { createBots, MAX_TOOL_CALLS, MAX_WORK_MS, MAX_DEPTH, callsOf, msOf } from './bots.js';`
- desktop/renderer/botwire.js:7 — 'callsOf' is defined but never used. Allowed unused vars must match /^_/u.
    `import { createBots, MAX_TOOL_CALLS, MAX_WORK_MS, MAX_DEPTH, callsOf, msOf } from './bots.js';`
- desktop/renderer/botwire.js:7 — 'msOf' is defined but never used. Allowed unused vars must match /^_/u.
    `import { createBots, MAX_TOOL_CALLS, MAX_WORK_MS, MAX_DEPTH, callsOf, msOf } from './bots.js';`
- desktop/renderer/connui.js:10 — 'toast' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { h, esc, sheet, toast, render, settingRow } = ui;`
- desktop/renderer/linkwire.js:342 — 'frame' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `let seq = -1, ended = false, frame = null;`
- desktop/renderer/selfwire.js:141 — 'now' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const st = state(); const now = Date.now();`
- desktop/renderer/store.js:8 — 'MIN' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const MIN = 60000;`
- desktop/renderer/trade.js:137 — 'h' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { h, esc, sheet, toast, render } = ui;`
- desktop/renderer/trade.js:208 — 'h' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { h, esc, sheet, toast, render } = ui;`
- desktop/renderer/when.js:91 — 'used' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `while ((x = re.exec(rest))) { const v = +x[1], u = x[2][0]; total += u === 'h' ? v * 60 : u === 'd' ? v * 1440 : v; used += x[0]; }`
- desktop/trading.js:6 — 'BrowserWindow' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const { app, safeStorage, dialog, Notification, BrowserWindow } = require('electron');`
- desktop/vault.js:10 — 'path' is assigned a value but never used. Allowed unused vars must match /^_/u.
    `const path = require('path');`

## warning · no-use-before-define (92)
- desktop/attach.js:132 — 'size' was used before it was defined.
    `return { count: all.length, lines: all.slice(0, 300).map((e) => `  ${e.name}  (${size(e.size)})`).join('\n') + (all.length > 300 ? `\n  …and ${all.length - 300}`
- desktop/inputshield.js:41 — 'limit' was used before it was defined.
    `const release = () => { if (released) return; released = true; clearTimeout(limit); setTimeout(down, drainMs); };`
- desktop/mcp.js:62 — 'clean' was used before it was defined.
    `for (const f of fields) v[f] = cfg[f] !== undefined ? clean(cfg[f]) : o.v[f] || {};`
- desktop/mcp.js:64 — 'seal' was used before it was defined.
    `return { secret: seal(v), ...(held.length ? { held } : {}) };`
- desktop/pc.js:26 — 't' was used before it was defined.
    `const finish = (r) => { if (done) return; done = true; clearTimeout(t); clearTimeout(late); resolve(r); };`
- desktop/pc.js:26 — 'late' was used before it was defined.
    `const finish = (r) => { if (done) return; done = true; clearTimeout(t); clearTimeout(late); resolve(r); };`
- desktop/remote.js:93 — 'waiting' was used before it was defined.
    `const w = waiting.shift(); if (w) w(line.startsWith('err') ? line.slice(4) : null);`
- desktop/remote.js:96 — 'waiting' was used before it was defined.
    `proc.on('exit', () => { proc = null; ready = false; for (const w of waiting.splice(0)) w('input stopped'); });`
- desktop/renderer/app.js:380 — 'MAX_ITEMS' was used before it was defined.
    `if (attachments.length >= MAX_ITEMS) return toast(`Up to ${MAX_ITEMS} per message.`);`
- desktop/renderer/app.js:380 — 'MAX_ITEMS' was used before it was defined.
    `if (attachments.length >= MAX_ITEMS) return toast(`Up to ${MAX_ITEMS} per message.`);`
- desktop/renderer/app.js:1022 — 'iv' was used before it was defined.
    `const x = pref(F); if (!x) { clearInterval(iv); return; }`
- desktop/renderer/app.js:1024 — 'resume' was used before it was defined.
    `if (x.pausedAt && x.breakUntil && x.breakUntil <= now) { resume(); chime(); return; }`
- desktop/renderer/app.js:1043 — 'iv' was used before it was defined.
    `clearInterval(iv); o.remove(); host.fullscreen(false); toast(mins >= 1 ? `Session done: ${mins} min. Nice work.` : 'Session ended.'); if (tab === 'log') render(`
- desktop/renderer/autonomyui.js:38 — 'timer' was used before it was defined.
    `const done = (v) => { clearInterval(tick); clearTimeout(timer); el.remove(); resolve(v); };`
- desktop/renderer/aware.js:47 — 'answerable' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'atListen' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'told' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'atListen' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:47 — 'naming' was used before it was defined.
    `heardText = String(text || ''); heardAt = Date.now(); answerable = can || (spoken && atListen) || told; atListen = null; naming = null;`
- desktop/renderer/aware.js:50 — 'atListen' was used before it was defined.
    `export function listening() { atListen = told; }`
- desktop/renderer/aware.js:50 — 'told' was used before it was defined.
    `export function listening() { atListen = told; }`
- desktop/renderer/bots.js:226 — 'job' was used before it was defined.
    `const rootOf = (j) => { let r = j, n = 0; while (r.parent && job(r.parent) && n++ < 50) r = job(r.parent); return r; };`
- desktop/renderer/bots.js:226 — 'job' was used before it was defined.
    `const rootOf = (j) => { let r = j, n = 0; while (r.parent && job(r.parent) && n++ < 50) r = job(r.parent); return r; };`
- desktop/renderer/bots.js:230 — 'job' was used before it was defined.
    `const treeSize = (j) => { const r = rootOf(j); const seen = new Set(); const walk = (x) => { for (const id of x.children || []) { const k = job(id); if (k && !s`
- desktop/renderer/bots.js:290 — 'detailFor' was used before it was defined.
    `for (const j of jobs) if (j.approval && !j.approval.req && !j.approval.decision) { j.approval.req = deps.uid(); j.approval.detail = await detailFor(j.approval).`
- desktop/renderer/botwire.js:78 — 'extras' was used before it was defined.
    `const b = extras.data.specialists.find((s) => s.id === id);`
- desktop/renderer/botwire.js:79 — 'usage' was used before it was defined.
    `const c = budgetCheck(b && b.budget, usageToday(usage.get(id), dayOf(Date.now())));`
- desktop/renderer/botwire.js:86 — 'extras' was used before it was defined.
    `const sk = skillsIndex(extras.data.skills); if (sk) out.push(sk);`
- desktop/renderer/botwire.js:87 — 'extras' was used before it was defined.
    `if ((j.depth || 0) < MAX_DEPTH) { const t = teamIndex(extras.data.specialists.filter((s) => s.id !== j.specialist)); if (t) out.push(t + '\nHand a part to one w`
- desktop/renderer/botwire.js:88 — 'extras' was used before it was defined.
    `const r = rulesPrompt(extras.data.policy); if (r) out.push(r);`
- desktop/renderer/botwire.js:89 — 'extras' was used before it was defined.
    `if (j.routine) { const rt = extras.data.routines.find((x) => x.id === j.routine); if (rt) out.push(`This job is the routine "${rt.name}" (${describeSchedule(rt.`
- desktop/renderer/botwire.js:90 — 'extras' was used before it was defined.
    `const sp = j.specialist ? extras.data.specialists.find((s) => s.id === j.specialist) : null;`
- desktop/renderer/botwire.js:109 — 'bots' was used before it was defined.
    `fire: (r) => bots.deploy(r.goal, `This is the routine "${r.name}", which runs ${describeSchedule(r.schedule).toLowerCase()}.`, { specialist: r.specialist || nul`
- desktop/renderer/botwire.js:241 — 'trigRun' was used before it was defined.
    `nextTriggerAt: (botId, trigId) => trigRun.nextAt(botId, trigId),`
- desktop/renderer/botwire.js:242 — 'trigRun' was used before it was defined.
    `triggerProblem: (botId, trigId) => trigRun.problem(botId, trigId),`
- desktop/renderer/brain.js:23 — 'modelOf' was used before it was defined.
    `const id = modelOf(p), base = baseOf(p);`
- desktop/renderer/brain.js:23 — 'baseOf' was used before it was defined.

… (88 more lines in desktop/eslint-findings.md)

---

<!-- lint/lint-findings.md -->
# Android lint (Correctness, Security, Performance: errors and warnings)

All categories: Accessibility/Warning 18, Correctness/Error 2, Correctness/Warning 29, Internationalization/Error 1, Internationalization/Warning 57, Performance/Warning 108, Productivity/Warning 6, Security/Warning 1, Usability/Warning 28

## Error · Correctness · WrongConstant (1): Incorrect constant
- app/src/main/java/com/anjy/atlas/DocPdf.kt:108 — Must be one of: LineBreaker.BREAK_STRATEGY_SIMPLE, LineBreaker.BREAK_STRATEGY_HIGH_QUALITY, LineBreaker.BREAK_STRATEGY_BALANCED
    `.setBreakStrategy(Layout.BREAK_STRATEGY_HIGH_QUALITY).setHyphenationFrequency(Layout.HYPHENATION_FREQUENCY_NORMAL).build()`

## Error · Correctness · PermissionImpliesUnsupportedChromeOsHardware (1): Permission Implies Unsupported Chrome OS Hardware
- app/src/main/AndroidManifest.xml:31 — Permission exists without corresponding hardware `<uses-feature android:name="android.hardware.telephony" required="false">` tag
    `<uses-permission android:name="android.permission.SEND_SMS" />`

## Error · Internationalization · ByteOrderMark (1): Byte order mark inside files
- app/src/main/java/com/anjy/atlas/BotFiles.kt:132 — Found byte-order-mark in the middle of a file
    `val cf = File(dir, xf.name.removeSuffix(".xlsx") + ".csv"); cf.writeText("﻿" + BotFileRules.toCsv(book.first().second))`

## Warning · Correctness · NewerVersionAvailable (7): Newer Library Versions Available
- /home/runner/work/atlas/atlas/app/build.gradle.kts:183 — A newer version of net.java.dev.jna:jna than 5.18.1 is available: 5.19.1
    `implementation("net.java.dev.jna:jna:5.18.1@aar")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:185 — A newer version of com.sun.mail:android-mail than 1.6.7 is available: 1.6.8
    `implementation("com.sun.mail:android-mail:1.6.7")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:186 — A newer version of com.sun.mail:android-activation than 1.6.7 is available: 1.6.8
    `implementation("com.sun.mail:android-activation:1.6.7")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:189 — A newer version of org.json:json than 20240303 is available: 20261213
    `testImplementation("org.json:json:20240303")`
- /home/runner/work/atlas/atlas/app/build.gradle.kts:191 — A newer version of net.java.dev.jna:jna than 5.18.1 is available: 5.19.1
    `testImplementation("net.java.dev.jna:jna:5.18.1@jar")`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:2 — A newer version of org.jetbrains.kotlinx:kotlinx-coroutines-android than 1.10.2 is available: 1.11.0
    `coroutines = "1.10.2"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:6 — A newer version of org.jetbrains.kotlin.android than 2.3.0 is available: 2.5.0
    `kotlin = "2.3.0"`

## Warning · Correctness · GradleDependency (6): Obsolete Gradle Dependency
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:9 — A newer version of androidx.activity:activity than 1.12.2 is available: 1.13.1
    `activity = "1.12.2"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:10 — A newer version of androidx.appcompat:appcompat than 1.7.1 is available: 1.8.0
    `appcompat = "1.7.1"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:11 — A newer version of androidx.core:core-ktx than 1.17.0 is available: 1.20.0
    `core-ktx = "1.17.0"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:12 — A newer version of androidx.constraintlayout:constraintlayout than 2.2.1 is available: 2.2.2
    `constraint-layout = "2.2.1"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:13 — A newer version of androidx.datastore:datastore-preferences than 1.2.0 is available: 1.3.0
    `datastore-preferences = "1.2.0"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:16 — A newer version of com.google.android.material:material than 1.13.0 is available: 1.14.0
    `material = "1.13.0"`

## Warning · Correctness · InlinedApi (5): Using inlined constants on older versions
- app/src/main/java/com/anjy/atlas/AvatarService.kt:85 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE); true`
- app/src/main/java/com/anjy/atlas/AvatarService.kt:136 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)`
- app/src/main/java/com/anjy/atlas/AvatarService.kt:145 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `try { startForeground(ID, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) } catch (_: Exception) {}`
- app/src/main/java/com/anjy/atlas/BotService.kt:75 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `try { startForeground(NOTIF_ID, build(this), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) }`
- app/src/main/java/com/anjy/atlas/LinkService.kt:46 — Field requires API level 34 (current min is 33): `android.content.pm.ServiceInfo#FOREGROUND_SERVICE_TYPE_SPECIAL_USE`
    `try { startForeground(ID, b.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) }`

## Warning · Correctness · AndroidGradlePluginVersion (3): Obsolete Android Gradle Plugin Version
- /home/runner/work/atlas/atlas/gradle/wrapper/gradle-wrapper.properties:4 — A newer version of Gradle than 8.14.3 is available: 8.14.9
    `distributionUrl=https\://services.gradle.org/distributions/gradle-8.14.3-bin.zip`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:5 — A newer version of com.android.application than 8.13.2 is available: 9.5.3
    `agp = "8.13.2"`
- /home/runner/work/atlas/atlas/gradle/libs.versions.toml:5 — A newer version of com.android.library than 8.13.2 is available: 9.5.3
    `agp = "8.13.2"`

## Warning · Correctness · MissingPermission (2): Missing Permissions
- app/src/main/java/com/anjy/atlas/BotExtras.kt:536 — Setting Exact alarms with `setExactAndAllowWhileIdle` requires the `SCHEDULE_EXACT_ALARM` permission or power exemption from user; it is intended for applications where the user knowingly schedules actions to happen at a precise time such as alarms, clocks, calendars, etc. Check out the javadoc on t
    `if (am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)`
- app/src/main/java/com/anjy/atlas/Reminders.kt:107 — Setting Exact alarms with `setAlarmClock` requires the `SCHEDULE_EXACT_ALARM` permission or power exemption from user; it is intended for applications where the user knowingly schedules actions to happen at a precise time such as alarms, clocks, calendars, etc. Check out the javadoc on this permissi
    `am.setAlarmClock(AlarmManager.AlarmClockInfo(at, show), pi)`

## Warning · Correctness · BatteryLife (2): Battery Life Issues
- app/src/main/java/com/anjy/atlas/MainActivity.kt:3006 — Use of `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` violates the Play Store Content Policy regarding acceptable use cases, as described in https://developer.android.com/training/monitoring-device-state/doze-standby.html
    `try { startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))) }`
- app/src/main/java/com/anjy/atlas/PermissionCenter.kt:70 — Use of `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` violates the Play Store Content Policy regarding acceptable use cases, as described in https://developer.android.com/training/monitoring-device-state/doze-standby.html
    `"battery" -> Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg)`

## Warning · Correctness · OldTargetApi (1): Target SDK attribute is not targeting latest version
- /home/runner/work/atlas/atlas/app/build.gradle.kts:21 — Not targeting the latest versions of Android; compatibility modes apply. Consider testing and updating this version. Consult the `android.os.Build.VERSION_CODES` javadoc for details.
    `targetSdk = 35`

## Warning · Correctness · SwitchIntDef (1): Missing @IntDef in Switch
- app/src/main/java/com/anjy/atlas/Orb.kt:232 — Don't use a constant here; expected one of: `SpeechRecognizer.ERROR_AUDIO`, `SpeechRecognizer.ERROR_CANNOT_CHECK_SUPPORT`, `SpeechRecognizer.ERROR_CANNOT_LISTEN_TO_DOWNLOAD_EVENTS`, `SpeechRecognizer.ERROR_CLIENT`, `SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS`, `SpeechRecognizer.ERROR_LANGUAGE_N
    `SpeechRecognizer.ERROR_CLIENT, 11 /* server disconnected */ -> again("Speech recognition stopped. Try again.")`

## Warning · Correctness · DiscouragedApi (1): Using discouraged APIs
- app/src/main/AndroidManifest.xml:229 — Fixed screen orientations will be ignored in most cases, starting from Android 16. Android is moving toward a model where apps are expected to adapt to various orientations, display sizes, and aspect ratios.
    `android:screenOrientation="unspecified"`

## Warning · Correctness · ChromeOsAbiSupport (1): Missing ABI Support for ChromeOS
- /home/runner/work/atlas/atlas/app/build.gradle.kts:27 — Missing x86_64 ABI support for ChromeOS
    `abiFilters += atlasAbis`

## Warning · Performance · DrawAllocation (61): Memory allocations within drawing code
- app/src/main/java/com/anjy/atlas/Orb.kt:63 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val pic = placeholder ?: android.graphics.BitmapFactory.decodeResource(resources, R.drawable.orb_still).also { placeholder = it }`
- app/src/main/java/com/anjy/atlas/Orb.kt:65 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `canvas.drawBitmap(pic, null, android.graphics.RectF((w - side) / 2, (h - side) / 2, (w + side) / 2, (h + side) / 2), filter)`
- app/src/main/java/com/anjy/atlas/stoa_Depth.kt:401 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `embers.add(Ember(w * (0.08f + Random.nextFloat() * 0.38f), h * (0.75f + Random.nextFloat() * 0.25f),`
- app/src/main/java/com/anjy/atlas/stoa_FlameView.kt:669 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(cx, cy, hr, intArrayOf(`
- app/src/main/java/com/anjy/atlas/stoa_FlameView.kt:669 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(cx, cy, hr, intArrayOf(`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:81 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(0xFFD6D6DA.toInt(), 0xFF2A2A2E.toInt(), t), mix(0xFFA8A8AE.toInt(), 0xFF141416.toInt(), t), Shader.TileMo`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:81 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(0xFFD6D6DA.toInt(), 0xFF2A2A2E.toInt(), t), mix(0xFFA8A8AE.toInt(), 0xFF141416.toInt(), t), Shader.TileMo`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:83 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.strokeWidth = u; s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb((60 * (1 - t) + 14 * t).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), `
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:83 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.strokeWidth = u; s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb((60 * (1 - t) + 14 * t).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), `
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:97 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx, cy + 6 * u, kw * 0.9f, Color.argb((150 * (1 - t)).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:97 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx, cy + 6 * u, kw * 0.9f, Color.argb((150 * (1 - t)).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:107 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx - kw * 0.15f, cy - kh * 0.2f, kw * 0.8f, Color.argb(40, 255, 255, 255), Color.argb(6, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:107 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(kx - kw * 0.15f, cy - kh * 0.2f, kw * 0.8f, Color.argb(40, 255, 255, 255), Color.argb(6, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:110 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, intArrayOf(Color.argb(150, 255, 255, 255), Color.argb(40, 255, 255, 255), Color.argb(110, 255, 255, 255)), fl`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:110 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, intArrayOf(Color.argb(150, 255, 255, 255), Color.argb(40, 255, 255, 255), Color.argb(110, 255, 255, 255)), fl`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:454 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `path.arcTo(RectF(R - 2 * b, cy - b, R, cy + b), -90f, 180f)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:456 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `path.arcTo(RectF(L, cy - a, L + 2 * a, cy + a), 90f, 180f)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:465 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - h / 2, 0f, cy + h / 2, tint(color, Color.WHITE, 0.28f), tint(color, Color.BLACK, 0.06f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:465 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - h / 2, 0f, cy + h / 2, tint(color, Color.WHITE, 0.28f), tint(color, Color.BLACK, 0.06f), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:467 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - h / 2, 0f, cy, Color.argb(70, 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Glass.kt:467 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - h / 2, 0f, cy, Color.argb(70, 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Mascot.kt:141 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - coinR + press, 0f, cy + coinR + press, mix(Color.WHITE, face, 0.22f), face, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Mascot.kt:141 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - coinR + press, 0f, cy + coinR + press, mix(Color.WHITE, face, 0.22f), face, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:71 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(base, Color.WHITE, if (dark) 0.10f else 0.14f), base, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:71 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(base, Color.WHITE, if (dark) 0.10f else 0.14f), base, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:76 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb(if (dark) 70 else 120, 255, 255, 255), Color.argb(if (dark) 10 else 30, 0, 0, 0), Shader.TileMode.`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:76 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb(if (dark) 70 else 120, 255, 255, 255), Color.argb(if (dark) 10 else 30, 0, 0, 0), Shader.TileMode.`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:87 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - kr, 0f, cy + kr, mix(knob, Color.WHITE, 0.18f), knob, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_SlideSwitch.kt:87 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, cy - kr, 0f, cy + kr, mix(knob, Color.WHITE, 0.18f), knob, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:211 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val marble = LinearGradient(0f, 0f, cw, 0f, intArrayOf(shadow, ink, shadow), floatArrayOf(0f, 0.38f, 1f), Shader.TileMode.MIRROR)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:236 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `line.pathEffect = if (d == Day.OPEN) DashPathEffect(floatArrayOf(cw * 0.16f, cw * 0.16f), 0f) else null`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:236 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `line.pathEffect = if (d == Day.OPEN) DashPathEffect(floatArrayOf(cw * 0.16f, cw * 0.16f), 0f) else null`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:248 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val path = Path().apply {`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:352 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val marble = LinearGradient(0f, 0f, cw, 0f, intArrayOf(shadow, ink, shadow), floatArrayOf(0f, 0.4f, 1f), Shader.TileMode.MIRROR)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:354 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, 0f, w, 0f, intArrayOf(Color.argb(40, Color.red(ink), Color.green(ink), Color.blue(ink)), ink), floatArrayOf(0f, 0.5f), Shader.Tile`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:354 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(0f, 0f, w, 0f, intArrayOf(Color.argb(40, Color.red(ink), Color.green(ink), Color.blue(ink)), ink), floatArrayOf(0f, 0.5f), Shader.Tile`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:366 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `val ember = LinearGradient(0f, 0f, cw, 0f, intArrayOf(emberA, emberB, emberC), floatArrayOf(0f, 0.45f, 1f), Shader.TileMode.MIRROR)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:373 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(newX, 0f, newX + cw, 0f, intArrayOf(emberA, emberB, emberC), null, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:373 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = LinearGradient(newX, 0f, newX + cw, 0f, intArrayOf(emberA, emberB, emberC), null, Shader.TileMode.CLAMP)`
- app/src/main/java/com/anjy/atlas/stoa_Stoa.kt:378 — Avoid object allocations during draw/layout operations (preallocate and reuse instead)
    `p.shader = RadialGradient(newX + cw / 2, floor, cw * 2.2f, Color.argb((120 * k.coerceAtMost(1f)).toInt(), 255, 122, 46), Color.argb(0, 255, 122, 46), Shader.Til`
- … and 21 more

## Warning · Performance · StaticFieldLeak (21): Static Field Leaks
- app/src/main/java/com/anjy/atlas/AvatarService.kt:743 — Do not place Android context classes in static fields (static reference to `AvatarService` which has field `orbFrame` pointing to `FrameLayout`); this is a memory leak
    `@Volatile private var instance: AvatarService? = null`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:34 — Do not place Android context classes in static fields (static reference to `BotBrowser` which has field `web` pointing to `WebView`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:60 — Do not place Android context classes in static fields; this is a memory leak
    `private var web: WebView? = null`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:61 — Do not place Android context classes in static fields; this is a memory leak
    `private var ctxWrap: MutableContextWrapper? = null`
- app/src/main/java/com/anjy/atlas/BotBrowser.kt:62 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/BotExtras.kt:19 — Do not place Android context classes in static fields (static reference to `BotExtras` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/BotExtras.kt:320 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/Bots.kt:28 — Do not place Android context classes in static fields (static reference to `Bots` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Bots.kt:52 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/Brain.kt:19 — Do not place Android context classes in static fields (static reference to `ModelManager` which has field `appCtx` pointing to `Context`); this is a memory leak
    `/** The local model slot. Any GGUF chat model runs here through llama.cpp, fully on the phone. */`
- app/src/main/java/com/anjy/atlas/Brain.kt:39 — Do not place Android context classes in static fields; this is a memory leak
    `@Volatile private var appCtx: Context? = null`
- app/src/main/java/com/anjy/atlas/Link.kt:17 — Do not place Android context classes in static fields (static reference to `Link` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Link.kt:40 — Do not place Android context classes in static fields; this is a memory leak
    `lateinit var app: Context; private set`
- app/src/main/java/com/anjy/atlas/ScreenGate.kt:26 — Do not place Android context classes in static fields (static reference to `ScreenGate` which has field `banner` pointing to `View`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/ScreenGate.kt:54 — Do not place Android context classes in static fields; this is a memory leak
    `private var banner: View? = null`
- app/src/main/java/com/anjy/atlas/ScreenGate.kt:124 — Do not place Android context classes in static fields; this is a memory leak
    `@Volatile private var appRef: Context? = null`
- app/src/main/java/com/anjy/atlas/Threads.kt:12 — Do not place Android context classes in static fields (static reference to `Threads` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/Threads.kt:31 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/TrigRun.kt:14 — Do not place Android context classes in static fields (static reference to `TrigRun` which has field `app` pointing to `Context`); this is a memory leak
    `/**`
- app/src/main/java/com/anjy/atlas/TrigRun.kt:33 — Do not place Android context classes in static fields; this is a memory leak
    `private lateinit var app: Context`
- app/src/main/java/com/anjy/atlas/Voice.kt:306 — Do not place Android context classes in static fields; this is a memory leak
    `private var focusCtx: Context? = null`

… (62 more lines in lint/lint-findings.md)

---

<!-- monkey-api34/findings.md -->
# Deep test — monkey

abi: x86_64,arm64-v8a
sdk: 34
release: 14
tz: Africa/Lagos
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=32 minSdk=33 targetSdk=35
    versionName=0.12.3

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey
- monkey-101.txt: 8000 events injected; ends: ## Network stats: elapsed time=110641ms (0ms mobile, 0ms wifi, 110641ms not connected) | // Monkey finished | exit 0
- monkey-202.txt: 8000 events injected; ends: ## Network stats: elapsed time=104573ms (0ms mobile, 0ms wifi, 104573ms not connected) | // Monkey finished | exit 0

## Crawler events (0)

## Atlas's error lines (88, 37 kinds)
- ×18 12-22 10:52:48.216 [com.anjy.atlas] ImeBackDispatcher: Ime callback not found. Ignoring unregisterReceivedCallback. callbackId: 41778583
- ×18 12-22 10:53:03.598 [com.anjy.atlas] FrameTracker: force finish cuj, time out: J<IME_INSETS_ANIMATION::1@0@com.anjy.atlas>
- ×4 12-22 10:52:17.167 [com.anjy.atlas] AtlasOrb: orb renderer
- ×4 12-22 10:52:17.167 [com.anjy.atlas] AtlasOrb: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×4 12-22 10:52:17.167 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.setup(OrbGl.kt:259)
- ×4 12-22 10:52:17.167 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.run(OrbGl.kt:199)
- ×3 12-22 10:52:17.821 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[MainActivity]#0) as ready
- ×3 12-22 10:52:17.821 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[MainActivity]#1) as ready
- ×2 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.ViewRootImpl.<init>(ViewRootImpl.java:1009)
- ×1 12-22 10:54:42.485 [com.anjy.atlas] RippleDrawable: The RippleDrawable.STYLE_PATTERNED animation is not supported for a non-hardware accelerated Canvas. Skipping animation.
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: android.view.WindowLeaked: Activity com.anjy.atlas.BotExtrasActivity has leaked window DecorView@c88c86e[BotExtrasActivity] that was originally added here
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.WindowManagerGlobal.addView(WindowManagerGlobal.java:397)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.WindowManagerImpl.addView(WindowManagerImpl.java:150)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.app.Dialog.show(Dialog.java:352)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.OwnScreen.show(OwnScreen.kt:175)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.form(BotExtrasActivity.kt:147)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.form$default(BotExtrasActivity.kt:128)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.editSkill(BotExtrasActivity.kt:215)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.skills$lambda$2(BotExtrasActivity.kt:209)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.$r8$lambda$HZSb5NW8YPVdo6b5WGlyjMyA4UE(Unknown Source:0)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity$$ExternalSyntheticLambda36.invoke(D8$$SyntheticClass:0)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.button$lambda$0$0(BotExtrasActivity.kt:97)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity.$r8$lambda$uFu-ByNzkaefitiUGLKb44nY4Ws(Unknown Source:0)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.anjy.atlas.BotExtrasActivity$$ExternalSyntheticLambda5.onClick(D8$$SyntheticClass:0)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.View.performClick(View.java:7659)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.View.performClickInternal(View.java:7636)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.View.-$$Nest$mperformClickInternal(Unknown Source:0)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.view.View$PerformClick.run(View.java:30156)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.os.Handler.handleCallback(Handler.java:958)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.os.Handler.dispatchMessage(Handler.java:99)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.os.Looper.loopOnce(Looper.java:205)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.os.Looper.loop(Looper.java:294)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at android.app.ActivityThread.main(ActivityThread.java:8177)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at java.lang.reflect.Method.invoke(Native Method)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:552)
- ×1 12-22 10:55:14.994 [com.anjy.atlas] WindowManager: 	at com.android.internal.os.ZygoteInit.main(ZygoteInit.java:971)
- ×1 12-22 10:56:06.776 [com.anjy.atlas] SpeechRecognizer: not connected to the recognition service

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (1)
- ×1 12-22 10:55:14.994 WindowManager: android.view.WindowLeaked: Activity com.anjy.atlas.BotExtrasActivity has leaked window DecorView@c88c86e[BotExtrasActivity] that was originally added here

## Frames: {'count': 6, 'max': 126, 'over_30': 6}

## Dropbox: {'data_app_crash': 1}

---

<!-- monkey-api35/findings.md -->
# Deep test — monkey

abi: x86_64,arm64-v8a
sdk: 35
release: 15
tz: Europe/London
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=32 minSdk=33 targetSdk=35
    versionName=0.12.3

Atlas processes seen: ['com.anjy.atlas']

## Crashes (1)

12-22 09:56:38.547  (×1)
```
FATAL EXCEPTION: main
Process: com.anjy.atlas, PID: 5402
java.lang.NullPointerException: Attempt to invoke interface method 'void android.view.ScrollCaptureCallback.onScrollCaptureStart(android.view.ScrollCaptureSession, android.os.CancellationSignal, java.lang.Runnable)' on a null object reference
	at android.view.ScrollCaptureConnection.lambda$startCapture$0(ScrollCaptureConnection.java:118)
	at android.view.ScrollCaptureConnection.$r8$lambda$kfVYrIYw_PJpJs1N9YAU-hCOJTw(Unknown Source:0)
	at android.view.ScrollCaptureConnection$$ExternalSyntheticLambda6.run(D8$$SyntheticClass:0)
	at android.os.Handler.handleCallback(Handler.java:959)
	at android.os.Handler.dispatchMessage(Handler.java:100)
	at android.os.Looper.loopOnce(Looper.java:232)
	at android.os.Looper.loop(Looper.java:317)
	at android.app.ActivityThread.main(ActivityThread.java:8705)
	at java.lang.reflect.Method.invoke(Native Method)
	at com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)
	at com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)
```

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey
- monkey-101.txt: 8000 events injected; ends: ## Network stats: elapsed time=131160ms (0ms mobile, 0ms wifi, 131160ms not connected) | // Monkey finished | exit 0

monkey-202.txt CRASH com.anjy.atlas
```
// Short Msg: java.lang.NullPointerException
// Long Msg: java.lang.NullPointerException: Attempt to invoke interface method 'void android.view.ScrollCaptureCallback.onScrollCaptureStart(android.view.ScrollCaptureSession, android.os.CancellationSignal, java.lang.Runnable)' on a null object reference
// Build Label: google/sdk_gphone64_x86_64/emu64xa:15/AE3A.240806.043/12960925:userdebug/dev-keys
// Build Changelist: 12960925
// Build Time: 1737651906000
// java.lang.NullPointerException: Attempt to invoke interface method 'void android.view.ScrollCaptureCallback.onScrollCaptureStart(android.view.ScrollCaptureSession, android.os.CancellationSignal, java.lang.Runnable)' on a null object reference
// 	at android.view.ScrollCaptureConnection.lambda$startCapture$0(ScrollCaptureConnection.java:118)
// 	at android.view.ScrollCaptureConnection.$r8$lambda$kfVYrIYw_PJpJs1N9YAU-hCOJTw(Unknown Source:0)
// 	at android.view.ScrollCaptureConnection$$ExternalSyntheticLambda6.run(D8$$SyntheticClass:0)
// 	at android.os.Handler.handleCallback(Handler.java:959)
// 	at android.os.Handler.dispatchMessage(Handler.java:100)
// 	at android.os.Looper.loopOnce(Looper.java:232)
// 	at android.os.Looper.loop(Looper.java:317)
// 	at android.app.ActivityThread.main(ActivityThread.java:8705)
// 	at java.lang.reflect.Method.invoke(Native Method)
// 	at com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)
// 	at com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)
// 
```
- monkey-202.txt: 8000 events injected; ends: ## Network stats: elapsed time=118190ms (0ms mobile, 0ms wifi, 118190ms not connected) | // Monkey finished | exit 0

## Crawler events (0)

## Atlas's error lines (52, 9 kinds)
- ×12 12-22 09:53:05.054 [com.anjy.atlas] ImeBackDispatcher: Ime callback not found. Ignoring unregisterReceivedCallback. callbackId: 30846746
- ×10 12-22 09:53:00.873 [com.anjy.atlas] FrameTracker: force finish cuj, time out: J<IME_INSETS_SHOW_ANIMATION::0@0@com.anjy.atlas>
- ×10 12-22 09:53:27.410 [com.anjy.atlas] FrameTracker: force finish cuj, time out: J<IME_INSETS_HIDE_ANIMATION::1@0@com.anjy.atlas>
- ×4 12-22 09:52:31.314 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[MainActivity]#0) as ready
- ×4 12-22 09:52:31.325 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[MainActivity]#1) as ready
- ×3 12-22 09:52:30.735 [com.anjy.atlas] AtlasOrb: orb renderer
- ×3 12-22 09:52:30.735 [com.anjy.atlas] AtlasOrb: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×3 12-22 09:52:30.735 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.setup(OrbGl.kt:259)
- ×3 12-22 09:52:30.735 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.run(OrbGl.kt:199)

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 4, 'max': 153, 'over_30': 4}

## Dropbox: {'data_app_crash': 1}
