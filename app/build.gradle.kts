import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.security.MessageDigest

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.jetbrains.kotlin.android)
}

// >>> rust core: the ABIs the APK carries. arm64-v8a always (the user's phone); CI's emulator jobs add x86_64 with
// -Patlas.abis=arm64-v8a,x86_64 so the emulator runs the core natively instead of through ARM translation.
val atlasAbis: List<String> = (project.findProperty("atlas.abis") as String?)
    ?.split(',')?.map { it.trim() }?.filter { it.isNotEmpty() } ?: listOf("arm64-v8a")

android {
    namespace = "com.anjy.atlas"
    compileSdk = 36
    // The NDK CI installs (same as llama.cpp's module). Without it Gradle can't strip native libraries and ships
    // ~187 MB of debug info inside the APK ("Unable to strip the following libraries").
    ndkVersion = "29.0.13113456"

    defaultConfig {
        applicationId = "com.anjy.atlas"
        minSdk = 33
        targetSdk = 35
        versionCode = 37   // (0.12.7 is 36)
        versionName = "0.13.0"
        // the emulator's checks (src/androidTest, their own APK: nothing of them is in Atlas). Android's build keeps one
        // runner per test APK: this one runs the bots' file tools and taps, or, with "-e set https" and "-e set touch",
        // Rust's HTTPS and the two-finger swipe
        testInstrumentationRunner = "com.anjy.atlas.FilesOnDevice"
        ndk {
            abiFilters += atlasAbis
        }
    }

    // One fixed key for every build, so each new APK installs over the last one instead of being refused.
    signingConfigs {
        getByName("debug") {
            // The key lives in the repository only encrypted (signing/atlas.jks.enc); the build decrypts it with the
            // ATLAS_KEYSTORE_PASSWORD secret. Same key as always, so every APK still installs over the last one.
            storeFile = rootProject.file("signing/atlas.jks")
            val pass = System.getenv("ATLAS_KEYSTORE_PASSWORD") ?: ""
            storePassword = pass
            keyAlias = "atlas"
            keyPassword = pass
        }
    }

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("debug")
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging {
        jniLibs { useLegacyPackaging = true }
        // >>> email: JavaMail ships its licence files under the same names as other libraries
        resources { excludes += setOf("META-INF/LICENSE.md", "META-INF/NOTICE.md", "META-INF/LICENSE.txt", "META-INF/NOTICE.txt") }
    }
}

kotlin {
    jvmToolchain(17)
}

// >>> self-awareness: CHANGELOG.json (repo root) goes into the APK's assets, so Atlas knows what changed in each version
val changelogAssets = layout.buildDirectory.dir("generated/changelog")
val copyChangelog by tasks.registering(Copy::class) {
    from(rootProject.file("CHANGELOG.json"))
    from(rootProject.file("tools/voices.json"))   // the free voices to download (VoiceStore.kt); the PC app reads the same file
    from(rootProject.file("tools/voice-samples")) { into("voice-samples") }   // a few seconds of each, to hear before downloading (0.5 MB)
    into(changelogAssets)
}
android.sourceSets.getByName("main").assets.srcDir(changelogAssets)
// the stand-in download server, used by the tests on the computer and on the emulator
for (set in listOf("test", "androidTest")) android.sourceSets.getByName(set).java.srcDir("src/sharedTest/java")
tasks.named("preBuild") { dependsOn(copyChangelog) }
tasks.matching { it.name.endsWith("Assets") && it.name != "copyChangelog" }.configureEach { dependsOn(copyChangelog) }

