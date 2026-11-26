# 17｜autofill：由 consumer 的特徵選填一個 slot

上一篇：[SignApplication](16-sign-application.md) · [課程目錄](../README.md#course) · 下一篇：[參數化 trait](18-generic-trait.md)

本篇只學 `map ... autofill`。它是在已有 slot 與 Paradigm 之上新增預設填值，不是讀到 `map` 那一行就立刻選成員。

## 編輯既有 NumberPair

確認 `NumberPair` 有 `first [Numbered]`、`second [Numbered]`；`NumberChoice` 會依 number 選 dog 或 cat。在 `NumberPair` 的 `syn:` 下、`slots:` 之後加入：

```lang
        map second autofill NumberChoice()
        feature:
            number = enum(singular, plural)
            number => $slot.first.syn.number
```

若 NumberPair 原本已有 `feature:`，只加入其中的宣告／轉送行，不要重複區塊。consumer 先讀明示的 first，再有 number，才可用凍結的 bundle 選 second。這是對前篇 `NumberChoice` 的真正使用。試把 `map second` 改成不存在的槽名，檢查診斷；也可交換 Paradigm 的 member，預測預設填值將改變。

## 觀察自動填槽

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign NumberPair --slot first=dog --trace
cargo run -p conlang-cli -- preview my-language.lang --sign NumberPair --slot first=cat --trace
```

以本系列來源可得到 `dog dog` 與 `cat cat`。檢查 `slot.second.sign`，並與 trace 中「符合」的分支對照；
trace 也會列出未命中的候選，不能把每個被列出的 member 都當作已選中。
明示 second filler 的優先序與選中成員失敗不回溯的契約，見[深入參考](../Paradigm與SignApplication教學.md#autofill)。

繼續前恢復 map second autofill NumberChoice()、plural 選 cat 與 base 選 dog。NumberPair 原有的 equal 約束仍保留；故意交換成員後若兩詞 number 不同，應看到約束失敗，而不是假定一定得到表層。
