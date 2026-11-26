# 21｜when：同一 snapshot 可命中多個分支

上一篇：[case](20-case.md) · [課程目錄](../README.md#course) · 下一步：[共時語法參考](../共時lang語法教學_v1.md#reference)

本篇只學 `when`。和上一章的 first-match `case` 不同，兩條在同一 frozen snapshot 下成立的分支可以先後提交；它不是 `else if`。

## 在同一來源末尾新增

```lang
sign MarkedAnimal:
    syn:
        slots:
            item [Numbered]
        feature:
            trigger = enum(on, off)
            trigger = on
            outcome = enum(base, first, second)
            outcome = base
        when:
            $self.syn.trigger == on:
                feature:
                    outcome = first
            $self.syn.trigger == on:
                feature:
                    outcome = second
    phon:
        /{$slot.item}/
```

兩條 guard 都讀開始時的 `trigger = on`；後條可把 outcome 推進到 second。把第二個 guard 改成 `off`，預測只剩第一條；改回 `on`。這是順序提交與 frozen guard 的示例，不是隨機選枝。

## 比較命中結果

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign MarkedAnimal --slot item=dog --trace
```

先觀察 outcome=second；把第二個 guard 改為 off 再執行，應變成 first，表層仍為 dog。
本例使用已學過的 slot 與 phon 模板提供完整推導入口；無槽 Sign 的 fragment 分支限制
見[實作邊界](../../docs/implementation/lang_preview.md#limitations)。
完整語意與 Error 路徑見[分支參考](../lang進階撰寫教學.md#branches)。
