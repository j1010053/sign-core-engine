# 3：用規則改變詞形

保留前篇內容，在 `demo.lang` 末尾新增：

```lang
sign Form:
    syn:
        slots:
            stem [*]
        feature:
            number = enum(singular, plural)
    phon:
        /{$slot.stem}/
        realization:
            case [syn.number]:
                [plural]:
                    a => e
                base:
```

這裡的 context 約束 Form 的 number，不會改寫來源詞 water 的固定特徵。

```powershell
target/debug/conlang.exe preview demo.lang --sign Form --slot stem=water --context syn.number=singular
target/debug/conlang.exe preview demo.lang --sign Form --slot stem=water --context syn.number=plural --trace
```

結果是 singular → `a`、plural → `e`。第二次的 trace 會列出符合的分支及來源行號；來源詞的底層形仍為 `/a/`。

先保存來源副本：

```powershell
Copy-Item demo.lang before.lang
```

只把本篇的 `a => e` 改成 `a => i`，再執行：

```powershell
target/debug/conlang.exe preview demo.lang --sign Form --slot stem=water --context syn.number=plural --compare before.lang
```

比較應顯示 `surface: "e" → "i"`。這是同一填槽與 context 下的規則修改效果。若改成 `syn.number=dual`，會因超出宣告的 enum 而失敗，不能當作 base 分支成功。

[上一篇：特徵傳遞](02-forwarding.md) · [下一篇：語義角色](04-roles.md)
