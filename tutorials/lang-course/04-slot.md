# 04｜slot：構式等候一個填入值

上一篇：[trait](03-trait.md) · [課程目錄](../README.md#course) · 下一篇：[可省 slot](05-optional-slot.md)

本篇只新增必填 `slot`。接續你的來源；若前篇的分類不叫 `Animal`，下例的方括號也要用你自己的 trait 名稱。

## 編輯

在檔案末尾加一個新的 Sign，原有詞條與 trait 都保留：

```lang
sign AnimalWord:
    syn:
        slots:
            item [Animal]
    phon:
        /{$slot.item}/
```

`item` 是槽名，`[Animal]` 是填入值要滿足的分類契約。`{$slot.item}` 是讀取該槽的模板；本篇先把它當作「顯示填入值」的固定寫法，下一篇之後才細看模板。若你改名 `item → head`，兩處必須同改；若把分類改成不存在的名稱，編譯應報類別診斷。

## 用預覽填槽

沿用自己的 `my-language.lang`，將 `dog` 換成你已宣告且屬於 Animal 的詞：

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign AnimalWord --slot item=dog
```

可看到填入後的表層；省略 `--slot` 會回報缺少必要槽，改填不屬 Animal 的詞會回報類別不符。
若你已改槽名，旗標也要同步改。`lexicon` 仍只顯示未填槽的 deep 模板。
旗標與顯示欄名的說明統一見[來源預覽](../引擎預覽與修改比較.md)。
