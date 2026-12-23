# Deep test — monkey

abi: x86_64,arm64-v8a
sdk: 35
release: 15
tz: Europe/London
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=30 minSdk=33 targetSdk=35
    versionName=0.12.1

Atlas processes seen: ['com.anjy.atlas']

## Crashes (3)

12-21 23:45:15.291  (×1)
```
FATAL EXCEPTION: main
Process: com.anjy.atlas, PID: 3337
java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=218.722, y[0]=516.049, toolType[0]=UNKNOWN, id[1]=1, x[1]=169.951, y[1]=84.6543, toolType[1]=UNKNOWN, pointerCount=2, eventTime=86919000000, downTime=86861000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xd4eb1d61}
	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
	at android.view.MotionEvent.getY(MotionEvent.java:2795)
	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
	at android.view.View.performOnTouchCallback(View.java:16447)
	at android.view.View.dispatchTouchEvent(View.java:16404)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:458)
	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1980)
	at android.app.Activity.dispatchTouchEvent(Activity.java:4533)
	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:416)
	at android.view.View.dispatchPointerEvent(View.java:16729)
	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7947)
```

12-21 23:46:31.567  (×1)
```
FATAL EXCEPTION: main
Process: com.anjy.atlas, PID: 4064
java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=163269000000, downTime=163263000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfb64475d}
	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
	at android.view.MotionEvent.getY(MotionEvent.java:2795)
	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
	at android.view.View.performOnTouchCallback(View.java:16447)
	at android.view.View.dispatchTouchEvent(View.java:16404)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:458)
	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1980)
	at android.app.Activity.dispatchTouchEvent(Activity.java:4533)
	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:416)
	at android.view.View.dispatchPointerEvent(View.java:16729)
	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7947)
```

12-21 23:49:14.576  (×1)
```
FATAL EXCEPTION: main
Process: com.anjy.atlas, PID: 5178
java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=320, y[0]=385.834, toolType[0]=UNKNOWN, id[1]=1, x[1]=45.9297, y[1]=25.3994, toolType[1]=UNKNOWN, pointerCount=2, eventTime=326280000000, downTime=326274000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfcc96573}
	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
	at android.view.MotionEvent.getY(MotionEvent.java:2795)
	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
	at android.view.View.performOnTouchCallback(View.java:16447)
	at android.view.View.dispatchTouchEvent(View.java:16404)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:458)
	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1980)
	at android.app.Activity.dispatchTouchEvent(Activity.java:4533)
	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:416)
	at android.view.View.dispatchPointerEvent(View.java:16729)
	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7947)
```

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

monkey-101.txt CRASH com.anjy.atlas
```
// Short Msg: java.lang.IllegalArgumentException
// Long Msg: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=218.722, y[0]=516.049, toolType[0]=UNKNOWN, id[1]=1, x[1]=169.951, y[1]=84.6543, toolType[1]=UNKNOWN, pointerCount=2, eventTime=86919000000, downTime=86861000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xd4eb1d61}
// Build Label: google/sdk_gphone64_x86_64/emu64xa:15/AE3A.240806.043/12960925:userdebug/dev-keys
// Build Changelist: 12960925
// Build Time: 1737651906000
// java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=218.722, y[0]=516.049, toolType[0]=UNKNOWN, id[1]=1, x[1]=169.951, y[1]=84.6543, toolType[1]=UNKNOWN, pointerCount=2, eventTime=86919000000, downTime=86861000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xd4eb1d61}
// 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
// 	at android.view.MotionEvent.getY(MotionEvent.java:2795)
// 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
// 	at android.view.View.performOnTouchCallback(View.java:16447)
// 	at android.view.View.dispatchTouchEvent(View.java:16404)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
// 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
```

