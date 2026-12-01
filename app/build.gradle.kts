plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.jetbrains.kotlin.android)
}

android {
    namespace = "com.anjy.atlas"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.anjy.atlas"
        minSdk = 33
        targetSdk = 35
        versionCode = 25
        versionName = "0.11.4"
        ndk {
            abiFilters += listOf("arm64-v8a")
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
    into(changelogAssets)
}
android.sourceSets.getByName("main").assets.srcDir(changelogAssets)
tasks.named("preBuild") { dependsOn(copyChangelog) }
tasks.matching { it.name.endsWith("Assets") && it.name != "copyChangelog" }.configureEach { dependsOn(copyChangelog) }

// >>> rust core (docs/rewrite/ARCHITECTURE.md, section 3.2). Phase 0: the Rust core is built for this computer and its
// generated Kotlin bindings join the unit tests only, so RustCoreTest runs every consent case through Rust and Crew.kt
// side by side. Nothing here reaches the APK: no task of an app build depends on these (packaging the .so with
// cargo-ndk is phase 1). Needs cargo on the PATH for unit tests; rust/rust-toolchain.toml pins the compiler.
val rustDir = rootProject.file("rust")
val rustExe = if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""
val rustHostLib = rustDir.resolve("target/debug/" + System.mapLibraryName("atlas_ffi"))
val uniffiKotlinDir = layout.buildDirectory.dir("generated/uniffi/kotlin")
val rustHostBuild by tasks.registering(Exec::class) {
    group = "rust"
    description = "Builds the Rust core (atlas-ffi) and its Kotlin generator for this computer."
    workingDir = rustDir
    commandLine("cargo", "build", "--locked", "-p", "atlas-ffi", "--features", "bindgen")
    inputs.files(fileTree(rustDir) { include("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/**"); exclude("target/**") })
    outputs.file(rustHostLib)
}
val uniffiKotlin by tasks.registering(Exec::class) {
    group = "rust"
    description = "Generates the Kotlin bindings of the Rust core (package com.anjy.atlas.rust) for the unit tests."
    dependsOn(rustHostBuild)
    val out = uniffiKotlinDir.get().asFile
    workingDir = rustDir
    commandLine(rustDir.resolve("target/debug/uniffi-bindgen$rustExe").path, "generate", "--library", rustHostLib.path,
        "--language", "kotlin", "--no-format", "--out-dir", out.path)
    inputs.file(rustHostLib)
    outputs.dir(out)
}
android.sourceSets.getByName("test").java.srcDir(uniffiKotlinDir)
tasks.matching { it.name.endsWith("UnitTestKotlin") }.configureEach { dependsOn(uniffiKotlin) }
tasks.withType<Test>().configureEach {
    dependsOn(rustHostBuild)
    // the generated bindings load the library from here (UniFFI's override), not from the APK's jniLibs
    systemProperty("uniffi.component.atlas_ffi.libraryOverride", rustHostLib.path)
}

dependencies {
    implementation(project(":lib"))
    implementation(libs.kotlinx.coroutines.android)
    // "Hey Atlas": Vosk, offline speech recognition (Apache 2.0). Its model is added to the assets by CI.
    implementation("com.alphacephei:vosk-android:0.3.75")
    implementation("net.java.dev.jna:jna:5.18.1@aar")
    // >>> email (Email.kt): IMAP and SMTP. JavaMail's Android build (EPL 2.0 / GPL-2.0 with Classpath Exception), about 0.7 MB
    implementation("com.sun.mail:android-mail:1.6.7")
    implementation("com.sun.mail:android-activation:1.6.7")
    testImplementation(libs.junit)
    // the real org.json for JVM unit tests (Android's copy is only a stub off the phone)
    testImplementation("org.json:json:20240303")
    // JNA as a plain jar for the JVM unit tests: the aar above carries Android's native dispatch libraries only
    testImplementation("net.java.dev.jna:jna:5.18.1@jar")
}
