# irnn-gpt（範例模型）

rupm 的範例 AI 模型：leanai 的字元級 GPT（IRNN 加速版），
用 `data/corpus/gpt-zh.txt` 訓練 2000 步。

- 格式：leanai 自訂二進位（`.bin`，內含 GPTConfig、字彙表與全部參數）
- 大小：44,726 位元組；字彙量 96、dim 16、上下文 9
- 訓練：`lake exe irnngpt data/corpus/gpt-zh.txt 2000`（loss 0.90）
- 推論：`lake exe irnngpt --load <模型路徑>`

```bash
rupm install model:irnn-gpt@main    # 下載到 models/irnn-gpt/
```
