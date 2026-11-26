# 4｜接收者可使用模板成員

上一篇：[捕捉](03-capture.md) · 下一篇：[Sign 實例型別](05-instance.md)

```powershell
Copy-Item tutorials/template-scopes/example.lang my-members.lang
cargo run -p conlang-cli -- preview my-members.lang --sign NP
cargo run -p conlang-cli -- preview my-members.lang --sign NP.head --slot head=noun
cargo run -p conlang-cli -- preview my-members.lang --sign 'Phrase<N>.head' --slot head=noun
```

三者表層皆為 `a`。後兩者的 `sem.source` 是同一具體 head 成員，`sem.role.head.source` 都是 noun；NP 本身仍是接收者，不能因表層相同就把 NP 與 NP.head 當成同一 Sign。

`belongs Phrase<N>`、完整掛載及完整索引掛載都讓模板成員進入接收者及其內部作用域。私有 private-head 可在 NP 的 autofill 使用，但外部呼叫 `--sign NP.private-head --slot head=noun` 應失敗。修正是用公開 NP 或 NP.head。把私有呼叫包在外部 `NP(...)` 引數內也不能取得權限；引數在呼叫者作用域求值。

在 `sign NP:` 下面、`belongs Phrase<N>` 前新增接收者自己的同名成員：

```lang
    export sign head:
        phon:
            /a/
```

重跑 NP，實際診斷為 `TEMPLATE_MEMBER_CONFLICT: NP has multiple declarations of head`。兩個模板同名成員也同樣衝突。目前沒有成員覆寫語法，修正是刪掉這三行，或改名並更新引用。

若透過 `.chg` 修改來源，使用 `sign("Phrase.head")` 等來源宣告路徑；NP.head 是接收者別名，不是新增來源宣告。N／V 特化成員身分不同。

[I33](../../docs/implementation/trait-template-consistency.md)
