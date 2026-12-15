// 示範：安裝後（rupm install cpp:cpp-hello）CMake 會抓到 include/
#include <cpp_hello.hpp>
#include <iostream>

int main() {
    std::cout << cpp_hello::greet() << " add(1,2)=" << cpp_hello::add(1, 2) << "\n";
}
