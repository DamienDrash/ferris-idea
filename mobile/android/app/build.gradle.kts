// The Ferris IDEA Android app (ADR-0029, SPEC-0326): Jetpack Compose over the Rust core.
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The app's version is the workspace's, so the daily minor version reaches the APK too.
val workspaceVersion: String =
    Regex("""(?m)^version = "([^"]+)"""")
        .find(rootDir.resolve("../../Cargo.toml").readText())
        ?.groupValues?.get(1)
        ?: error("no version in the workspace Cargo.toml")

// X.Y.Z becomes X*1000000 + Y*1000 + Z, so every daily version is a higher versionCode; the iOS
// build number is the same (scripts/release-ios.sh).
val workspaceVersionCode: Int = run {
    val (major, minor, patch) = Regex("""^(\d+)\.(\d+)\.(\d+)$""").find(workspaceVersion)
        ?.destructured?.toList()?.map(String::toInt)
        ?: error("workspace version $workspaceVersion is not X.Y.Z")
    require(minor < 1000 && patch < 1000) { "minor and patch must stay below 1000 for versionCode" }
    major * 1_000_000 + minor * 1_000 + patch
}

// A debug build is signed only with a throwaway key that scripts/build-mobile.sh makes in a temp
// folder, never with the shared ~/.android/debug.keystore.
val throwawayStore: String? = providers.environmentVariable("FERRIS_IDEA_ANDROID_STORE").orNull
val throwawayPassword: String? = providers.environmentVariable("FERRIS_IDEA_ANDROID_STORE_PASSWORD").orNull

// The release (upload) key, only for scripts/release-android.sh: from FERRIS_IDEA_ANDROID_RELEASE_*
// variables or a properties file whose path FERRIS_IDEA_ANDROID_RELEASE_PROPERTIES names. Neither
// the file nor the keystore may lie inside the repository. Without them the release stays unsigned.
val repositoryRoot: File = rootDir.resolve("../..").canonicalFile
fun outsideRepository(path: String, what: String): File {
    val file = File(path).canonicalFile
    require(!file.startsWith(repositoryRoot)) { "$what must lie outside the repository" }
    return file
}
val releaseProperties = Properties().apply {
    providers.environmentVariable("FERRIS_IDEA_ANDROID_RELEASE_PROPERTIES").orNull?.let { path ->
        outsideRepository(path, "FERRIS_IDEA_ANDROID_RELEASE_PROPERTIES").inputStream().use { load(it) }
    }
}
fun releaseSetting(variable: String, property: String): String? =
    providers.environmentVariable("FERRIS_IDEA_ANDROID_RELEASE_$variable").orNull
        ?: releaseProperties.getProperty(property)
val releaseStore: String? = releaseSetting("STORE", "storeFile")
val releaseAlias: String? = releaseSetting("ALIAS", "keyAlias")
val releaseStorePassword: String? = releaseSetting("STORE_PASSWORD", "storePassword")
val releaseKeyPassword: String? = releaseSetting("KEY_PASSWORD", "keyPassword") ?: releaseStorePassword
val releaseSigned = releaseStore != null && releaseAlias != null && releaseStorePassword != null

android {
    namespace = "dev.ferrisidea.mobile"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.ferrisidea.mobile"
        // 28: Keystore keys that need an unlocked device (KeystoreVault).
        minSdk = 28
        targetSdk = 35
        versionCode = workspaceVersionCode
        versionName = workspaceVersion
        ndk { abiFilters += "arm64-v8a" }
    }

    signingConfigs {
        getByName("debug") {
            if (throwawayStore != null && throwawayPassword != null) {
                storeFile = file(throwawayStore)
                storePassword = throwawayPassword
                keyAlias = "ferris-idea-throwaway"
                keyPassword = throwawayPassword
            } else {
                // Points nowhere, so a build outside the script fails instead of using a shared key.
                storeFile = file("missing-throwaway-key-use-scripts-build-mobile-sh.keystore")
            }
        }
        if (releaseSigned) {
            create("release") {
                storeFile = outsideRepository(releaseStore!!, "the release keystore")
                storePassword = releaseStorePassword
                keyAlias = releaseAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("debug")
        }
        release {
            signingConfig = if (releaseSigned) signingConfigs.getByName("release") else null
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    sourceSets {
        getByName("main") {
            kotlin.srcDir("../generated/kotlin")
            jniLibs.srcDir("../generated/jniLibs")
            // JetBrains Mono and its licence (SPEC-0382 behaviour 3), from scripts/build-mobile.sh.
            res.srcDir("../generated/res")
            assets.srcDir("../generated/assets")
            // CPython for the local mode (SPEC-0379), laid out by scripts/fetch-android-python.sh.
            jniLibs.srcDir("../generated/python/jniLibs")
            assets.srcDir("../generated/python/assets")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }

    buildFeatures {
        compose = true
        buildConfig = false
    }

    packaging {
        // Installed into the app's native-library folder (SPEC-0379): CPython and its extension
        // modules are loaded from there, so the app never writes executable code to its data.
        jniLibs { useLegacyPackaging = true }
        resources { excludes += "/META-INF/{AL2.0,LGPL2.1}" }
    }

    lint {
        abortOnError = true
        checkReleaseBuilds = true
    }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.17.0@aar")
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.6")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    implementation("androidx.compose.ui:ui:1.7.5")
    implementation("androidx.compose.foundation:foundation:1.7.5")
    implementation("androidx.compose.material3:material3:1.3.1")
    // The QR scanner (SPEC-0326 v4 behaviour 27): CameraX and ZXing core (Apache-2.0), no Play services.
    implementation("androidx.camera:camera-camera2:1.4.0")
    implementation("androidx.camera:camera-lifecycle:1.4.0")
    implementation("androidx.camera:camera-view:1.4.0")
    implementation("com.google.zxing:core:3.5.3")
    testImplementation("junit:junit:4.13.2")
}
