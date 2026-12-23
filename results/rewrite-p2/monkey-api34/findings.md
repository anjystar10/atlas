# Deep test — monkey

abi: x86_64,arm64-v8a
sdk: 34
release: 14
tz: Africa/Lagos
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=30 minSdk=33 targetSdk=35
    versionName=0.12.1

Atlas processes seen: ['com.anjy.atlas']

## Crashes (2)

12-22 00:46:46.338  (×1)
```
FATAL EXCEPTION: main
Process: com.anjy.atlas, PID: 4623
java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=180882000000, downTime=180875000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-867019462}
	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
	at android.view.MotionEvent.getY(MotionEvent.java:2667)
	at android.widget.ScrollView.onTouchEvent(ScrollView.java:913)
	at android.view.View.dispatchTouchEvent(View.java:15655)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3114)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2787)
	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:490)
	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1904)
	at android.app.Activity.dispatchTouchEvent(Activity.java:4377)
	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:448)
	at android.view.View.dispatchPointerEvent(View.java:15919)
	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7021)
	at android.view.ViewRootImpl$ViewPostImeInputStage.onProcess(ViewRootImpl.java:6815)
```

12-22 00:46:57.880  (×1)
```
FATAL EXCEPTION: main
Process: com.anjy.atlas, PID: 6602
java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=203.385, y[0]=297.455, toolType[0]=UNKNOWN, id[1]=1, x[1]=171.279, y[1]=434.868, toolType[1]=UNKNOWN, pointerCount=2, eventTime=192420000000, downTime=192414000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-183650062}
	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
	at android.view.MotionEvent.getY(MotionEvent.java:2667)
	at android.widget.ScrollView.onTouchEvent(ScrollView.java:913)
	at android.view.View.dispatchTouchEvent(View.java:15655)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3114)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2787)
	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:490)
	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1904)
	at android.app.Activity.dispatchTouchEvent(Activity.java:4377)
	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:448)
	at android.view.View.dispatchPointerEvent(View.java:15919)
	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7021)
	at android.view.ViewRootImpl$ViewPostImeInputStage.onProcess(ViewRootImpl.java:6815)
```

## ANRs (0, traces 1)

anr/anr/anr_2026-12-22-00-45-23-480
```
"main" prio=5 tid=1 Native
  | group="main" sCount=1 ucsCount=0 flags=1 obj=0x72facf98 self=0x7a1cacc6c6f0
  | sysTid=842 nice=0 cgrp=foreground sched=0/0 handle=0x7a1ef6ac54f8
  | state=S schedstat=( 1471118363 8136870765 7904 ) utm=121 stm=25 core=1 HZ=100
  | stack=0x7ffd22939000-0x7ffd2293b000 stackSize=8188KB
  | held mutexes=
  native: #00 pc 0005db96  /apex/com.android.runtime/lib64/bionic/libc.so (syscall+22) (BuildId: fa337969c798946280caa45e2d71a2e7)
  native: #01 pc 003cf3eb  /apex/com.android.art/lib64/libart.so (art::ConditionVariable::WaitHoldingLocks+107) (BuildId: b6dc79e02101ea00827a35a55ab6597a)
  native: #02 pc 0091d90f  /apex/com.android.art/lib64/libart.so (artJniMethodEnd+431) (BuildId: b6dc79e02101ea00827a35a55ab6597a)
  native: #03 pc 003762e7  /apex/com.android.art/lib64/libart.so (art_jni_method_end+23) (BuildId: b6dc79e02101ea00827a35a55ab6597a)
  at android.os.MessageQueue.nativeWake(Native method)
  at android.os.MessageQueue.enqueueMessage(MessageQueue.java:598)
  - locked <0x0ce88e63> (a android.os.MessageQueue)
  at android.os.Handler.enqueueMessage(Handler.java:786)
  at android.os.Handler.sendMessageAtTime(Handler.java:735)
  at android.os.Handler.sendMessageDelayed(Handler.java:705)
  at android.os.Handler.post(Handler.java:435)
  at com.android.internal.jank.InteractionJankMonitor.postEventLogToWorkerThread(InteractionJankMonitor.java:1398)
  at com.android.internal.jank.InteractionJankMonitor.begin(InteractionJankMonitor.java:612)
  at com.android.systemui.shade.QuickSettingsController.beginJankMonitoring(go/retraceme 19693c2b0a8439b7183751b64d60893829dbf56dc1e08e0669fc0cfc55754948:24)
  at com.android.systemui.shade.NotificationPanelViewController.-$$Nest$mstartExpandMotion(go/retraceme 19693c2b0a8439b7183751b64d60893829dbf56dc1e08e0669fc0cfc55754948:19)
  at com.android.systemui.shade.NotificationPanelViewController$TouchHandler.onTouchEvent(go/retraceme 19693c2b0a8439b7183751b64d60893829dbf56dc1e08e0669fc0cfc55754948:281)
  at com.android.systemui.statusbar.phone.PhoneStatusBarViewController$PhoneStatusBarViewTouchHandler.onTouchEvent(go/retraceme 19693c2b0a8439b7183751b64d60893829dbf56dc1e08e0669fc0cfc55754948:146)
  at com.android.systemui.statusbar.phone.PhoneStatusBarView.onTouchEvent(go/retraceme 19693c2b0a8439b7183751b64d60893829dbf56dc1e08e0669fc0cfc55754948:40)
  at android.view.View.dispatchTouchEvent(View.java:15655)
  at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3114)
  at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2787)
  at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
  at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2744)
  at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
  at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2744)
  at com.android.systemui.statusbar.window.StatusBarWindowView.dispatchTouchEvent(go/retraceme 19693c2b0a8439b7183751b64d60893829dbf56dc1e08e0669fc0cf
```

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

