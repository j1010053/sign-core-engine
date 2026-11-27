# 具名音形部分

更新：2026-11-28。這是本分支的實作契約；設計沿革見
[原始提案](../architecture/sign-form-parts-proposal.md)，可執行範例見
[三語教學](../../tutorials/phon-parts/README.md)，實測範圍見
[驗證紀錄](../verification/phon-parts_2026-11-28.md)。

## 語法與型別

```lang
trait Separable:
    phon:
        parts:
            head
            particle

sign GiveUp:
    belongs Separable
    Separable
    phon:
        parts:
            head = /give/
            particle = /up/
        /{$self[head]} {$self[particle]}/
```

`parts:` 位於 `phon:`。裸名稱宣告必要部分；`name = /…/` 宣告並定義。
名稱是靜態識別字，支援 Unicode 字母、數字、`_`、`-`，首字不能是數字。
`//` 是有效的零材料，未定義的部分則是錯誤。

| 引用 | 型別與行為 |
|---|---|
| `{$slot.verb}` | 該 occurrence 的整體音形 |
| `{$slot.verb[head]}` | 該 occurrence 已選定的 head 材料 |
| `{$self[head]}` | 自己的 head；可用於其他部分及整體模板 |
| `{$self}` | phon 模板中仍不合法 |
| `$slot.verb[head]` | 位置約束的運算元；模板中須加 `{}` |

沒有數字索引、空索引、字串鍵、動態鍵、切片、連續索引或任意後代導覽。
部分不是 Sign、slot、semantic role 或 scalar feature；Sign 引數及語義插值仍要求完整 Sign。
第一版沒有 `F(...)[head]`；先將完整呼叫結果綁到具有介面的 slot。

slot 的名義 Sign 型別或 trait 上界必須公開該名稱；`[*]` 不提供部分介面。
trait 可提供預設模板，具體 Sign 可覆寫。Sign／trait 的無條件內容確定公開名稱，
條件 fragment 只能填入或覆寫這些名稱。同一 block 重名會報錯；不同 block 的同名節點
保留各自身分，依現有有效內容的順序選值。有效定義會保留被覆寫定義的來源。

## 求值與排列

部分是完整 occurrence 的唯讀音形投影。必填 slot、role 及全部必要部分完成後才可讀取。
多次讀取同一部分不重新呼叫來源 Sign；明寫兩次就發音兩次，來源語義仍只有原來的節點。
未被使用的部分不會自動補到句尾；沒有整體模板時不按宣告順序隱含串接。
要求這種 Sign 的整體形式會得到 `PHON_WHOLE_UNDEFINED`。

消費者選中的 fragment 可用 `slot_features` 約束來源的這次 occurrence。
求值器延後依賴它的 feature／role 計算，完成約束後選定來源部分，再重新綁入父層。
不同 slot 的同一詞項保持獨立；重新約束 derived filler 時從未選形的來源重建，
不在上一個分支已覆寫的內容上繼續堆疊。

Sign cases 保留原有順序。某個 case 尚須決定來源 context，卻先讀取那個待定來源
（或依賴它的計算欄位）時，回報 `PHON_PART_CONTEXT_CYCLE`，不猜測 base。
前一個 case 完成來源約束後，後續 case 可讀取完成的來源結果。這不是任意公式的
不動點求解器，也不會重新排列原有 cases。

新式 `before`／`adjacent` 依實際選中的模板展開後、音變前的材料區間檢查。
運算元須有唯一、非空的出現位置；缺位置與多次位置分別報
`PHON_FORM_POSITION_MISSING`、`PHON_FORM_POSITION_AMBIGUOUS`。
空白和 `+` 不阻擋材料相鄰；插入的發音材料會阻擋。`before` 具方向性。
可在原有頂層 `constraints:` 或 `syn: constraints:` 撰寫；printer 保留既有頂層形式。

## 音韻與 trace

來源子詞的既有 realization 可先完成詞形，再供部分模板使用。第一版拒絕在
**公開 parts 的同一 owner** 上另放整體局部 phon 規則或 realization，因為尚未定義
如何把整體改寫映回每個部分；診斷為 `PHON_PART_RULE_SCOPE_UNDEFINED`。
自動套用的全語音變仍在最後組合出的材料上執行；原有音韻引擎的規則能力與界標語義不變。

外層消費者的 realization 可選擇另一個組合模板，位置檢查及 trace 跟隨選中的模板。
`PhonMaterial.text` 與 emissions 描述 realization 規則及全語音變之前的材料。
區間採 UTF-8 byte offsets，`template_start/end` 則相對於不含 `/` 的來源模板。
`owner_path` 是該引用所在的父層路徑，`occurrence_path` 是來源 occurrence 路徑。

每次發音保留來源 SignId、部分名、定義 NodeId／行號、覆寫來源、引用位置及材料區間。
部分再公開保留巢狀來源鏈。若一個完整子構式經局部 phon 改寫後再作整體嵌入，
它在父層是一個完整材料區間；不把其改寫前的內部 offsets 冒充改寫後的父層 offsets。
來源子構式自己的 `PhonRealization.material` 保留改寫前資料。

## 外部 API

```rust,ignore
let selected = system.evaluate_sign_expression("GiveUpLexeme", &context)?;
let head = system.realize_sign_part(&selected.value, "head")?;
assert_eq!(head.text, "give");
```

`realize_sign_part` 接受 `evaluate_sign_expression`／`evaluate_application` 返回的已選定
`SignValue`，不重新進入選它的 Paradigm，也不要求該值具有整體模板。
完整推導的 `result.token.phon_part("head")` 返回借用的材料；
`result.token.phon_material()` 與 `result.realization.material` 提供整體的材料 trace。
`evaluate_token(...).as_token().phon_part(...)` 可在全語音變前讀取已求值的構式。

來源、模板和特徵均不因讀取而回寫。部分查詢不等於個別執行音變，不能把查詢結果
當作已經歷全語音變的最終 surface。

## 編輯與持久化

新節點 kind 是 `phon_part`，可更新 `name`／`template`。例如在 `.chg` 的步驟中：

```text
update sign("word").phon_part["head"].template = /c/
```

重新命名以已綁定的介面／實作／消費者引用為單位，保留 NodeId，不進行全域文字取代。
無關 owner 的同名部分不受影響；slot rename 也會更新其 `[part]` 引用。
巢狀宣告、捕捉的泛型上界及 `Instance.Form` 這類匯出別名都追溯至原始部分節點。
新增、刪除、移動與更新沿用四原語，重播後維持相同來源身分。

有 parts 的 sidecar 使用 `reference_semantics = 6`，舊的 2–5 及無版本側錄仍可開啟。
純文字解析的節點編號是暫態來源編號；需要跨編輯持續身分時使用 `LanguageDocument`。
編譯語意版本為 `conlang-compile/12`，模板及引用照常參與 source／package digest。
source、sidecar、changeset replay 與 GraphStore 都使用同一份結構。

這個機制描述材料組合，不內建英語粒子移位、德語句框或漢語重疊的語法／語義判定；
那些限制由作者的型別、case、特徵與構式寫明。
