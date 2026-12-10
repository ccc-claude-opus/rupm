import Lake
open Lake DSL System

package «{{name}}» where

@[default_target]
lean_exe «{{name}}» where
  root := `Main

/-- C 的部分：用 CMake 建置 c/ 與 rupm 裝的 C 函式庫，產生 .lake/build/cmake/lib/libnative.a -/
extern_lib native pkg := do
  let leanInc ← getLeanIncludeDir
  let build := pkg.buildDir / "cmake"
  Job.async do
    proc { cmd := "cmake", args := #["-S", pkg.dir.toString, "-B", build.toString,
      s!"-DLEAN_INCLUDE={leanInc}", "-DCMAKE_BUILD_TYPE=Release"] }
    proc { cmd := "cmake", args := #["--build", build.toString, "--target", "native"] }
    return build / "lib" / nameToStaticLib "native"