monkey-101.txt CRASH com.anjy.atlas
```
// Short Msg: java.lang.IllegalArgumentException
// Long Msg: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=163269000000, downTime=163263000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfb64475d}
// Build Label: google/sdk_gphone64_x86_64/emu64xa:15/AE3A.240806.043/12960925:userdebug/dev-keys
// Build Changelist: 12960925
// Build Time: 1737651906000
// java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=250.481, y[0]=498.79, toolType[0]=UNKNOWN, id[1]=1, x[1]=287.994, y[1]=490.389, toolType[1]=UNKNOWN, pointerCount=2, eventTime=163269000000, downTime=163263000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfb64475d}
// 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
// 	at android.view.MotionEvent.getY(MotionEvent.java:2795)
// 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
// 	at android.view.View.performOnTouchCallback(View.java:16447)
// 	at android.view.View.dispatchTouchEvent(View.java:16404)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
// 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
```
- monkey-101.txt: 8000 events injected; ends: ## Network stats: elapsed time=140375ms (0ms mobile, 0ms wifi, 140375ms not connected) | // Monkey finished | exit 0

monkey-202.txt CRASH com.anjy.atlas
```
// Short Msg: java.lang.IllegalArgumentException
// Long Msg: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=320, y[0]=385.834, toolType[0]=UNKNOWN, id[1]=1, x[1]=45.9297, y[1]=25.3994, toolType[1]=UNKNOWN, pointerCount=2, eventTime=326280000000, downTime=326274000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfcc96573}
// Build Label: google/sdk_gphone64_x86_64/emu64xa:15/AE3A.240806.043/12960925:userdebug/dev-keys
// Build Changelist: 12960925
// Build Time: 1737651906000
// java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=320, y[0]=385.834, toolType[0]=UNKNOWN, id[1]=1, x[1]=45.9297, y[1]=25.3994, toolType[1]=UNKNOWN, pointerCount=2, eventTime=326280000000, downTime=326274000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfcc96573}
// 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
// 	at android.view.MotionEvent.getY(MotionEvent.java:2795)
// 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
// 	at android.view.View.performOnTouchCallback(View.java:16447)
// 	at android.view.View.dispatchTouchEvent(View.java:16404)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
// 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
// 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3122)
// 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2803)
```
- monkey-202.txt: 8000 events injected; ends: ## Network stats: elapsed time=117779ms (0ms mobile, 0ms wifi, 117779ms not connected) | // Monkey finished | exit 0

## Crawler events (0)

