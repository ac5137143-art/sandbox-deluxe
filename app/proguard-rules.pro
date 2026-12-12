# JNI-методы вызываются из Kotlin и резолвятся в native-lib
-keepclasseswithmembernames class dev.sandbox.EngineView {
    native <methods>;
}
-keep class dev.sandbox.EngineView { *; }

# Compose
-dontwarn androidx.compose.**
