# veryl_hello

rupm 的 Veryl 範例套件（放在 rupm repo 的 examples/ 子資料夾；veryl 的 git 依賴不支援子資料夾，rupm 會抓進快取再用本機路徑安裝）。

```bash
rupm install veryl:veryl_hello@main    # 沒有 Veryl.pub 版本記錄前，用 @main 指到分支最新
```

```veryl
import veryl_hello::*;

module top {
    inst u: veryl_hello::passthrough (
        i_data: i_data,
        o_data: o_data,
    );
}
```
