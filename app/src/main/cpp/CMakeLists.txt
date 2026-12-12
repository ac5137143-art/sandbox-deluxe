cmake_minimum_required(VERSION 3.22.1)
project("sandbox" LANGUAGES CXX)

# JNI-мост: только передача вызовов в Rust (engine-core)
add_library(native-lib SHARED EngineBridge.cpp)
target_compile_features(native-lib PRIVATE cxx_std_17)

# ANativeWindow_* живёт в libandroid.so, лог — в liblog.so
find_library(android-lib android)
find_library(log-lib log)

# Rust собирается ДО gradle (cargo ndk -o app/src/main/jniLibs).
# ВАЖНО: cargo заменяет дефис в имени пакета на подчёркивание,
# поэтому пакет engine-core даёт файл libengine_core.so, а НЕ libengine-core.so.
# Ищем по маске, чтобы переименование пакета не ломало сборку.
file(GLOB ENGINE_CORE_CANDIDATES
    "${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/libengine*.so")

list(LENGTH ENGINE_CORE_CANDIDATES ENGINE_CORE_COUNT)
if(ENGINE_CORE_COUNT EQUAL 0)
    message(FATAL_ERROR
        "Rust-библиотека не найдена в ${CMAKE_CURRENT_SOURCE_DIR}/../jniLibs/${ANDROID_ABI}/\n"
        "Сначала соберите её: cd engine-core && cargo ndk -t arm64-v8a "
        "-o ../app/src/main/jniLibs build --release")
endif()

list(GET ENGINE_CORE_CANDIDATES 0 ENGINE_CORE_SO)
message(STATUS "engine-core: ${ENGINE_CORE_SO}")

add_library(engine-core SHARED IMPORTED)
set_target_properties(engine-core PROPERTIES
    IMPORTED_LOCATION "${ENGINE_CORE_SO}")

target_link_libraries(native-lib
    ${log-lib}
    ${android-lib}
    engine-core)
