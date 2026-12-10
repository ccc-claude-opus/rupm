# {{name}}

Lean 呼叫 C（FFI）的專案，C 的部分用 rupm 裝的 C 函式庫（cJSON）。由 `rupm new lean-c {{name}}` 建立。

```bash
rupm sync     # 依 rupm.toml 安裝依賴（C 函式庫寫進 cmake/rupm-deps.cmake，Lean 套件寫進 lakefile）
lake build    # 先用 CMake 建置 C 的部分，再編譯 Lean、連結
.lake/build/bin/{{name}}
```

| 檔案 | 用途 |
|---|---|
| `rupm.toml` | 各語言的依賴；`rupm.lock` 記錄實際的版本（要 commit） |
| `Main.lean` | `@[extern]` 宣告 C 函式並呼叫 |
| `c/native.c` | C 函式（用 `lean.h` 的 API 收送 Lean 的字串） |
| `CMakeLists.txt` | 把 `c/` 與 C 函式庫編成 `libnative.a` |
| `lakefile.lean` | `extern_lib native` 在 lake 建置時執行 CMake |

換別的 C 函式庫：`rupm install cpp:<名稱>`（或寫進 `rupm.toml` 再 `rupm sync`），然後在 `CMakeLists.txt` 把它的原始碼（`${<名稱>_SOURCE_DIR}`）加進 `native`。
