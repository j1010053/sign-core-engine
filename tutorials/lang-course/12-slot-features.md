# 12｜slot_features：只約束本次填入

上一篇：[realization](11-realization.md) · [課程目錄](../README.md#course) · 下一篇：[constraints](13-constraints.md)

本篇只學 occurrence 的 `slot_features`；它不是改掉 stored 詞條的永久值。

## 編輯

在 `trait Numbered` 的 `syn.feature` 中，於 number domain 後加一個可缺席的 case domain：

```lang
            case = enum(nominative, accusative)?
```

在 `AnimalWord` 的 `syn:` 中，與 `slots:`、`feature:` 同層加入：

```lang
        slot_features:
            item.case = nominative
```

`item` 必須是已宣告的槽；`case` 必須是其填入類別可接受的 feature。試將 `nominative` 換成 domain 內的 `accusative`，思考被約束的是哪次填入。若把值改成 domain 外的字串，應由檢查拒絕；但不要只憑詞典仍列出詞條就判斷它已被套用。

## 觀察本次填入

沿用[AnimalWord 預覽](04-slot.md)，加 `--trace`，查看 `slot.item` 下的 case 值與填槽實現紀錄。
再單獨 `preview my-language.lang --sign dog`；原詞不應因前一次填槽永久得到該 case 值。
將來源約束改成 accusative 後重跑，僅這次 occurrence 的約束跟著改變。
顯示路徑的格式見[來源預覽](../引擎預覽與修改比較.md#observation-paths)。

繼續前將 item.case 恢復為 nominative；不要把 case 固定寫進 dog，才能保留「本次填入才受約束」的對照。
