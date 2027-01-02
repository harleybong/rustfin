plugins {
    id("com.android.application")
}

android {
    namespace = "app.rustfin"
    compileSdk = 34

    defaultConfig {
        applicationId = "app.rustfin"
        minSdk = 26
        targetSdk = 34
        versionCode = 34
        versionName = "1.2.13"
        ndk {
            abiFilters += "arm64-v8a"
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
}

// A interface inteira é Rust com Slint; a biblioteca sai do cargo-ndk.
val skipRustBuild = (findProperty("skipRustBuild") as String?) == "true"
val buildRustArm64 = tasks.register<Exec>("buildRustArm64") {
    workingDir = rootProject.projectDir.parentFile.parentFile.parentFile
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "-o", "crates/rustfin-android/android/app/src/main/jniLibs",
        "build", "--release", "-p", "rustfin-android"
    )
    onlyIf { !skipRustBuild }
}
tasks.named("preBuild") {
    dependsOn(buildRustArm64)
}

dependencies {
    // Motor de reprodução controlado pelo Rust, cola em PlayerBridge.java.
    implementation("androidx.media3:media3-exoplayer:1.4.1")
    implementation("androidx.media3:media3-exoplayer-hls:1.4.1")
    implementation("androidx.core:core:1.8.0")
}
