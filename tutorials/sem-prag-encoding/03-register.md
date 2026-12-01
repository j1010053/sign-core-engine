# 語體：讓敬語改變形式

上一篇：[語力](02-force.md) · [目錄](README.md)

只切換 prag.register：

```sh
cargo run -p conlang-cli -- preview my-encoding.lang --sign Give --slot subject=speaker --slot object=book --context sem.polarity=positive --context prag.force=assertion --context prag.register=neutral
cargo run -p conlang-cli -- preview my-encoding.lang --sign Give --slot subject=speaker --slot object=book --context sem.polarity=positive --context prag.force=assertion --context prag.register=respectful
```

表層由 agibo 變成 paagibo，命題與角色保留。respectful 分支的 `* => pa / # _` 是插入規則，在詞首加 pa；把它改成 `* => pi / # _`，重跑第二條應得到 piagibo；第一條仍是 agibo。i 已在來源宣告，不需加音段。

把 respectful 拼成未宣告的 polite 應報 domain 錯誤。若你要把 polite 當合法語體，要同步修改 domain 與 realization 條件，而不是修改任何執行器。
