plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "io.github.honeyslatt.opium"
    compileSdk = 37
    buildToolsVersion = "36.1.0"

    defaultConfig {
        applicationId = "io.github.honeyslatt.opium"
        // Android 14: the first with bit-perfect USB audio.
        minSdk = 34
        targetSdk = 36
        // Up with each build that raises the version of a kept file (ADR-0087): Android then
        // refuses an older one over it.
        versionCode = 2
        versionName = "0.1.0"
        ndk { abiFilters += "arm64-v8a" }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // The debug key until the app has its own.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The JVM tests of `src/test/`, on JUnit 5.
    testOptions.unitTests.all { it.useJUnitPlatform() }

    // The Rust core and its Kotlin bindings, made by `../build-core.sh`.
    sourceSets["main"].kotlin.directories += "build/generated/uniffi"
    sourceSets["main"].jniLibs.directories += "build/generated/jniLibs"
}

dependencies {
    val compose = platform("androidx.compose:compose-bom:2026.09.00")
    implementation(compose)
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.media3:media3-exoplayer:1.11.1")
    implementation("androidx.media3:media3-exoplayer-hls:1.11.1")
    implementation("androidx.media3:media3-ui-compose:1.11.1")
    implementation("androidx.media3:media3-session:1.11.1")
    implementation("androidx.media3:media3-datasource-okhttp:1.11.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.0")
    implementation("io.coil-kt.coil3:coil-compose:3.6.3")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.6.3")
    // UniFFI's Kotlin bindings call the Rust library through JNA.
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    // Its version must be the one in Cargo.lock.
    implementation("org.rustls:rustls-platform-verifier:0.2.0")

    // For the JVM tests only, never in the APK: kotlin-test on JUnit 5, at the Kotlin
    // version the build compiles with (the Compose compiler plugin's, above).
    testImplementation("org.jetbrains.kotlin:kotlin-test-junit5:2.4.21")
}
