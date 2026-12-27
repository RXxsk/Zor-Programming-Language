plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Compila el motor Rust oficial para las ABI Android y lo empaqueta en el APK.
val zorNativeEngine = rootProject.projectDir.parentFile.resolve("native-engine")
val zorJniLibs = layout.projectDirectory.dir("src/main/jniLibs")
val buildZorNative by tasks.registering(Exec::class) {
    workingDir(rootProject.projectDir.parentFile.parentFile)
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a",
        "-t", "armeabi-v7a",
        "-t", "x86_64",
        "-o", zorJniLibs.asFile.absolutePath,
        "build",
        "--manifest-path", zorNativeEngine.resolve("Cargo.toml").absolutePath,
        "--release"
    )
    inputs.files(fileTree(zorNativeEngine) { exclude("target/**") })
    outputs.dir(zorJniLibs)
}

tasks.named("preBuild").configure {
    dependsOn(buildZorNative)
}

android {
    namespace = "dev.vambella.zorstudio"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.vambella.zorstudio"
        minSdk = 26
        targetSdk = 35
        versionCode = 2
        versionName = "0.2.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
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
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)
    androidTestImplementation(composeBom)

    implementation("androidx.activity:activity-compose:1.10.0")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")
    debugImplementation("androidx.compose.ui:ui-tooling")
    testImplementation("junit:junit:4.13.2")
}
