cmake_minimum_required(VERSION 3.22.1)
project("sandbox" LANGUAGES CXX)

# JNI-мост: только передача вызовов в Rust (engine-core)
add_library(native-lib SHARED EngineBridge.cpp)
target_compile_features(native-lib PRIVATE cxx_std_17)

# ANativeWindow_* живёт в libandroid.so, лог — в liblog.so
find_library(android-lib android)
find_library(log-lib log)

# Rust собирается ДО gradle (cargo ndk -o app/src/main/jniLibs) и лежит рядом
# с остальными jniLibs. Без этого CMake-сборка не видит engine_*.
set(ENGINE_CORE_SO
    "${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/libengine-core.so")

if(NOT EXISTS "${ENGINE_CORE_SO}")
    message(FATAL_ERROR
        "libengine-core.so не найден: ${ENGINE_CORE_SO}\n"
        "Сначала соберите Rust: cd engine-core && cargo ndk -t arm64-v8a "
        "-o ../app/src/main/jniLibs build --release")
endif()

message(STATUS "engine-core: ${ENGINE_CORE_SO}")

add_library(engine-core SHARED IMPORTED)
set_target_properties(engine-core PROPERTIES
    IMPORTED_LOCATION "${ENGINE_CORE_SO}")

target_link_libraries(native-lib
    ${log-lib}
    ${android-lib}
    engine-core)
