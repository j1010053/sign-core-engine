# 18｜參數化 trait：讓型別契約可代入

上一篇：[autofill](17-autofill.md) · [課程目錄](../README.md#course) · 下一篇：[partial application](19-partial.md)

本篇只學 trait 的型別參數。`<C: Animal>` 裡的 `C` 必須**真的在契約內使用**；若只宣告 `C` 卻放一個與它無關的固定 feature，不能說自己示範了泛型重用。

## 在同一來源末尾新增契約

```lang
trait Holder<C: Animal>:
    syn:
        slots:
            item [C]
```

這裡 `C` 限定在 Animal 之下；`item [C]` 才是代入點。比較 `Holder<Numbered>` 與 `Holder<Animal>`：前者理論上較窄。試把 `Numbered` 改成並非 Animal 子類的 trait，應遇到 bound 診斷。不要把 `C` 當成全檔自動存在的類別；它只在宣告該參數的 trait 作用域內有效。

## 讓參數真正影響填槽

在來源末尾新增使用這個模板的 Sign：

```lang
sign HeldAnimal:
    belongs Holder<Numbered>
    phon:
        /{$slot.item}/
```

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign HeldAnimal --slot item=dog
cargo run -p conlang-cli -- preview my-language.lang --sign HeldAnimal --slot item=run
```

dog 成功，run 因不屬 Numbered 被拒絕。暫時讓 run belongs Animal，並把 Holder<Numbered> 改為 Holder<Animal>，同一個 run 現在被接受；改回 Numbered 又被拒絕。恢復 run 的原分類。

接著閱讀[參數捕捉](../scoped-types/03-capture.md)、[Sign 實例型別](../scoped-types/05-instance.md)、[具名型別實參](../scoped-types/06-named.md)。所有型別參數都必須提供。
