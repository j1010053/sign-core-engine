# 2：從填槽詞傳遞特徵

保留前篇內容，在 `demo.lang` 末尾新增：

```lang
sign Head:
    syn:
        slots:
            item [*]
        feature:
            number = enum(singular, plural)
            number => $slot.item.syn.number
    phon:
        /{$slot.item}/
```

`number => ...` 讓這次構式的 number 取自 item；沒有依詞名寫死條件。

```powershell
target/debug/conlang.exe preview demo.lang --sign Head --slot item=water
target/debug/conlang.exe preview demo.lang --sign Head --slot item=fires
```

第一個結果的 `syn.number` 是 `singular`，第二個是 `plural`。同時核對 `slot.item.syn.number`，看見值從哪裡來。

再只把來源中 `fires` 的 `number = plural` 改成 `number = singular`，重跑第二條命令：表層仍是 `i`，構式 number 卻變成 `singular`。完成後改回 plural，讓後續示範保有一單一複兩個詞。

[上一篇：填槽](01-slots.md) · [下一篇：詞形實現](03-realization.md)
