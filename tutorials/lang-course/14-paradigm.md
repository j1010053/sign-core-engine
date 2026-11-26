# 14｜Paradigm：一個選擇關係，不是另一個詞

上一篇：[constraints](13-constraints.md) · [課程目錄](../README.md#course) · 下一篇：[bundle](15-bundle.md)

本篇只問「Paradigm 是什麼」。它指向**已存在**的成員 Sign；不能用 `belongs` 把 Sign 變成 Paradigm。以下仍是人造練習語言，不是在陳述英語不規則變化。

## 編輯

確認你已有兩個屬於 Numbered 的詞條：一個 `number = singular`（如 dog），一個 `number = plural`（如 cat）。若你已改名，以下成員名也用你的實際 Sign 名稱。在這些詞條後新增：

```lang
paradigm NumberChoice:
    case [syn.number]:
        [plural]: cat()
        base: dog()
```

`cat()`、`dog()` 是對既有 Sign 的 application，不是音串。`base` 是 fallback，不能省成空白。`case` 的匹配細節留到下一篇；本篇重點是 NumberChoice 自己沒有 `/.../` deep form，選中後仍保留成員的 Sign 身分。

## 直接觀察選擇

```sh
cargo run -p conlang-cli -- preview my-language.lang --paradigm NumberChoice --context syn.number=singular --trace
cargo run -p conlang-cli -- preview my-language.lang --paradigm NumberChoice --context syn.number=plural --trace
```

成員分別為 dog、cat；同時顯示身分與是否飽和。這是引擎的選擇結果，尚未執行最終音形管線。將 plural 那行改成 dog() 再跑，成員應改成 dog；恢復 cat()。第 17 課再把選擇用於完整構式推導。
