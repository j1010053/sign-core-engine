# 01｜Class：把音段組成集合

上一篇：[Symbol](00-symbol.md) · [課程目錄](../README.md#course) · 下一篇：[Sign](02-sign.md)

接續同一份 `my-language.lang`，在 Symbol 後加入：

```lang
Class vowel {o}
Class consonant {d, g}
```

```sh
cargo run -p conlang-cli -- preview my-language.lang --inventory
```

觀察編譯產物的 `Class vowel: o`、`Class consonant: d, g`。
把 consonant 的 g 移除，再跑會只列 d；音段總數仍是 3，因為分類沒有刪除 Symbol。
恢復 g。若你選了自己的音段，集合成員也要相應調整。下一篇才建立詞。
