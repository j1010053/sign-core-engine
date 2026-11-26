# 03｜trait：替詞條建立可查的類別

上一篇：[Sign](02-sign.md) · [課程目錄](../README.md#course) · 下一篇：[slot](04-slot.md)

本篇只學 Sign 的分類 trait；它與前篇音段 `Class` 不同。保留既有 inventory 和詞條，在同一份 `my-language.lang` 修改。

## 編輯

在第一個 `sign` 前插入一個純分類節點：

```lang
marker trait Animal:
```

在你要歸類的詞條（例如 `sign dog:` 或你自訂的 `sign fox:`）下一行加入：

```lang
    belongs Animal
```

先依前兩課在開頭補上 run 所需的 Symbol r、u、n，將 u 加入 vowel、r 和 n 加入 consonant。再在檔案末尾加入一個**不屬於** `Animal` 的對照詞條；若仍使用本課的範例名稱：

```lang
sign run:
    phon:
        /run/
    sem:
        senses:
            core = RUN
```

這裡 `run` 只是另一個玩具詞；不在 `Animal` 是刻意的對照，不是在聲稱自然語言的語義分類。你也可以用自己的兩個詞名。

## 觀察分類

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign dog
cargo run -p conlang-cli -- preview my-language.lang --sign run
```

第一個的 syn.categories 包含 Animal，第二個沒有。把 belongs Animal 移到 run 再執行，分類應隨來源改變；完成後移回 dog，讓下一課有正反例。詞形不因分類本身改變。

