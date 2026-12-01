# 11｜realization：由同一 deep form 派生音段

上一篇：[semantic role](10-semantic-role.md) · [課程目錄](../README.md#course) · 下一篇：[slot_features](12-slot-features.md)

本篇只學 realization 規則，不把複數另寫為硬編碼詞條。下例的 `cat → cet` 是**人造練習語言**的母音交替，不是英語複數規則。

## 編輯

若你沿用範例，先在現有 Symbol 清單末尾逐行加 `Symbol c`、`Symbol a`、`Symbol t`、`Symbol e`（已有的不要重複宣告）；把原來的 `Class vowel` 宣告**替換**為含 `a, e` 的版本，把 `Class consonant` 替換為含 `c, t` 的版本，仍保留你原本的其他成員。接著在已有詞條之後加入對照詞，沿用已學過的 Sign 與固定值，不引入新語法：

```lang
sign cat:
    belongs Numbered
    syn:
        feature:
            number = plural
    phon:
        /cat/
    sem:
        senses:
            core = CAT
```

`cat` 的 deep 形式維持 `/cat/`。最後在檔案末尾新增構式（若你改過分類名或槽名，同步替換）：

```lang
sign InflectedAnimal:
    belongs Numbered
    syn:
        slots:
            head [Numbered]
    phon:
        /{$slot.head}/
        realization:
            case [syn.number]:
                [plural]:
                    a => e
                base:
```

分支底下只寫規則；不要在分支裡另寫 `/…/` 模板（會得到 `REALIZATION_TEMPLATE_FORBIDDEN`）。
槽的排列留在構式自己的 `phon:` 模板。若某條規則不論範疇都要套用，就直接寫在
`phon:` 模板下一行，不必包成 case：它和分支規則一樣在這個 Sign 每次實現時套用，
即使它是填入別的構式的值，且先於分支規則執行。

`a => e` 是音段規則；`base:` 保留沒有命中 plural 時的 deep 模板。規則只在這個構式被實際推導、且 number 為 plural 時才有可比較的 surface。把 `a => e` 改成另一組已宣告音段，應改變派生結果；把 `cat` 直接改寫成 `/cet/` 則是另一回事。

## 比較兩個 context

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign InflectedAnimal --slot head=cat --context syn.number=plural --trace
cargo run -p conlang-cli -- preview my-language.lang --sign InflectedAnimal --slot head=cat --context syn.number=singular --trace
```

以上方來源可分別得到 `cet` 與 `cat`；deep 詞條仍是 `/cat/`。
改規則後重跑，可同時檢查表層與分支 trace。完整契約見[realization 參考](../lang進階撰寫教學.md#realization-rules)。

繼續前保留 cat 的 number = plural，將本篇的替換規則恢復為 a => e；若使用自訂音段，則保留你對應的可比較規則。
