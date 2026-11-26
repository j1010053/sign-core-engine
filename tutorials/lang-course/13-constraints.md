# 13｜constraints：組成後檢查一致性

上一篇：[slot_features](12-slot-features.md) · [課程目錄](../README.md#course) · 下一篇：[Paradigm](14-paradigm.md)

本篇只學 `constraints`，與前篇「先給 slot 一個 case」分開。

## 編輯

在同一份來源末尾新增一個接受兩個 Numbered 值的構式：

```lang
sign NumberPair:
    syn:
        slots:
            first [Numbered]
            second [Numbered]
    phon:
        /{$slot.first} {$slot.second}/
    constraints:
        equal($slot.first.syn.number, $slot.second.syn.number)
```

這條約束檢查兩個已填值的 number 是否相等。兩個 singular 應成功；一個 singular、一個 plural 應發生 equality conflict。試把 `second` 拼錯以觀察錯誤指向何處，再修正；也可改用你自己的特徵值，但兩端都需有合法 domain。

## 執行正例與反例

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign NumberPair --slot first=dog --slot second=dog
cargo run -p conlang-cli -- preview my-language.lang --sign NumberPair --slot first=dog --slot second=cat
```

在 dog=singular、cat=plural 的來源下，第一條成功，第二條回報 equality conflict 並以非零狀態退出。
請以自己來源中的名稱和值為準。`equal` 的完整形狀見[進階參考](../lang進階撰寫教學.md#constraints)。
