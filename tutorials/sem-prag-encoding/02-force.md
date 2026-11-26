# 語用語力：陳述與問句

上一篇：[極性](01-polarity.md) · 下一篇：[語體](03-register.md)

保留自己的 my-encoding.lang，本篇只變動 prag.force：

```sh
cargo run -p conlang-cli -- preview my-encoding.lang --sign Give --slot subject=speaker --slot object=book --context sem.polarity=positive --context prag.force=assertion --context prag.register=neutral
cargo run -p conlang-cli -- preview my-encoding.lang --sign Give --slot subject=speaker --slot object=book --context sem.polarity=positive --context prag.force=question --context prag.register=neutral
```

表層同為 agibo，sem 的命題與角色不變；prag.commitment 分別為 asserted、unasserted。這個差異來自 EncodingUtterance 裡的規則。

把規則的判斷 assertion 改成 question，重跑兩條命令，commitment 應對調。恢復規則。自行增加第三種 force 時，只要改來源的 enum 與相應規則，再由 --context 傳入即可。
