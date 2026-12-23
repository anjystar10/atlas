# Deep test — crawl

abi: x86_64,arm64-v8a
sdk: 34
release: 14
tz: Africa/Lagos
translation: libndk_translation.so
Physical size: 320x640
Physical density: 160
    versionCode=33 minSdk=33 targetSdk=35
    versionName=0.12.4

Atlas processes seen: ['com.anjy.atlas']

## Crashes (0)

## ANRs (0, traces 0)

## Native crashes (0; known emulator SIGILL in the wake word engine: 0)

## Monkey

## Crawler events (0)

## Atlas's error lines (46, 10 kinds)
- ×10 12-23 22:38:17.756 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[MainActivity]#0) as ready
- ×10 12-23 22:38:17.757 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[MainActivity]#1) as ready
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: drawing
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.setup(MindGl.kt:170)
- ×5 12-23 22:37:49.389 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.run(MindGl.kt:116)
- ×2 12-23 22:41:35.121 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[AssistActivity]#4) as ready
- ×2 12-23 22:41:35.122 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[AssistActivity]#5) as ready
- ×1 12-23 22:41:13.435 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(wmsSync-VRI[AlarmActivity]#0) as ready
- ×1 12-23 22:41:13.437 [com.anjy.atlas] SurfaceSyncGroup: Failed to receive transaction ready in 1000ms. Marking SurfaceSyncGroup(VRI[AlarmActivity]#1) as ready

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 42, 'max': 99, 'over_30': 42}

## Dropbox: {'data_app_crash': 1}
