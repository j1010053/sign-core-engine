# 15｜bundle：用特徵組合匹配 Paradigm

上一篇：[Paradigm](14-paradigm.md) · [課程目錄](../README.md#course) · 下一篇：[SignApplication](16-sign-application.md)

本篇只深入上篇 `case [syn.number]` 的**匹配 bundle**。它是有順序的 feature 座標，不是把字串 `plural` 搜尋替換。

## 在原宣告上做最小變化

保留 `NumberChoice`，先只改它一行：把 `[plural]: cat()` 換成 `[singular]: dog()`，並把 `base: dog()` 換成 `base: cat()`。預測 singular 與 plural 會各去哪個成員。再恢復原版。`base` 只處理沒有前列命中的候選；必要欄位缺值不必然能靠 base 補救。

若之後擴到 `[syn.tense, syn.person, syn.number]`，每列也須按同樣順序寫三個位置。`_` 代表該位置不讀值；多列按來源順序 first-match，不會自動挑最「具體」的一列。完整多欄案例見[Paradigm 參考](../Paradigm與SignApplication教學.md#autofill)。

## 驗證預測

```sh
cargo run -p conlang-cli -- preview my-language.lang --paradigm NumberChoice --context syn.number=singular --trace
cargo run -p conlang-cli -- preview my-language.lang --paradigm NumberChoice --context syn.number=plural --trace
```

照上段交換條件後重跑，檢查成員及 matched 分支。再把 plural 改成 dual，應由成員的共同 domain 拒絕。完成後恢復原條件與 base，供後篇使用。
