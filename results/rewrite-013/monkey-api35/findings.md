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
