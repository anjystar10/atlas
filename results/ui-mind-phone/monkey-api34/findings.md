# Deep test — monkey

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

## Atlas's error lines (12, 4 kinds)
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: drawing
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: java.lang.IllegalStateException: software graphics (Android Emulator OpenGL ES Translator (Google SwiftShader) Google (Google Inc.))
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.setup(MindGl.kt:170)
- ×3 12-23 22:37:58.298 [com.anjy.atlas] AtlasMind: 	at com.anjy.atlas.MindGl$Renderer.run(MindGl.kt:116)

## Exceptions printed to the log (0, 0 kinds)

## StrictMode (0)

## Leaks (0)

## Frames: {'count': 4, 'max': 57, 'over_30': 4}

## Dropbox: {'data_app_crash': 1}
