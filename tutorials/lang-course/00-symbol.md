# 00｜Symbol：先建立音段清單

[課程目錄](../README.md#course) · 下一篇：[Class](01-class.md)

本篇是課程起點，只學 Symbol。在 repository 根目錄建立自己的 `my-language.lang`：

```lang
Symbol d
Symbol o
Symbol g
```

這三行宣告引擎能辨識的音段，尚未建立任何詞。建置一次 CLI：

```sh
cargo build -p conlang-cli --locked
cargo run -p conlang-cli -- preview my-language.lang --inventory
```

觀察 `音段數: 3`。加入 `Symbol a` 再跑，數量成為 4；刪除該行再跑，回到 3。
你可以改用自己想要的音段；後面的詞必須使用已宣告的音段。儲存來源後重跑即可，不必改 Rust 或建立專案快照。