monkey-101.txt NOT RESPONDING com.android.systemui
```

```

monkey-101.txt CRASH com.anjy.atlas
```
// Short Msg: java.lang.IllegalArgumentException
// Long Msg: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=180882000000, downTime=180875000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-867019462}
// Build Label: google/sdk_gphone64_x86_64/emu64xa:14/UE1A.230829.050/12077443:userdebug/dev-keys
// Build Changelist: 12077443
// Build Time: 1720722121000
// java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=180882000000, downTime=180875000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-867019462}
// 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
// 	at android.view.MotionEvent.getY(MotionEvent.java:2667)
// 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:913)
// 	at android.view.View.dispatchTouchEvent(View.java:15655)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3114)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2787)
// 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
```

monkey-101.txt CRASH com.anjy.atlas
```
// Short Msg: java.lang.IllegalArgumentException
// Long Msg: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=203.385, y[0]=297.455, toolType[0]=UNKNOWN, id[1]=1, x[1]=171.279, y[1]=434.868, toolType[1]=UNKNOWN, pointerCount=2, eventTime=192420000000, downTime=192414000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-183650062}
// Build Label: google/sdk_gphone64_x86_64/emu64xa:14/UE1A.230829.050/12077443:userdebug/dev-keys
// Build Changelist: 12077443
// Build Time: 1720722121000
// java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=203.385, y[0]=297.455, toolType[0]=UNKNOWN, id[1]=1, x[1]=171.279, y[1]=434.868, toolType[1]=UNKNOWN, pointerCount=2, eventTime=192420000000, downTime=192414000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-183650062}
// 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
// 	at android.view.MotionEvent.getY(MotionEvent.java:2667)
// 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:913)
// 	at android.view.View.dispatchTouchEvent(View.java:15655)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3114)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2787)
// 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2801)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3120)
```
- monkey-101.txt: 8000 events injected; ends: ## Network stats: elapsed time=152181ms (0ms mobile, 0ms wifi, 152181ms not connected) | // Monkey finished | exit 0
- monkey-202.txt: 8000 events injected; ends: ## Network stats: elapsed time=100872ms (0ms mobile, 0ms wifi, 100872ms not connected) | // Monkey finished | exit 0

## Crawler events (0)

## Atlas's error lines (149, 46 kinds)
- ×14 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3114)
- ×14 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2787)
- ×8 12-22 00:45:14.901 [com.anjy.atlas] ImeBackDispatcher: Ime callback not found. Ignoring unregisterReceivedCallback. callbackId: 83328838
- ×6 12-22 00:46:01.823 [com.anjy.atlas] FrameTracker: force finish cuj, time out: J<IME_INSETS_ANIMATION::1@0@com.anjy.atlas>
- ×6 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.deliver(ViewRootImpl.java:6229)
- ×5 12-22 00:44:41.737 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[MainActivity]#0) as ready
- ×5 12-22 00:44:41.737 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[MainActivity]#1) as ready
- ×4 12-22 00:44:40.801 [com.anjy.atlas] AtlasOrb: orb renderer
- ×4 12-22 00:44:40.801 [com.anjy.atlas] AtlasOrb: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×4 12-22 00:44:40.801 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.setup(OrbGl.kt:259)
- ×4 12-22 00:44:40.801 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.run(OrbGl.kt:199)
- ×4 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.onDeliverToNext(ViewRootImpl.java:6286)
- ×4 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.forward(ViewRootImpl.java:6252)
- ×4 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.apply(ViewRootImpl.java:6260)
- ×2 12-22 00:46:46.330 [com.anjy.atlas] InputEventReceiver: Exception dispatching input event.
- ×2 12-22 00:46:46.330 [com.anjy.atlas] MessageQueue-JNI: Exception in MessageQueue callback: handleReceiveCallback
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=180882000000, downTime=180875000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=-867019462}
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.MotionEvent.getY(MotionEvent.java:2667)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:913)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.View.dispatchTouchEvent(View.java:15655)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:490)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1904)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.app.Activity.dispatchTouchEvent(Activity.java:4377)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:448)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.View.dispatchPointerEvent(View.java:15919)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7021)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$ViewPostImeInputStage.onProcess(ViewRootImpl.java:6815)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$AsyncInputStage.forward(ViewRootImpl.java:6417)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$AsyncInputStage.apply(ViewRootImpl.java:6474)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl.deliverInputEvent(ViewRootImpl.java:9211)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl.doProcessInputEvents(ViewRootImpl.java:9162)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl.enqueueInputEvent(ViewRootImpl.java:9131)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$WindowInputEventReceiver.onInputEvent(ViewRootImpl.java:9337)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.InputEventReceiver.dispatchInputEvent(InputEventReceiver.java:267)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.MessageQueue.nativePollOnce(Native Method)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.MessageQueue.next(MessageQueue.java:335)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.Looper.loopOnce(Looper.java:162)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.Looper.loop(Looper.java:294)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at android.app.ActivityThread.main(ActivityThread.java:8177)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at java.lang.reflect.Method.invoke(Native Method)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:552)
- ×2 12-22 00:46:46.333 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.os.ZygoteInit.main(ZygoteInit.java:971)
- ×1 12-22 00:46:18.942 [com.anjy.atlas] RippleDrawable: The RippleDrawable.STYLE_PATTERNED animation is not supported for a non-hardware accelerated Canvas. Skipping animation.

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 12, 'max': 204, 'over_30': 12}

## Dropbox: {'data_app_crash': 1}
