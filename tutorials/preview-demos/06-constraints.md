# 6：製造並修正一致性衝突

起點保留 water 的 `number = singular`、fires 的 `number = plural`。在 `demo.lang` 末尾新增：

```lang
sign Agree:
    syn:
        slots:
            left [*]
            right [*]
    phon:
        /{$slot.left} {$slot.right}/
    constraints:
        equal($slot.left.syn.number, $slot.right.syn.number)
```

```powershell
target/debug/conlang.exe preview demo.lang --sign Agree --slot left=water --slot right=water
target/debug/conlang.exe preview demo.lang --sign Agree --slot left=water --slot right=fires
```

第一條得到 `a a`。第二條必須失敗：左右的 number 分別是 singular、plural，不滿足 equal。實際錯誤為 `equal constraint conflicts: "singular" != "plural"`，不會提供一份成功的表層作為替代。

修正方式是把第二條的 `--slot right=fires` 改為 `--slot right=water`，再執行；或有意修改來源中 fires 的特徵為 singular，觀察它如何影響本篇及第 2 篇。這兩種操作分別改變輸入詞和語言定義，請依你想表達的語言選擇。

PowerShell 中可在失敗命令後執行 `$LASTEXITCODE`，應為非零；修正後重跑則為 0。

[上一篇：Paradigm](05-paradigm.md) · [回到示範目錄](README.md)
