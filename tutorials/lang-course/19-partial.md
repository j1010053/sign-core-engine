# 19｜partial application：觀察還沒填滿的參數

上一篇：[參數化 trait](18-generic-trait.md) · [課程目錄](../README.md#course) · 下一篇：[case](20-case.md)

使用上一課的 HeldAnimal；它有必填 item，還沒有自行轉送特徵的規則：

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign HeldAnimal --inspect
cargo run -p conlang-cli -- preview my-language.lang --sign HeldAnimal --inspect --slot item=dog
```

第一個顯示飽和 false、剩餘 item；第二個顯示飽和 true、填入 item=dog。兩次是重新讀取你的來源並求值，不會在命令間儲存 partial 物件。

把 Holder 的 item 和 HeldAnimal 模板中的 item 一起改成 head，第一條應列出 head；第二條也必須改用 --slot head=dog，舊名應報錯。完成後改回 item。

要觀察最終音形，移除 --inspect：

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign HeldAnimal --slot item=dog
```

此時才執行完整音形管線並輸出表層。省略必填槽會失敗，不能把「已選出 Sign」當作「推導完成」。

現在也能在來源內續用選出的值：`FORM()(stem: word())` 或 `$slot.form(stem: {$slot.word})`。
必要參數尚未綁定而阻塞 `case` 條件時，直接進入該層 `base:`；之後補參數會重跑選中 Sign 自己的邏輯。
可操作的 suppletion／ablaut 例子見[先選形，再補詞幹](../partial-value-calls/README.md)。
