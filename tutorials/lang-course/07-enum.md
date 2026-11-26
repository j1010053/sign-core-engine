# 07｜enum：先宣告特徵可有哪些值

上一篇：[phon 模板](06-phon-template.md) · [課程目錄](../README.md#course) · 下一篇：[固定特徵值](08-feature-value.md)

本篇只學 feature 的 **domain**，還不指定哪個詞是單數。繼續編輯同一份來源。

## 編輯

在 `marker trait Animal:` 區塊後、第一個 `sign` 前加入：

```lang
trait Numbered:
    belongs Animal
    syn:
        feature:
            number = enum(singular, plural)
```

把你用作 `AnimalWord.item` 的詞條（例如 `dog`）之 `belongs Animal` 改成 `belongs Numbered`。它仍經由 Numbered 歸入 Animal。`enum(...)` 是允許值清單，不等於自動選一個值。

## 自己選值

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign dog --context syn.number=singular
cargo run -p conlang-cli -- preview my-language.lang --sign dog --context syn.number=plural
```

觀察 syn.number 隨輸入改變，但表層相同。把 plural 改成 domain 外的 dual 應報錯。若在來源 enum 加入 dual，再跑同一命令就能使用它；完成後移除 dual。enum 規定允許值，不會自動替詞選好值。
