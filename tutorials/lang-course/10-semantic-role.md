# 10｜semantic role：標出構式的論元

上一篇：[feature forwarding](09-forwarding.md) · [課程目錄](../README.md#course) · 下一篇：[realization](11-realization.md)

本篇只學 `sem.roles` 的宣告與綁定。接續已存在的 `AnimalWord.item`，不新增另一個獨立語言。

## 編輯

在 `AnimalWord` 的 `syn:` 區塊結束後、`phon:` 前插入：

```lang
    sem:
        roles:
            referent [Animal]
            referent = {$slot.item}
```

第一行 `referent [Animal]` 是 role 契約；第二行把這次填入的 item 綁到 role。`referent` 可換成你更合適的角色名，但宣告與綁定兩處必須一致。把 role constraint 改成與 item 不相容的類別，可作推理上的反例；不要把 gloss 當 role。

## 觀察角色綁定

沿用[AnimalWord 的預覽命令](04-slot.md)。輸出會遞迴列出
`sem.role.referent.source` 與 `sem.role.referent.sense.core`，可對照實際填入的 Sign 和義項。
改填另一個相容的詞再比較；詞典的單一 gloss 欄不能代替這個角色觀察。
