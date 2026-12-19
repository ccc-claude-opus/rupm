# Lean 全域函式庫註冊（--lib）

> 狀態：2026-12-19 規劃定案並實作。起因：leanbook 需要 `--root` 指定
> import 模組所在的 Lake 專案，使用者認為這層應由 rupm（或 nlake）負責，
> 體驗對齊 Python site-packages：裝好之後任何目錄都能 import。

## 目標

`rupm install lean:<套件> --lib` 裝好之後，任何工具（leanbook、
leansearch、一般 lean 指令）在任何目錄都能 `import` 該套件的模組，
不用指定 root、不用改專案 lakefile。底層仍是各套件自己的 Lake 專案。

## 分工

- **rupm**：全域安裝與註冊。clone、build、記錄模組在哪、
  toolchain 相容檢查、移除。
- **nlake/lake**：專案內依賴，不變。全域註冊不碰任何專案的 lakefile。
- **leanbook 等工具**：只消費介面。啟動 kernel 前查註冊表，
  把需要的 LEAN_PATH 合併進去；查不到才退回 `--root`。

## 指令

```bash
rupm install lean:leanai --lib          # clone + lake build + 註冊全部 lean_lib 模組
rupm install lean:leanai --lib RStat    # 只註冊指定模組（可選）
rupm remove lean:leanai --lib           # 解除註冊（原始碼快取一併清，同 --bin 行為）
rupm list --lib                         # 列出全域註冊模組、來源、toolchain
rupm lean-path RStat RPlot              # 輸出合併 LEAN_PATH（冒號分隔），給工具呼叫
rupm lean-path --all                    # 全部註冊模組的 LEAN_PATH
rupm lean-register <路徑> [模組...]     # 註冊本機 Lake 專案（不經 GitHub，本機版較新時用）
```

安裝流程沿用 `--bin` 機制：原始碼放 `$RUPM_HOME/lean-src/<套件>-<commit>/`，
同 commit 不重複 clone；toolchain 本機沒有時移開快取副本的
`lean-toolchain` 用本機預設版編譯，不觸發下載。差別只在 build 目標是
`lean_lib` 而非 `lean_exe`，且 build 後寫註冊表。

## 註冊表

`~/.rupm/lean-registry.toml`：

```toml
[[module]]
name = "RStat"
package = "leanai"
repo = "ccc-lean/leanai"
commit = "a0f93e7..."
path = "/Users/cccuser/.rupm/lean-src/leanai-a0f93e7"
toolchain = "leanprover/lean4:v4.37.0"
lib_dir = ".lake/build/lib/lean"
```

模組清單從 lakefile 解析 `lean_lib` 宣告；一個套件多個 lib 就註冊多筆，
指向同一 path。

## 衝突與相容

- 同名模組來自兩個套件：安裝時警告並要求 `--force` 覆蓋，不靜默取代。
- toolchain 與呼叫端不一致：`rupm lean-path` 仍輸出路徑但 stderr 警告。
- 套件更新：重新 `rupm install --lib` 換 commit，註冊表指向新路徑，
  舊快取由 `rupm clean` 處理。

## leanbook 端

啟動 kernel（或全部執行重啟 kernel）前：

1. 掃 notebook 所有 code cell 的 import 模組。
2. 本地 root 能提供的先用本地；其餘呼叫 `rupm lean-path <模組...>` 補齊。
3. 合併 LEAN_PATH 傳給 kernel 子行程；prefix-rerun 模式同樣合併。
4. rupm 不存在或查不到：維持現行行為，訊息提示可
   `rupm install lean:<套件> --lib` 或指定 `--root`。

`--root` 保留為覆寫選項，但不再是必填：

```bash
rupm install lean:leanai --lib     # 一次
cd 任何目錄
leanbook --file prob-stat.ipynb    # import RStat 直接可用
```

## 不做的事

- 不做全域環境專案（單一 env lake 專案加 require）：避免 lake update
  卡住、版本衝突拖垮全部。
- 不改 lake/nlake：全域層完全在 rupm，專案內依賴照舊。
- 不自動下載 toolchain：沿用 rupm 現行原則。
- 第一版不做模組版本並存：同名模組全域只有一份，跟 Python 一樣。
