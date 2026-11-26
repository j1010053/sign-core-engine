# 6｜具名型別實參只改寫法，不改綁定

上一篇：[Sign 實例型別](05-instance.md) · [回到目錄](README.md)

```powershell
Copy-Item tutorials/named-type-arguments/phrases.lang my-named.lang
cargo run -p conlang-cli -- preview my-named.lang --sign demo
```

這份範例宣告 `XP<Head, Spec, Comp>`。保持 demo 的 runtime application 不變，只將 TP 的 belongs 行依次改為下列一種，每次儲存並重跑：

```lang
belongs XP<TenseHead, DP, VP>
belongs XP<Head=TenseHead, Spec=DP, Comp=VP>
belongs XP<Comp=VP, Head=TenseHead, Spec=DP>
belongs XP<TenseHead, Comp=VP, Spec=DP>
```

以上是四個替代版本，**不要同時貼上四行**。四次結果皆為 `a u b`，`slot.phrase.categories` 的特化名稱一致。發布版 `reordered_named_and_mixed_runtime_references_share_nested_instance_identity` 測試另驗證 SignId，不以相同字串代替身分驗證。

將 Comp 改成小寫 comp，應得到未知參數診斷；修正是恢復正式參數名。位置實參只能放前面，具名實參順序任意；未知、重複、缺少、多餘及具名後接位置實參都報錯。各限定路徑段分別綁定，bound 按宣告順序檢查。

前篇來源宣告的是 `XP<H,S,C>`，因此只能使用 H/S/C，不能直接套用本篇的 Head/Spec/Comp。

`Comp=VP` 是型別實參；`comp: VP(head: verb())` 是執行期值引數。slot 的 `?` 只允許不填該值，不能省略型別參數。沒有預設值、推導或部分特化。

[I36](../../docs/implementation/named-type-arguments.md)