// >>> rust core (docs/rewrite/ARCHITECTURE.md, section 3.2). The app calls the shared rules in Rust (RustCore.kt): the
// core is built for the phone with cargo-ndk into build/rustJniLibs (libatlas_ffi.so with symbols; the APK packages a
// fully stripped copy from build/rustApkLibs), and its Kotlin bindings (package com.anjy.atlas.rust) are generated
// from a host build of the same crate.
// The unit tests load that host build instead (UniFFI's library override). Needs cargo on the PATH; building the APK
// also needs cargo-ndk and the Android Rust targets (build.yml installs them). rust/rust-toolchain.toml pins Rust.
val rustDir = rootProject.file("rust")
val rustExe = if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""
val rustHostLib = rustDir.resolve("target/debug/" + System.mapLibraryName("atlas_ffi"))
val uniffiKotlinDir = layout.buildDirectory.dir("generated/uniffi/kotlin")
val rustJniDir = layout.buildDirectory.dir("rustJniLibs")
val rustSources = fileTree(rustDir) { include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/**"); exclude("target/**") }
// The NDK the core is built and stripped with: always the one pinned above (android.ndkVersion, which AGP finds in the
// SDK's ndk/ folder), never whatever the machine's ANDROID_NDK_HOME happens to name. GitHub's runners set that variable
// to their own default NDK (r27d), and until 0.12.1 it quietly won over the pin. Another NDK only when asked for by
// name, on the command line: ./gradlew :app:assembleDebug -Patlas.ndkHome=/path/to/ndk
val atlasNdkHome: Provider<String> = providers.gradleProperty("atlas.ndkHome").orElse(providers.provider { android.ndkDirectory.path })
/** The NDK's own version number, from its source.properties ("unknown" if it can't be read): the build log shows it. */
fun ndkRevision(dir: String): String = try {
    File(dir, "source.properties").readLines().firstOrNull { it.trim().startsWith("Pkg.Revision") }?.substringAfter('=')?.trim() ?: "unknown"
} catch (_: Exception) { "unknown" }
val rustHostBuild by tasks.registering(Exec::class) {
    group = "rust"
    description = "Builds the Rust core (atlas-ffi) and its Kotlin generator for this computer."
    workingDir = rustDir
    commandLine("cargo", "build", "--locked", "-p", "atlas-ffi", "--features", "bindgen")
    inputs.files(rustSources)
    outputs.file(rustHostLib)
}
val uniffiKotlin by tasks.registering(Exec::class) {
    group = "rust"
    description = "Generates the Kotlin bindings of the Rust core (package com.anjy.atlas.rust)."
    dependsOn(rustHostBuild)
    val out = uniffiKotlinDir.get().asFile
    workingDir = rustDir
    commandLine(rustDir.resolve("target/debug/uniffi-bindgen$rustExe").path, "generate", "--library", rustHostLib.path,
        "--language", "kotlin", "--no-format", "--out-dir", out.path)
    inputs.file(rustHostLib)
    outputs.dir(out)
}
val cargoNdk by tasks.registering(Exec::class) {
    group = "rust"
    description = "Builds libatlas_ffi.so for the APK's ABIs with cargo-ndk (the size-optimized 'phone' profile, with its symbol table)."
    val out = rustJniDir.get().asFile
    workingDir = rustDir
    commandLine(listOf("cargo", "ndk") + atlasAbis.flatMap { listOf("-t", it) } +
        listOf("-P", "33", "-o", out.path, "build", "--profile", "phone", "--locked", "-p", "atlas-ffi"))
    // the pinned NDK (atlasNdkHome), named to cargo-ndk explicitly so the runner's own ANDROID_NDK_HOME can't win;
    // the log line is the proof of which NDK built the library the APK carries
    doFirst {
        val ndk = atlasNdkHome.get()
        if (!File(ndk).isDirectory) throw GradleException("The NDK for the Rust core isn't at $ndk. Install ndk;${android.ndkVersion} with sdkmanager, or pass -Patlas.ndkHome=<an NDK folder>.")
        environment("ANDROID_NDK_HOME", ndk)
        environment("ANDROID_NDK_ROOT", ndk)
        logger.quiet("Atlas NDK: cargo-ndk builds libatlas_ffi.so with $ndk (NDK ${ndkRevision(ndk)}; pinned ${android.ndkVersion}" +
            (if (providers.gradleProperty("atlas.ndkHome").isPresent) ", overridden with -Patlas.ndkHome)" else ")"))
    }
    inputs.files(rustSources)
    inputs.property("abis", atlasAbis)
    outputs.dir(out)
}
// AGP's own strip (--strip-unneeded) keeps the symbol table; the APK gets the library with nothing but what it runs,
// and build/rustJniLibs keeps the symbols for crash reports (CI keeps it as an artefact, never in the APK)
abstract class StripRustLibs @javax.inject.Inject constructor(private val ops: org.gradle.process.ExecOperations) : DefaultTask() {
    @get:InputDirectory abstract val from: DirectoryProperty
    @get:OutputDirectory abstract val into: DirectoryProperty
    @get:Input abstract val strip: Property<String>
    @TaskAction fun run() {
        val src = from.get().asFile; val out = into.get().asFile
        logger.quiet("Atlas NDK: stripping libatlas_ffi.so with ${strip.get()}")
        out.deleteRecursively()
        src.walkTopDown().filter { it.isFile && it.name.endsWith(".so") }.forEach { so ->
            val dest = out.resolve(so.relativeTo(src).path).also { it.parentFile.mkdirs() }
            ops.exec { commandLine(strip.get(), "--strip-all", "-o", dest.path, so.path) }
        }
    }
}
val rustApkLibDir = layout.buildDirectory.dir("rustApkLibs")
val stripRustLibs by tasks.registering(StripRustLibs::class) {
    group = "rust"
    description = "Strips libatlas_ffi.so for the APK (all symbols) with the NDK's llvm-strip."
    dependsOn(cargoNdk)
    from.set(rustJniDir)
    into.set(rustApkLibDir)
    strip.set(providers.provider {
        val ndk = atlasNdkHome.get()   // the same pinned NDK as cargoNdk, never the environment's
        val os = System.getProperty("os.name")
        val host = when { os.startsWith("Windows") -> "windows-x86_64"; os.startsWith("Mac") -> "darwin-x86_64"; else -> "linux-x86_64" }
        "$ndk/toolchains/llvm/prebuilt/$host/bin/llvm-strip$rustExe"
    })
}
android.sourceSets.getByName("main").java.srcDir(uniffiKotlinDir)
android.sourceSets.getByName("main").jniLibs.srcDir(rustApkLibDir)
tasks.matching { it.name.startsWith("compile") && it.name.endsWith("Kotlin") }.configureEach { dependsOn(uniffiKotlin) }
tasks.matching { it.name.startsWith("merge") && it.name.endsWith("JniLibFolders") }.configureEach { dependsOn(stripRustLibs) }
tasks.withType<Test>().configureEach {
    // CI shows why a test failed (the assertion's message), not just where
    testLogging { events("failed"); exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
    dependsOn(rustHostBuild)
    // the generated bindings load the library from here (UniFFI's override), not from the APK's jniLibs
    systemProperty("uniffi.component.atlas_ffi.libraryOverride", rustHostLib.path)
    // No test reaches the internet, whatever it forgets to replace, and the task fails if one tried (R42). Java's requests go to a door that opens to nobody and
    // writes down who was asked for; Rust's are refused inside it (atlas-core http.rs), which writes to the same list. This machine stays within reach.
    val asked = layout.buildDirectory.file("netguard.txt").get().asFile
    environment("ATLAS_GUARD", "on"); environment("ATLAS_GUARD_LOG", asked.path)
    val door = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    for (p in listOf("http", "https")) { systemProperty("$p.proxyHost", "127.0.0.1"); systemProperty("$p.proxyPort", door.localPort.toString()) }
    systemProperty("http.nonProxyHosts", "localhost|127.*|[::1]")
    outputs.upToDateWhen { false }   // (the door's number is another one every time)
    doFirst {
        asked.parentFile.mkdirs(); asked.delete()
        Thread {
            while (!door.isClosed) try {
                door.accept().use { s ->
                    s.soTimeout = 2_000; val line = s.getInputStream().bufferedReader().readLine() ?: ""
                    // "CONNECT host:443 HTTP/1.1" or "GET http://host/… HTTP/1.1"
                    val host = line.substringAfter(' ').substringBefore(' ').substringAfter("://").substringBefore('/').substringBeforeLast(':').lowercase()
                    if (host.isNotEmpty() && !Regex("(.*\\.)?(invalid|test|example)|192\\.0\\.2\\..*").matches(host)) synchronized(door) { asked.appendText(host + "\n") }
                    s.getOutputStream().write("HTTP/1.1 403 Not in a test\r\nContent-Length: 0\r\n\r\n".toByteArray())
                }
            } catch (_: IOException) {}
        }.apply { isDaemon = true }.start()
    }
    doLast { door.close(); if (asked.exists() && asked.length() > 0) throw GradleException("A test tried to reach the internet: " + asked.readLines().distinct()) }
}

val onnxVersion = "1.31.1"
val onnxSha256 = "d4d50660300ed2c4f38ffdfd5ab5bfa3a22f995f282dda24f42ea3ea55467b49"
val onnxFile by configurations.creating { isTransitive = false }
dependencies { onnxFile("com.microsoft.onnxruntime:onnxruntime-android:$onnxVersion@aar") }
val checkOnnx by tasks.registering {
    group = "verification"
    description = "The speech engine from Maven is exactly the one that was looked at."
    val f = onnxFile; val want = onnxSha256
    inputs.files(f)
    doLast {
        val got = MessageDigest.getInstance("SHA-256").digest(f.singleFile.readBytes()).joinToString("") { "%02x".format(it) }
        if (got != want) throw GradleException("onnxruntime-android isn't the expected file: $got instead of $want")
    }
}
tasks.named("preBuild") { dependsOn(checkOnnx) }

dependencies {
    implementation(project(":lib"))
    implementation(libs.kotlinx.coroutines.android)
    // "Hey Atlas": Vosk, offline speech recognition (Apache 2.0). Its model is added to the assets by CI.
    implementation("com.alphacephei:vosk-android:0.3.75")
    implementation("net.java.dev.jna:jna:5.18.1@aar")
    // >>> email (Email.kt): IMAP and SMTP. JavaMail's Android build (EPL 2.0 / GPL-2.0 with Classpath Exception), about 0.7 MB
    implementation("com.sun.mail:android-mail:1.6.7")
    implementation("com.sun.mail:android-activation:1.6.7")
    // >>> voices on the phone (VoiceService.kt): ONNX Runtime, Microsoft's engine for models like George's (MIT). The same version
    // as on the PC: on ARM it makes George four to five times faster than 1.22 to 1.27 did (PHONE.md). Its Maven file is checked against the fingerprint below before anything is built with it.
    implementation("com.microsoft.onnxruntime:onnxruntime-android:$onnxVersion")
    testImplementation(libs.junit)
    // the real org.json for JVM unit tests (Android's copy is only a stub off the phone)
    testImplementation("org.json:json:20240303")
    // JNA as a plain jar for the JVM unit tests: the aar above carries Android's native dispatch libraries only
    testImplementation("net.java.dev.jna:jna:5.18.1@jar")
}
