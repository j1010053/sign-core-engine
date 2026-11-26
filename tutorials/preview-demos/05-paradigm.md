# 5：觀察 Paradigm 選中的成員

保留前篇內容，在 `demo.lang` 末尾新增：

```lang
sign one:
    syn:
        feature:
            number = enum(singular, plural)
            number = singular
    phon:
        /a/

sign many:
    syn:
        feature:
            number = enum(singular, plural)
            number = plural
    phon:
        /e/

paradigm Forms:
    case [syn.number]:
        [singular]: one()
        base: many()

sign Select:
    syn:
        slots:
            item [*]
        map item autofill Forms()
        feature:
            number = enum(singular, plural)
    phon:
        /{$slot.item}/
```

本篇用既有的 autofill 機制把 Paradigm 接到可推導的消費者。若還不熟悉這行接法，先讀 [autofill 概念](../lang-course/17-autofill.md)。觀察重點是 Forms 選擇的成員，不是把 `a` 音變成 `e`。

```powershell
target/debug/conlang.exe preview demo.lang --sign Select --context syn.number=singular --trace
target/debug/conlang.exe preview demo.lang --sign Select --context syn.number=plural --trace
```

第一個表層是 `a`，符合分支的 trace 顯示 `Paradigm Forms / 成員 one`；第二個是 `e`，符合分支選中 `many`。trace 也可能列出未符合的候選，請連同前一行的判定一起讀。

只改 many 的 `/e/` 為 `/i/`，重跑兩條命令：singular 仍為 `a`，plural 改為 `i`，選中成員仍是 many。不要改 CLI 或 Rust 來指定答案。

目前 `--sign` 指向消費者 Select，不能直接填 Paradigm 名稱 Forms。

[上一篇：語義角色](04-roles.md) · [下一篇：約束](06-constraints.md)
