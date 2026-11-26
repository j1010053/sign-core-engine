# 09｜feature forwarding：構式讀取填入值

上一篇：[固定值](08-feature-value.md) · [課程目錄](../README.md#course) · 下一篇：[semantic role](10-semantic-role.md)

本篇只學 `=>` 規則：它從 slot 讀資料，與 `=` 寫固定值不同。

## 編輯

在 `AnimalWord`：

1. 把 `item [Animal]` 改成 `item [Numbered]`，使被讀取的填入值有 number 契約。
2. 在 `sign AnimalWord:` 後插入 `belongs Numbered`。
3. 在 `syn.slots` 區塊後、`phon:` 前加入（若 `syn:` 已存在，只加入 `feature:`，不要重複 `syn:`）：

```lang
        feature:
            number => $slot.item.syn.number
```

完整的 `syn:` 在這一步應同時有 `slots:` 與 `feature:`。`$slot.item` 對應你實際使用的槽名；若改槽名，規則也須同步改。

## 觀察轉送結果

沿用[第 04 課的命令](04-slot.md)，加 `--trace`，對照 item 的 number 與 AnimalWord 的 number。
將來源中填入詞的 number 從 singular 改為 plural，再執行同一命令；兩者應一同改變。
這次觀察的是構式規則讀取 filler 後的結果，不只確認來源能載入。

繼續前把本篇填入詞恢復為 singular，保留 AnimalWord 的轉送規則。
