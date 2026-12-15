// cpp-hello：rupm 的 C/C++ 範例套件（header-only）。
// 發佈：在這個資料夾執行 rupm publish；安裝：rupm install cpp:cpp-hello
// （不在 ConanCenter，rupm 用 CMake FetchContent 抓本 repo 的這個子資料夾）
#pragma once
#include <string>

namespace cpp_hello {

inline int add(int a, int b) { return a + b; }

inline std::string greet() { return "Hello from cpp-hello (installed via rupm)!"; }

}  // namespace cpp_hello
