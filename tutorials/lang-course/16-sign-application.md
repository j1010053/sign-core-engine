# 16｜SignApplication：把 Sign 當可填參數的值

上一篇：[bundle](15-bundle.md) · [課程目錄](../README.md#course) · 下一篇：[autofill](17-autofill.md)

本篇只學呼叫形狀。前面 `dog()` 是無 slot 的 Sign application；有 slot 的 Sign 可以寫 `AnimalWord(item: dog())`。這不是新詞條宣告，也不是把字串貼進 phon。

## 接續自己的來源

你已有 `AnimalWord` 的 `item` slot。先檢查它的 constraint 是 `[Numbered]`，而你拿來填的詞條確實 `belongs Numbered`。在你筆記中把下列兩個 expression 對照，不要把這兩行當作頂層 `.lang` 宣告直接貼入：

```lang
AnimalWord(item: dog())
AnimalWord(item: run())
```

第一個應滿足 slot 類別；若 run 仍未屬 Numbered，第二個應被拒絕。把 `item` 改名時，具名引數也要改。若要讓 expression 出現在來源裡，須放在允許 Sign expression 的位置（例如後篇的 Sign body `case`），不可憑空放在頂層。

## 直接求值 application

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign dog --inspect --application 'AnimalWord(item: dog())'
cargo run -p conlang-cli -- preview my-language.lang --sign dog --inspect --application 'AnimalWord(item: run())'
```

--sign 提供呼叫環境；--application 交給引擎的 expression parser 與求值器。第一條顯示 AnimalWord 已飽和及 item=dog，第二條報類別錯誤。這裡檢視 application 值，沒有宣稱完成音形。

完整推導同一個填槽可用：

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign AnimalWord --slot item=dog
```

把 application 的 item 拼錯會報未知參數；把 dog 換成你自己的相容詞，結果隨輸入改變。巢狀 expression 也使用相同解析器，無須另寫 Rust。
