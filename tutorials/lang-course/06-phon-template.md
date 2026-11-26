# 06｜phon 模板：形式如何讀 slot

上一篇：[可省 slot](05-optional-slot.md) · [課程目錄](../README.md#course) · 下一篇：[enum domain](07-enum.md)

本篇只聚焦 `phon` 模板。你已有 `AnimalWord.item`；其原行 `/{$slot.item}/` 是把填入值的形式放在輸出中。

## 編輯

在 `AnimalWord` 的 `phon:` 區塊，把該行暫時替換成：

```lang
        /{$slot.item} {$slot.item}/
```

兩次引用同一槽，中間是空格。想恢復單詞模板時，再替換回 `/{$slot.item}/`；不要同時留兩條模板。若你前篇把 `item` 改名，這裡要一致。`/dog/` 這種無插值的詞條 deep form 不受影響。

## 觀察模板的輸出

沿用[第 04 課的預覽命令](04-slot.md)，以 `--slot item=dog` 填入。
模板 `/{$slot.item} {$slot.item}/` 會得到兩次填入形式；改回單次引用後再執行，表層也應改變。
若自己的語言另有音變規則，觀察的是規則執行後的表層。
需要並排比較時，依[預覽教學](../引擎預覽與修改比較.md)保存修改前的來源並加 `--compare`。
