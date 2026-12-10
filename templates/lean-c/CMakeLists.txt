# C 的部分：lake 建置時（lakefile.lean 的 extern_lib）會執行
#   cmake -S . -B .lake/build/cmake -DLEAN_INCLUDE=<lean.h 的資料夾> && cmake --build .lake/build/cmake --target native
# rupm 安裝的 C/C++ 函式庫在 cmake/rupm-deps.cmake（rupm sync 產生；rupm 會在下面的 project 那行之後加上 include）
cmake_minimum_required(VERSION 3.16)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
set(CMAKE_ARCHIVE_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)
project({{name}}_native C)

# 小的 C 函式庫直接把原始碼編進 libnative.a，lake 只要連結這一個檔案
add_library(native STATIC c/native.c ${cjson_SOURCE_DIR}/cJSON.c)
target_include_directories(native PRIVATE ${LEAN_INCLUDE} ${cjson_SOURCE_DIR})
