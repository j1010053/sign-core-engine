# 語義極性：同形也能有不同命題

[準備來源](README.md) · 下一篇：[語力](02-force.md)

本篇只變動 sem.polarity：

```sh
cargo run -p conlang-cli -- preview my-encoding.lang --sign Give --slot subject=speaker --slot object=book --context sem.polarity=positive --context prag.force=assertion --context prag.register=neutral
cargo run -p conlang-cli -- preview my-encoding.lang --sign Give --slot subject=speaker --slot object=book --context sem.polarity=negative --context prag.force=assertion --context prag.register=neutral
```

表層都是 agibo；sem.feature.polarity 由 positive 變成 negative，prag.content-polarity 也隨轉送改變。agent/theme 角色不變。

把 EncodingTransfer 的 polarity domain 中 negative 改成 absent，同步把 EncodingUtterance 以外、Give 內的 content-polarity domain 也改成 absent；改用 --context sem.polarity=absent。新值應可推導，舊 negative 應被拒絕。完成後還原兩個 domain，供下一篇使用。
