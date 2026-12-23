plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.oustery.terract"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.oustery.terract"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += listOf("arm64-v8a", "armeabi-v7a")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.activity.compose)

    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.graphics)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons.core)

    debugImplementation(libs.compose.ui.tooling)
}

// ---------------------------------------------------------------------------
// Native (Rust) build
//
// The Rust core (rust/) is compiled to libterract_core.so with cargo-ndk and
// dropped into src/main/jniLibs. Run:
//
//   ./gradlew cargoNdk :app:assembleDebug
//
// or simply `make native && make app` from the repository root.
// ---------------------------------------------------------------------------

val rustDir = rootProject.layout.projectDirectory.resolve("rust")
val jniLibsDir = layout.projectDirectory.resolve("src/main/jniLibs")

val cargoNdk = tasks.register("cargoNdk") {
    group = "build"
    description = "Compiles the Rust core (rust/) with cargo-ndk into src/main/jniLibs."
    inputs.dir(rustDir)
    outputs.dir(jniLibsDir)
    doLast {
        exec {
            workingDir = rustDir
            commandLine(
                "cargo", "ndk",
                "-t", "arm64-v8a",
                "-t", "armeabi-v7a",
                "-o", jniLibsDir.absolutePath,
                "build", "--release"
            )
        }
    }
}
