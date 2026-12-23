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
