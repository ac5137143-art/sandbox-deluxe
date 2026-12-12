cmake_minimum_required(VERSION 3.22.1)
project("sandbox" LANGUAGES CXX)

add_library(
        native-lib
        SHARED
        EngineBridge.cpp)

find_library(
        log-lib
        log)

target_link_libraries(
        native-lib
        ${log-lib})
