# 先選形，再補詞幹

使用 [past.lang](past.lang)。範例以字母符號示範組合機制，尚未描述完整的標準英語音系、過去式異音或 TP。

`PAST()` 的 base 選出 `DefaultPast`，它仍缺 `stem`。DefaultPast 的分類 case 因 stem 未綁而進入自己的空白 base，保留這個部分套用值。

之後可寫：

```lang
PAST()(stem: WALK())
PAST()(stem: GO())
PAST()(stem: SING())
```

DefaultPast 的深層模板只有 `/{$slot.stem}/`。補入 WALK 後走 realization 的 base 分支，以插入規則 `* => ed / _ #` 加上 `ed`；GO 由內層 `GO_SUPPLETION` paradigm 選出 WENT；SING 命中 realization 分支，只執行 `i => a`，不加 `ed`。結果分別是 `walked`、`went`、`sang`。範例中的兩個 paradigm 目前只有 base 成員，後續可依已宣告的 bundle 增加選擇列。

傳入另一個構式時，可以呼叫槽內的 Sign 值：

```lang
sign Apply:
    syn:
        slots:
            form [*]
            word [Verb]
    phon:
        /{$slot.word}/
    case:
        base: $slot.form(stem: {$slot.word})
```

`Apply(form: PAST(), word: WALK())` 的 case 回傳補好 stem 的新 Sign。form 原值保持不變；不重新選擇外層 PAST。

從 repository 根目錄執行：

```powershell
cargo run -p conlang-cli -- preview tutorials/partial-value-calls/past.lang --paradigm PAST --inspect --trace
cargo run -p conlang-cli -- preview tutorials/partial-value-calls/past.lang --sign WALK --inspect --application 'PAST()(stem: GO())'
cargo run -p conlang-cli -- preview tutorials/partial-value-calls/past.lang --sign walked_demo --trace
cargo run -p conlang-cli -- preview tutorials/partial-value-calls/past.lang --sign went_demo --trace
cargo run -p conlang-cli -- preview tutorials/partial-value-calls/past.lang --sign sang_demo --trace
```

第一行顯示成員 DefaultPast、剩餘參數 stem，以及 `CASE_UNBOUND_PARAMETER`。第二行顯示實際成員 WENT 且已飽和。後三行走完整推導並顯示表層。

試把 `stem:` 改成 `typo:`，或在填好 stem 後再寫一次 `(stem: GO())`，會報錯。未綁參數可進入 base；未知名稱與已提供 filler 的型別／必要 feature 錯誤仍會中止。

完整契約與 TP 的適用邊界見 [I37](../../docs/implementation/partial-base-and-value-calls.md)。
