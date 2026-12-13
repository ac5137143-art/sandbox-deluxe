plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Нативный слой можно отключить для быстрой проверки самого APK-пайплайна:
//   gradle assembleDebug -PskipNative=true
val skipNative = (findProperty("skipNative") as String?)?.toBoolean() ?: false

android {
    namespace = "dev.sandbox"
    compileSdk = 34

    defaultConfig {
        applicationId = "dev.sandbox"
        minSdk = 26
        targetSdk = 34
        versionCode = 4
        versionName = "0.3.1"

        ndk {
            // Unisoc T612 — ARMv8.2-A: только 64-бит
            abiFilters += listOf("arm64-v8a")
        }
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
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

    composeOptions {
        // Пара к Kotlin 1.9.24
        kotlinCompilerExtensionVersion = "1.5.14"
    }

    // Настройки упаковки jniLibs намеренно не трогаем: манифест объявляет
    // android:extractNativeLibs="true", и менять это на ходу — лишний риск.
    packaging {
        resources.excludes += setOf(
            "/META-INF/{AL2.0,LGPL2.1}",
            "/META-INF/LICENSE*",
        )
    }

    if (!skipNative) {
        externalNativeBuild {
            cmake {
                path = file("src/main/cpp/CMakeLists.txt")
                version = "3.22.1"
            }
        }
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.02.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.8.2")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.7.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.7.3")
}
