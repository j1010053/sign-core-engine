# 套件、作用域與實例型別：I31–I36 操作路線

先讀 [trait](../lang-course/03-trait.md)、[填槽](../preview-demos/01-slots.md)、[SignApplication](../lang-course/16-sign-application.md) 與 [autofill](../lang-course/17-autofill.md)。以下每篇只引入一個主概念；型別、執行期值與名稱可見性分開觀察。

## 建置與操作

文章與 CLI 使用同一個 checkout。在 repository 根目錄執行 `cargo build -p conlang-cli --locked`。下列命令從同一根目錄執行；不需要另一個工作樹的執行檔。這些新增入口仍是工作區變更，尚未發布。

1. [套件公開性](01-exports.md)
2. [巢狀詞法作用域](02-scope.md)
3. [捕捉外層型別參數](03-capture.md)
4. [接收者的模板成員](04-members.md)
5. [具名 Sign 實例型別](05-instance.md)
6. [具名型別實參](06-named.md)

每個範例先複製成自己的檔案，再只改當篇指定位置。正向輸出外，必須核對 role/source、型別診斷或成員衝突；`__type_instance_...` 是當前 preview 的內部特化名稱，不能把它抄成來源語法。相同字串不證明 Sign 身分相同，身分等價另由發布版的既有測試核對。

[case 命中錯誤不回退](../lang-course/20-case.md) 與 [when](../lang-course/21-when.md) 沿用原課程。尚未實作：class selector、型別預設／推導／部分特化、Sign／Paradigm 自有泛型、執行期任意新特化族；新的 base 政策仍是提案。

[中央目錄](../README.md) · [發布範圍報告](../../docs/verification/discussion-scope_2026-10-26.md)

[先前版本的驗證紀錄](verification.md)
