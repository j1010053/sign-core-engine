# 未綁參數的 base 與 Sign 值呼叫（I37）

日期：2026-11-22。使用者授權實作「缺少 stem 時允許選出普通 partial Sign，預設進入 base，後續由選中 Sign 自己決定行為」。本文件修訂 I34 的未綁參數判定；命中後不回退、各 context 的基底政策與 Paradigm 成員限制保留。

## 語法與求值

```lang
FORM(stem: word())
FORM()(stem: word())
$slot.form(stem: {$slot.word})
$self(stem: word())
```

`FORM(...)` 依既有規則解析名稱為 Sign 或 Paradigm。`FORM()(...)` 由左至右：先取得 Sign 值，再向這個值提供參數。`$slot.form(...)` 的 callee 是已綁定的 filler 值；未綁 callee 沒有可呼叫的值，直接報錯。這不會隱式建立延後呼叫。

參數採既有 `name: value` 寫法。Sign 值的單一剩餘參數可用位置簡寫；多參數須具名。未知參數、重複參數、已綁參數再次提供、型別不符均報錯。引數中的 `$self`／`$slot` 在呼叫者環境讀取；callee 在自己的來源定義與既有綁定上重新求值。

語法骨架：

```text
application := named_callable "(" arguments ")"
             | sign_value "(" arguments ")"
sign_value  := "$self" | "$slot." identifier | application
```

Paradigm 分支仍必須是**具名 Sign application**。不接受 `$slot.form()`、`FORM()()` 或其他 Paradigm 作為成員。Paradigm 本身不變成 Sign，也不成為可保存的 lazy selector。

## 共用 case 判定

所有 typed case host 使用同一個 `case_eval` 控制流程；讀值器明確區分以下結果：

| 條件結果 | `case` 行為 |
|---|---|
| Matched | 執行該分支，結束選擇 |
| Unmatched | 繼續下一支 |
| Unbound | 已宣告、必要 slot 尚未綁定；跳過剩餘普通分支，直接執行本層 `base` |
| Error | 立即報錯，包含未知引用、已提供 filler 缺少必要 feature、非法值與分支執行失敗 |

若較早分支已命中，不會因其他參數未綁而強制改選 base。AND 保持來源序短路。optional slot 缺席仍為 Unmatched；已存在的 Sign／filler 缺少必要 typed feature 仍依 P75 報錯。

Unbound 是**實際讀取必要參數**的結果，不是「只要整個 Sign 尚未飽和就吞錯」。沒有顯式 base 時沿用該 context 的既有基底政策；例如 Sign 保留目前值，feature 沒有基底值仍報 `CASE_DEFAULT_MISSING`。Paradigm 仍須有明確且非空的最後 base。

`when` 的凍結比對與累積政策不變。一般 `=>` feature 規則也不會因此獲得自動延後功能；要為缺失參數指定行為，使用 `case` 與 `base`。不會從某個缺失 feature 推測它是否間接依賴未綁參數。

trace 對阻塞條件保留 `Unmatched` 相容狀態並加上 `CASE_UNBOUND_PARAMETER`；只記錄實際執行到的條件與 base，不假造被跳過分支的比對。CLI `--inspect --trace` 會印出該診斷碼。

## 選中值與再次套用

1. Paradigm 讀取當前 caller bundle，選出成員，將引數轉送給成員。
2. 成員執行自己的規則與 case；未綁參數可使內層 case 進入 base。
3. 結果是普通 Stored／Applied Sign，可能仍有剩餘參數。
4. 後續呼叫從**該值的來源定義 + 已綁引數 + 新引數**重建並求值。原值不變；外層 Paradigm 不重選。
5. 同一構式的續用保留 SignId；Sign-valued case 明確回傳另一個 Sign 時，採用那個 Sign 的身分。

續用以該值的剩餘參數介面接收引數。自由參數別名可跨多次套用繼續傳遞，並與來源的 slot map 組合；不改寫來源 slot，也不放寬來源 slot map 的重複宣告檢查。

`FORM(stem: word())` 仍先選 Paradigm，再轉送 stem；不會自動把 word 的 feature 當成 selector bundle。若要依 stem 的分類選形，應在成員內寫 `$slot.stem == [TraitOrSign]`，或以明確的 feature case 建立內層 Paradigm 所讀的 bundle。

Rust 的 `apply_arguments` 與 `.lang` 的 Sign 值呼叫共用續用路徑。內層由 partial token 改選 Stored Sign 也可繼續組合；`derive`、`evaluate_token` 與 phon projection 接受實際選中的 Stored Sign，不為它建立新的名義身分。`realize_sign_value` 可直接實現兩種 Sign 值；完整 phon 仍要求所有必要參數已綁定。

## 表示、引用與相容性

- `SignCallee::Named`／`Value` 表示名稱與值目標。名稱解析、套件 export、型別特化與 lexical capture 遍歷巢狀 callee。
- 巢狀 callee 使用 `ApplicationCallee` 來源地址，有自己的 Application NodeId；參數中的應用保留原有 `ApplicationArguments` 地址。
- 使用新語法的文件採 `reference_semantics = 5`，不可偽裝成舊語意。既有具名呼叫的 canonical source、引用欄位與結構指紋保留；舊 sidecar 不因讀取而升版。
- changeset 的目標更新、名稱／槽引用改名、差異重建與重播，及 GraphStore 保存／重開接通新表示。對 `Factory()(arg: value)` 的參數改名依可靜態確認的回傳 Sign 判定，與 Factory 自身參數分開；無法靜態確定的動態回傳介面不猜測改名。
- compile cache 語意版本升為 `conlang-compile/11`。

## 本次邊界與驗證入口

不新增全域依賴排程、Paradigm 分類 selector、`callable` slot 關鍵字、巢狀 runtime slot path、結構更新語法或型別參數推導。

把 partial Sign 當作一般 filler 時，剩餘參數仍會傳到外層。呼叫產生的是新值，不會就地填滿原 filler。因此本次不宣稱可以只在 TP 的 phon 插值呼叫 partial head，便自動消除 TP 原有的剩餘參數；需要在 Sign 組合階段使用已完成的新值。

可操作範例：[過去式與部分套用](../../tutorials/partial-value-calls/README.md)。實際驗證範圍、測試入口與平台限制見 [I37 驗證紀錄](../verification/partial-value-calls_2026-11-22.md)。
