# 1：填槽決定組合內容

起點：[準備 demo.lang](README.md)。在檔案末尾新增：

```lang
sign Pair:
    syn:
        slots:
            left [*]
            right [*]
    phon:
        /{$slot.left} {$slot.right}/
```

`[*]` 接受任意 Sign；模板按 left、right 的順序取出音形。

```powershell
target/debug/conlang.exe preview demo.lang --sign Pair --slot left=water --slot right=fires
target/debug/conlang.exe preview demo.lang --sign Pair --slot left=fires --slot right=water
```

結果依序為 `表層: "a i"`、`表層: "i a"`。兩個詞沒有改變，只改了它們填入的位置。輸出的 `slot.left.sign`、`slot.right.sign` 可核對實際使用的詞。

試著省略 `--slot right=...`：這是必填 slot，引擎會拒絕未飽和的構式。補回參數即可重新推導；不要把右側硬寫進模板來掩蓋缺槽。

[上一篇：準備](README.md) · [下一篇：特徵傳遞](02-forwarding.md)