## Atlas's error lines (245, 49 kinds)
- ×21 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewGroup.dispatchTransformedTouchEvent(ViewGroup.java:3116)
- ×21 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewGroup.dispatchTouchEvent(ViewGroup.java:2789)
- ×18 12-21 23:49:00.152 [com.anjy.atlas] SpannableStringBuilder: SPAN_EXCLUSIVE_EXCLUSIVE spans cannot have a zero length
- ×14 12-21 23:46:00.638 [com.anjy.atlas] FrameTracker: force finish cuj, time out: J<IME_INSETS_SHOW_ANIMATION::0@0@com.anjy.atlas>
- ×14 12-21 23:46:19.990 [com.anjy.atlas] ImeBackDispatcher: Ime callback not found. Ignoring unregisterReceivedCallback. callbackId: 158563869
- ×10 12-21 23:45:52.315 [com.anjy.atlas] FrameTracker: force finish cuj, time out: J<IME_INSETS_HIDE_ANIMATION::1@0@com.anjy.atlas>
- ×9 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.deliver(ViewRootImpl.java:7106)
- ×6 12-21 23:44:40.907 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[MainActivity]#0) as ready
- ×6 12-21 23:44:40.918 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[MainActivity]#1) as ready
- ×6 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.onDeliverToNext(ViewRootImpl.java:7163)
- ×6 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.forward(ViewRootImpl.java:7129)
- ×6 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$InputStage.apply(ViewRootImpl.java:7137)
- ×3 12-21 23:44:40.660 [com.anjy.atlas] AtlasOrb: orb renderer
- ×3 12-21 23:44:40.660 [com.anjy.atlas] AtlasOrb: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×3 12-21 23:44:40.660 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.setup(OrbGl.kt:259)
- ×3 12-21 23:44:40.660 [com.anjy.atlas] AtlasOrb: 	at com.anjy.atlas.GlOrbView$Renderer.run(OrbGl.kt:199)
- ×3 12-21 23:45:15.253 [com.anjy.atlas] InputEventReceiver: Exception dispatching input event.
- ×3 12-21 23:45:15.253 [com.anjy.atlas] MessageQueue-JNI: Exception in MessageQueue callback: handleReceiveCallback
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.MotionEvent.nativeGetAxisValue(Native Method)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.MotionEvent.getY(MotionEvent.java:2795)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.widget.ScrollView.onTouchEvent(ScrollView.java:941)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.View.performOnTouchCallback(View.java:16447)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.View.dispatchTouchEvent(View.java:16404)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.anjy.atlas.SwipeScrollView.dispatchTouchEvent(stoa_Views.kt:253)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.policy.DecorView.superDispatchTouchEvent(DecorView.java:458)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.policy.PhoneWindow.superDispatchTouchEvent(PhoneWindow.java:1980)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.app.Activity.dispatchTouchEvent(Activity.java:4533)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.anjy.atlas.MainActivity.dispatchTouchEvent(MainActivity.kt:650)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.policy.DecorView.dispatchTouchEvent(DecorView.java:416)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.View.dispatchPointerEvent(View.java:16729)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$ViewPostImeInputStage.processPointerEvent(ViewRootImpl.java:7947)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$ViewPostImeInputStage.onProcess(ViewRootImpl.java:7710)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$AsyncInputStage.forward(ViewRootImpl.java:7295)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$AsyncInputStage.apply(ViewRootImpl.java:7352)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl.deliverInputEvent(ViewRootImpl.java:10214)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl.doProcessInputEvents(ViewRootImpl.java:10165)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl.enqueueInputEvent(ViewRootImpl.java:10134)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.ViewRootImpl$WindowInputEventReceiver.onInputEvent(ViewRootImpl.java:10356)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.view.InputEventReceiver.dispatchInputEvent(InputEventReceiver.java:295)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.MessageQueue.nativePollOnce(Native Method)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.MessageQueue.next(MessageQueue.java:346)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.Looper.loopOnce(Looper.java:189)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.os.Looper.loop(Looper.java:317)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at android.app.ActivityThread.main(ActivityThread.java:8705)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at java.lang.reflect.Method.invoke(Native Method)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.os.RuntimeInit$MethodAndArgsCaller.run(RuntimeInit.java:580)
- ×3 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: 	at com.android.internal.os.ZygoteInit.main(ZygoteInit.java:886)
- ×2 12-21 23:45:15.284 [com.anjy.atlas] MessageQueue-JNI: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=218.722, y[0]=516.049, toolType[0]=UNKNOWN, id[1]=1, x[1]=169.951, y[1]=84.6543, toolType[1]=UNKNOWN, pointerCount=2, eventTime=86919000000, downTime=86861000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xd4eb1d61}
- ×1 12-21 23:49:14.575 [com.anjy.atlas] MessageQueue-JNI: java.lang.IllegalArgumentException: invalid pointerIndex -1 for MotionEvent { action=POINTER_UP(1), id[0]=0, x[0]=320, y[0]=385.834, toolType[0]=UNKNOWN, id[1]=1, x[1]=45.9297, y[1]=25.3994, toolType[1]=UNKNOWN, pointerCount=2, eventTime=326280000000, downTime=326274000000, deviceId=-1, source=TOUCHSCREEN, displayId=0, eventId=0xfcc96573}

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 2, 'max': 135, 'over_30': 2}

## Dropbox: {'data_app_crash': 1}
