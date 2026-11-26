# 3｜內層構式捕捉 XP 的型別參數

上一篇：[作用域](02-scope.md) · 下一篇：[模板成員](04-members.md)

```powershell
Copy-Item tutorials/nested-types/phrases.lang my-nested.lang
cargo run -p conlang-cli -- preview my-nested.lang --sign demo
cargo run -p conlang-cli -- preview my-nested.lang --sign 'XP<N>.bar-comp' --slot head=noun
```

這份來源的 `XP<T>` 內宣告 `bar-comp`，其 `head [T]` 與 semantic role 都捕捉外層 T。第一條推導得到 `ba`，第二條得到 `a`；第二條的 `sem.role.head.source` 是 noun，`sem.role.head.types` 是 N。不必另寫 NBarComp 與 VBarComp。

找到 noun 的 `/a/`，改為 `/u/`，再跑 demo，結果為 `bu`。只改這個詞，別改 adj 或模板。

反例：

```powershell
cargo run -p conlang-cli -- preview my-nested.lang --sign 'XP<V>.bar-comp' --slot head=noun
```

noun 的類別是 N，因此被 V 的契約拒絕；改用 `--slot head=verb` 即可。不要只看 a／u 的字串，應核對實際 role 型別。

`belongs XP<N>` 提供型別綁定；`XP[0]` 的 0 是零起算區塊索引，不是型別實參。唯一的 belongs 綁定可供省略參數的掛載使用；同一容器若有多個不同綁定，須寫明 `XP<N>[0]`。完整區塊掛載規則不變。

每個路徑段各自解析，例如 `XP<T>.Bar<U>`；跨包寫法如 `P.XP<L.N>.leaf` 還須通過套件公開性。泛型族不變：`Box<Child>` 不會自動成為 `Box<N>`。

[完整來源](../nested-types/phrases.lang) · [I32](../../docs/implementation/nested-types-and-specialization.md)
