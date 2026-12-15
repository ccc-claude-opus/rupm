# mnist-100（MNIST 前 100 筆）

MNIST 手寫數字資料集訓練集的前 100 筆（28×28 灰階 PNG）。

- 內容：`images/mnist_0000.png` … `mnist_0099.png`（100 張 28×28 灰階 PNG）+ `labels.csv`（`file, label` 對照，100 列）
- 打包：整包以 **zip** 上傳（`mnist-100.zip`，41 KB）；`rupm install data:mnist-100` 下載後自動解壓到 `data/mnist-100/`
- label 分布：0×13、1×14、2×6、3×11、4×11、5×5、6×11、7×10、8×8、9×11
- 來源：MNIST（LeCun 等），經 tensorflow/keras 的 `mnist.npz` 取前 100 筆
- 授權：MNIST 依原釋出條款（公開研究用途）
