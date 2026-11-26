# 20｜case：選第一個符合條件的 Sign 分支

上一篇：[partial application](19-partial.md) · [課程目錄](../README.md#course) · 下一篇：[when](21-when.md)

本篇只學 Sign body 的 `case`，不混同於 Paradigm 的成員關係，也不把它與下一篇的 `when` 合講。

## 來源中的最小分支

在你已有 Numbered、dog 與 cat 的來源末尾新增：

```lang
sign SelectAnimal:
    syn:
        feature:
            number = enum(singular, plural)
    case [syn.number]:
        [plural]: AnimalWord(item: cat())
        base: AnimalWord(item: dog())
```

這是玩具 Sign：當自己的 number 是 plural 時，分支回傳 `AnimalWord(item: cat())`，否則用 `AnimalWord(item: dog())`。把兩個 member 名交換，應改變結果；把 `base` 清空不是合法 fallback。真正執行時還要由外部 context 提供 SelectAnimal.number，否則必要 feature 缺值可能直接 Error，不是自動進 base。

## 比較分支

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign SelectAnimal --context syn.number=plural --trace
cargo run -p conlang-cli -- preview my-language.lang --sign SelectAnimal --context syn.number=singular --trace
```

以上方來源可得到 `cat` 與 `dog`，trace 分別顯示第一分支或 base 符合。
本例回傳已套用的 `AnimalWord`；目前完整推導仍會拒絕直接回傳零參 stored Sign 的分支（例如 `cat()`），
詳見[預覽的實作邊界](../../docs/implementation/lang_preview.md#limitations)。
完整分支語意見[進階參考](../lang進階撰寫教學.md#branches)。

繼續前恢復 plural 分支為 AnimalWord(item: cat())、base 為 AnimalWord(item: dog())，保留成功來源供後篇使用。
