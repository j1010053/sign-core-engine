# 2｜巢狀宣告建立詞法作用域

上一篇：[套件](01-exports.md) · 下一篇：[型別捕捉](03-capture.md)

從 repository 根目錄執行 CLI。把下列完整內容存成 `my-scope.lang`：

```lang
Symbol a
Symbol b
Class vowel {a}
Class consonant {b}

sign Container:
    sign inner:
        phon:
            /ba/
    syn:
        slots:
            body [*]
        map body autofill inner()
    phon:
        /{$slot.body}/
```

```powershell
cargo run -p conlang-cli -- preview my-scope.lang --sign Container
```

表層為 `ba`，`slot.body.sem.source` 指向 inner 的具體成員。真正填槽的是 autofill 裡的 `inner()`；縮排宣告本身不會建出句法樹或自動填槽。

修改 inner 的 `/ba/` 為 `/a/`，重跑後得到 `a`。再把 `map body autofill inner()` 移除，保留 inner 的宣告：推導會因 body 沒填而失敗。補回那行即可修正。

`sign t:` 裡可以宣告 `sign ti:`；可見性仍受 owner 與成員規則約束。內層 trait 可以有自己的不衝突參數，Sign／Paradigm 不能宣告自己的泛型參數。

[I32](../../docs/implementation/nested-types-and-specialization.md)
