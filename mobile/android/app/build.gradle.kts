// The Ferris IDEA Android app (ADR-0029, SPEC-0326): Jetpack Compose over the Rust core.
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

// A debug build is signed only with a throwaway key that scripts/build-mobile.sh makes in a temp
// folder, never with the shared ~/.android/debug.keystore. The release APK stays unsigned.
val throwawayStore: String? = providers.environmentVariable("FERRIS_IDEA_ANDROID_STORE").orNull
val throwawayPassword: String? = providers.environmentVariable("FERRIS_IDEA_ANDROID_STORE_PASSWORD").orNull

android {
    namespace = "dev.ferrisidea.mobile"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.ferrisidea.mobile"
        // 28: Keystore keys that need an unlocked device (KeystoreVault).
        minSdk = 28
        targetSdk = 35
        versionCode = 1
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
    }

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("debug")
        }
        release {
            signingConfig = null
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
