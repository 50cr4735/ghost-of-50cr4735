import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Sürüm numarası tek yerde: gui/tauri.conf.json
val surum = Regex("\"version\":\\s*\"([0-9.]+)\"").find(file("../../tauri.conf.json").readText())!!.groupValues[1]

android {
    namespace = "com.mokoko.app"
    compileSdk = 36
    buildToolsVersion = "35.0.0"
    defaultConfig {
        applicationId = "com.mokoko.app"
        minSdk = 28
        targetSdk = 36
        versionName = surum
        versionCode = surum.split('.').map { it.toInt() }.let { (a, b, c) -> a * 10000 + b * 100 + c }
    }
    signingConfigs {
        // Yayın anahtarı depoda değildir: GOS_ANAHTAR_DOSYA ve GOS_ANAHTAR_PAROLA ortam değişkenleriyle verilir.
        System.getenv("GOS_ANAHTAR_DOSYA")?.let { d ->
            create("yayin") {
                storeFile = file(d)
                storePassword = System.getenv("GOS_ANAHTAR_PAROLA")
                keyAlias = "gos"
                keyPassword = System.getenv("GOS_ANAHTAR_PAROLA")
            }
        }
    }
    buildTypes {
        release {
            isDebuggable = System.getenv("GOS_DENEME") != null // yalnızca denerken: sayfa hata ayıklaması, `run-as`
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-tauri.pro", "src/main/java/com/mokoko/app/uretilen/proguard-wry.pro", "proguard.pro")
            signingConfig = signingConfigs.findByName("yayin") ?: signingConfigs.getByName("debug")
        }
    }
    packaging {
        // Kitaplık APK'da sıkıştırılır: indirilen dosya küçük olur (telefonda kurulurken açılır).
        jniLibs.useLegacyPackaging = true
        resources.excludes += setOf("META-INF/*.version", "META-INF/LICENSE*", "META-INF/NOTICE*", "META-INF/*.kotlin_module", "kotlin/**", "DebugProbesKt.bin")
    }
    // Kitaplıkların 80 dildeki yazılarından yalnızca uygulamanın dilleri
    androidResources.localeFilters += setOf("tr", "en", "de", "ru", "zh")
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
    buildFeatures.buildConfig = true // wry kullanıyor
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    lint {
        checkReleaseBuilds = false
        disable += setOf("MissingTranslation", "ExpiredTargetSdkVersion")
    }
}

kotlin.compilerOptions.jvmTarget = JvmTarget.JVM_17

dependencies {
    // Tauri, kullanmadığı Material kitaplığını da ister
    implementation(project(":tauri-android")) { exclude(group = "com.google.android.material") }
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.lifecycle:lifecycle-process:2.9.2")
    implementation("androidx.webkit:webkit:1.14.0")
}
