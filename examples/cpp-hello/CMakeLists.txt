cmake_minimum_required(VERSION 3.20)
project(cpp-hello CXX)

add_library(cpp_hello INTERFACE)
target_include_directories(cpp_hello INTERFACE ${CMAKE_CURRENT_SOURCE_DIR}/include)
add_library(cpp_hello::cpp_hello ALIAS cpp_hello)
