# 4：讓組合結果保留語義角色

保留前篇內容，在 `demo.lang` 末尾新增：

```lang
sign Meaning:
    syn:
        slots:
            item [*]
    sem:
        roles:
            referent [*]
            referent = {$slot.item}
    phon:
        /{$slot.item}/
```

referent 持有填槽詞的語義內容。

```powershell
target/debug/conlang.exe preview demo.lang --sign Meaning --slot item=water
target/debug/conlang.exe preview demo.lang --sign Meaning --slot item=fires
```

`sem.role.referent.sense.core` 分別是 `WATER`、`FIRE`；角色的 source 也會顯示 `water`、`fires`。

先執行 `Copy-Item demo.lang before-meaning.lang`，只將 water 的 `core = WATER` 改成 `core = RIVER`，不改 `/a/`：

```powershell
target/debug/conlang.exe preview demo.lang --sign Meaning --slot item=water --compare before-meaning.lang
```

應看到：

```text
sem.role.referent.sense.core: "WATER" → "RIVER"
表層相同，但內部特徵或語義已改變。
```

這裡只是修改你定義的義項標籤；引擎不會因寫了 RIVER 就自行推論河流的常識。修改結果可以保留，後續示範不依賴這個標籤。

[上一篇：詞形實現](03-realization.md) · [下一篇：Paradigm](05-paradigm.md)
