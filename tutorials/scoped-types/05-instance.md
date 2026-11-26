# 5｜用 DP、VP 的 Sign 身分限制填槽

上一篇：[模板成員](04-members.md) · 下一篇：[具名型別實參](06-named.md)

```powershell
Copy-Item tutorials/instance-types/phrases.lang my-instance.lang
cargo run -p conlang-cli -- preview my-instance.lang --sign demo
```

來源已有 `TP` 接收 `XP<TenseHead, DP, VP>`；demo 的 autofill 是：

```lang
TP(spec: DP(), head: TP.bar-comp(head: tense(), comp: VP(head: verb())))
```

這行是 application expression，要放在既有 `map phrase autofill ...` 後，不能獨立貼成頂層宣告。結果 `a u b`，`slot.phrase.sem.source` 是 TP，外層 `sem.source` 是 demo。例子將 a/u/b 都列為 vowels，只為測試型別，不代表標準英語音系分析。

在自己的檔案只把 `comp: VP(head: verb())` 改成 `comp: DP()`，重跑應拒絕：即使兩個 Sign 有相同 trait 或音形，DP 也不是 VP。恢復原式即可修正。這個反例比單看字串更能驗證 `[VP]` 約束。

型別和飽和度分開：不同值引數、尚未填滿的 VP 都保有 VP 身分，但未飽和不代表可直接實現音形。零 slot 的 DP() 仍是 DP。包在 Wrapper 中，根型別是 Wrapper，內部 VP 身分不會消失。

Paradigm 是選擇器，不是型別；選出 VP 的結果可滿足 `[VP]`，不能以 `[Choose]` 代替。`[VP]` 能作型別，也不代表可 `belongs VP` 或掛載 VP；模板仍屬 trait。

[I35](../../docs/implementation/sign-instance-types.md)
