plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.jetbrains.kotlin.android)
}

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
        versionCode = 27
        versionName = "0.11.6"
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
}
