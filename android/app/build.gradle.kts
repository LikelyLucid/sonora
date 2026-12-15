plugins {
    id("com.android.application")
}

android {
    namespace = "dev.sonora.android"
    compileSdk = 34

    defaultConfig {
        applicationId = "dev.sonora.android"
        minSdk = 26
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += providers.gradleProperty("sonoraAbis").orElse("arm64-v8a,x86_64").get().split(",")
        }

        manifestPlaceholders["nativeLibraryName"] = "sonora_android"
    }

    buildTypes {
        debug {
            isDebuggable = true
            isJniDebuggable = true
        }
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("src/main/jniLibs")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
            keepDebugSymbols += listOf(
                "*/arm64-v8a/libsonora_android.so",
                "*/x86_64/libsonora_android.so"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        abortOnError = false
        checkReleaseBuilds = false
    }
}

// Match the JVM verifier to the Android component selected by Cargo.
val lock = rootProject.file("../Cargo.lock").readLines()
val verifier = lock.indexOf("name = \"rustls-platform-verifier-android\"")
check(verifier >= 0) { "Missing rustls-platform-verifier-android in Cargo.lock" }
val verifierVersion = lock[verifier + 1].substringAfter('"').substringBefore('"')
dependencies {
    implementation("org.rustls:rustls-platform-verifier:$verifierVersion")
    implementation("org.jetbrains.kotlin:kotlin-stdlib:2.1.21")
}
