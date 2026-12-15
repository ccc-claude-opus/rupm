# corpus（leanai 的中文訓練語料）

[leanai](https://github.com/ccc-lean/leanai) 訓練字元級 GPT 用的中文短句語料（UTF-8 純文字）。

- 內容：`gpt-zh.txt`，147 行，一行一句（irnngpt 以行為單位做下一字元預測）
- 用途：`lake exe irnngpt data/corpus/gpt-zh.txt 2000`（字彙量 96、上下文 9，2000 步 loss 約 0.90）
- 來源：leanai 專案自製（`data/corpus/`）
- 授權：MIT（隨 leanai）

```bash
rupm install data:data-corpus@main    # 下載到 data/data-corpus/
```
