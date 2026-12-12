cmake_minimum_required(VERSION 3.22.1)
project("sandbox" LANGUAGES CXX)

# JNI-мост: только передача вызовов в Rust (engine-core)
add_library(
        native-lib
        SHARED
        EngineBridge.cpp)

target_compile_features(native-lib PRIVATE cxx_std_17)

find_library(
        log-lib
        log)

# Rust-библиотека собирается cargo-ndk в app/src/main/jniLibs/<abi>/libengine-core.so
# и попадает в APK. Загрузка — в EngineView (сначала engine-core, потом native-lib).
target_link_libraries(
        native-lib
        ${log-lib})
