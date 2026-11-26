# 08｜固定特徵值：從 domain 選一個候選

上一篇：[enum](07-enum.md) · [課程目錄](../README.md#course) · 下一篇：[feature forwarding](09-forwarding.md)

本篇只學 `number = singular` 這種**賦值**；它與上篇 `number = enum(...)` 的宣告不同。

## 編輯

在你已 `belongs Numbered` 的詞條裡，緊接 `belongs` 之後、`phon:` 之前加入：

```lang
    syn:
        feature:
            number = singular
```

現在把 singular 改成 plural，再執行下方命令比較。填入 domain 外的 dual 應得到編譯診斷，修正後才能推導。

## 觀察固定值

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign dog
```

在輸出的特徵欄查看 number；修改來源中的 singular／plural 後重跑，值應隨之改變。
`lexicon` 的用途仍是詞典查詢。預覽欄名的現行限制見[來源預覽](../引擎預覽與修改比較.md#observation-paths)。

繼續前把作為單數對照的詞恢復為 number = singular。後面會另外加入 plural 詞，以比較兩者。
