# 05｜可省 slot：`?` 改變填槽契約

上一篇：[slot](04-slot.md) · [課程目錄](../README.md#course) · 下一篇：[phon 模板](06-phon-template.md)

本篇只學 slot 宣告尾端的 `?`。接續你已有的 `AnimalWord`，不要另建一份 checkpoint。

## 編輯

在 `AnimalWord` 的 `syn.slots` 裡、`item [Animal]` 後插入：

```lang
            companion [Animal]?
```

`item` 仍必填，`companion` 可不填。`?` 屬於**宣告**，不是寫在 filler 名稱上。不要立刻把 `companion` 寫進必須求值的 phon 模板，否則「沒有填」和「模板仍讀它」是兩個不同問題。

## 自己提出反例

沿用[上一課的預覽命令](04-slot.md)，只填 `item`，不填 `companion`；此時應可推導。
移除 `companion` 宣告尾端的 `?`，同一命令應回報缺少必要槽，再加回 `?`。
亦可加上 `--slot companion=dog` 明示填入；目前 phon 模板沒讀 companion，因此表層相同是合理的。
