import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

android {
    compileSdk = 37
    namespace = "com.rmusic.stream"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "com.rmusic.stream"
        minSdk = 26
        targetSdk = 37
        versionCode = 6017
        versionName = "0.6.0"
    }

    signingConfigs {
        create("release") {
            val ksProps = Properties().apply {
                val f = file("keystore.properties")
                if (f.exists()) f.inputStream().use { load(it) }
            }
            val ksFile = file(ksProps.getProperty("storeFile", "rmusic-release.jks"))
            val ksPass = ksProps.getProperty("storePassword") ?: System.getenv("RMUSIC_KEYSTORE_PASSWORD")
            val kAlias = ksProps.getProperty("keyAlias") ?: System.getenv("RMUSIC_KEY_ALIAS")
            val kPass = ksProps.getProperty("keyPassword") ?: System.getenv("RMUSIC_KEY_PASSWORD") ?: ksPass
            if (ksFile.exists() && !ksPass.isNullOrBlank() && !kAlias.isNullOrBlank()) {
                storeFile = ksFile
                storePassword = ksPass
                keyAlias = kAlias
                keyPassword = kPass
            }
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }

    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = false
            isMinifyEnabled = false
        }
        getByName("release") {
            val relConfig = signingConfigs.findByName("release")
            signingConfig = if (relConfig?.storeFile?.exists() == true) relConfig else signingConfigs.getByName("debug")
            isMinifyEnabled = false
            isShrinkResources = false
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))
