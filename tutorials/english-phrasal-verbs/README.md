# 用 `.lang` 描述英文片語動詞的可分性

**核心行為可以用現有 `.lang` 完成，不需要新增引擎機制。**
完整可執行來源是 [phrases.lang](phrases.lang)。重點是把片語動詞寫成帶受詞槽的
Sign，讓 Sign 層 `case` 決定構式的排列，並在動詞與小品詞相鄰的分支限制受詞形式。

本例描述原形 VP 的受詞位置與義項；拼字字母只是方便閱讀的診斷音段，
不是英文音系分析，也沒有加入時態、主詞一致、被動或疑問抽取。

## 要描述的對照

下列為自造最小對照；`*` 限於指定詞義、普通受詞結構的讀法。

| Sign／義項 | 完整名詞片語 | 普通非重讀人稱代詞 | 排除的配置 |
|---|---|---|---|
| `GiveUp`，放棄某物 | `give up the plan`／`give the plan up` | `give it up` | `*give up it` |
| `PutOff`，延後 | `put off the meeting`／`put the meeting off` | `put it off` | `*put off it` |
| `LookAfter`，照顧 | `look after the child` | `look after her` | `*look the child after`／`*look her after` |
| `PutUpWith`，忍受 | `put up with the noise` | `put up with it` | `*put the noise up with`／`*put up it with` |
| `GiveUpIntransitive`，不再嘗試 | 不要求受詞：`give up` | 不提供直接受詞槽 | 把此義項誤設為必須及物 |

普通人稱代詞的位置、`look after` 與 `put up with` 的基本限制，參見
[British Council 的片語動詞說明](https://learnenglish.britishcouncil.org/free-resources/grammar/b1-b2/phrasal-verbs)。
`give up` 的無受詞與帶受詞用法參見
[Oxford 詞條](https://www.oxfordlearnersdictionaries.com/definition/english/give-up)；
`put off` 的延後義及其他義項參見
[Cambridge 詞條](https://dictionary.cambridge.org/dictionary/english/put-off)。

「不可分」在這裡只表示**受詞不能插入該位置**，並非聲稱任何副詞或其他結構都不能介入。
也不能把所有三詞動詞一律設為不可分：例如
[`put something down to something`](https://dictionary.cambridge.org/dictionary/english/put-down-to)
有另一套配價。疑問詞、關係詞、重讀／對比代詞不在本例的 `weak_pronoun` 範圍內。
較長、較複雜受詞偏好放在 particle 後是偏好，不是本例的硬限制；參見
[British Council 的進階語序說明](https://learnenglish.britishcouncil.org/free-resources/grammar/c1/word-order-phrasal-verbs)。

## 現有機制怎麼組合

`PVObject` 宣告 `form = enum(full, weak_pronoun)`。
`plan`、`meeting` 等固定為 `full`，`it`、`her` 固定為 `weak_pronoun`。
這些是本例自訂的 trait／feature，不是引擎內建的英文知識。

`PVTransitive` 提供 `object [PVObject]` 與 `theme = {$slot.object}`。
`PVSeparable` 再宣告 `order = enum(joined, split)`，由呼叫端選定語序。
`GiveUp` 的核心如下，依賴宣告與完整符號表都在來源檔：

```lang
sign GiveUp:
    belongs PVSeparable
    PVSeparable
    sem:
        senses:
            core = ABANDON
    phon:
        /give up {$slot.object}/
    case [syn.order]:
        [joined]:
            syn:
                slot_features:
                    object.form = full
        base:
            phon:
                /give {$slot.object} up/
```

- `joined`：保留 `give up OBJECT`，但 `object.form` 必須能滿足 `full`。
- `split`：選取 `give OBJECT up`，兩種受詞形式皆可。
- `it` 的 `weak_pronoun` 是固定值，不能被 `slot_features` 改寫成 `full`；
  因此 `joined + it` 報衝突，不能失敗後偷偷退回 `base`。
- 此處 `base` 能代表 `split`，因為必要的 `order` 只有兩個值。
  缺少 `order` 是錯誤；將來若擴大 enum，必須同步修改分支。
- 分支是 **SignContext fragment**：在同一個 Sign 內換構式模板，
  保留 `GiveUp` 的身分、`ABANDON` 義項與同一個 `theme`。

`PutOff` 同樣寫成 `put off OBJECT`／`put OBJECT off`，義項是 `POSTPONE`。
詞義來自整個構式，沒有假設等於 `give + up` 或 `put + off` 的逐詞語義相加。
目前 `theme` 是用於比較語序的共同簡化角色；完整英語庫可進一步區分被照顧者、
被延後的事件等語義選擇限制。

`PVFixed` 只允許 `order = enum(joined)`，`LookAfter` 與 `PutUpWith` 使用固定模板：

```lang
sign LookAfter:
    belongs PVFixed
    PVFixed
    sem:
        senses:
            core = CARE_FOR
    phon:
        /look after {$slot.object}/
```

它接受完整名詞片語與人稱代詞，但 `order=split` 超出值域。
`GiveUpIntransitive` 則是獨立的 `STOP_TRYING` Sign，完全沒有 `object` 槽。
可分性屬於**義項與配價框架**，不只是拼字字串上的一個布林標記。

這裡選用構式層的 `case`，符合[構式／realization 分工](../../docs/implementation/realization收縮與規則分支_v0.1.md)。
目前引擎仍接受 `phon.realization` 替換整個模板，但那是過渡能力。
另外，`before`／`adjacent` 檢查深層模板，不能拿來證明 realization 另外重排後的表層順序。

## 直接執行

從 repository 根目錄執行：

```powershell
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign GiveUp --slot object=plan --context syn.order=joined --trace
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign GiveUp --slot object=plan --context syn.order=split --trace
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign PutOff --slot object=it --context syn.order=split
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign LookAfter --slot object=her
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign PutUpWith --slot object=it
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign GiveUpIntransitive
```

表層依序為 `give up the plan`、`give the plan up`、`put it off`、
`look after her`、`put up with it`、`give up`。

以下命令應失敗，並以非零狀態退出：

```powershell
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign GiveUp --slot object=it --context syn.order=joined
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign PutOff --slot object=it --context syn.order=joined
cargo run -p conlang-cli -- preview tutorials/english-phrasal-verbs/phrases.lang --sign LookAfter --slot object=her --context syn.order=split
```

前兩項回報 `weak_pronoun` 與 `full` 的衝突，第三項回報 `split` 不在 `enum(joined)`。
這是**生成時拒絕非法配置**，不是把任意英文句子交給反向剖析器判定文法。

## 能做到哪裡；什麼情況才需要補機制

| 額外需求 | 現有能力與最小處理 |
|---|---|
| 核心可分／不可分、弱代詞限制、不同配價 | 本例已能描述，零引擎擴充。 |
| 一次列出兩種合法語序 | 呼叫端分別推導 `joined`／`split` 即可；若要方便使用，只需增加候選列舉介面，沿用現有 feature 與推導驗證。`joined \| split` 是未決值，不是要求輸出兩個結果。 |
| 動詞屈折，例如 `gave it up` | 將固定的動詞字面改為 typed `head` 槽，以既有 stored Sign／Paradigm 提供屈折形，particle 維持獨立部分；仍不需要專用「片語動詞移位」原語。本例未實作這套完整英文屈折庫。 |
| 任意大小的受詞片語 | 一個槽可以填已推導的 `FullNP` token；`the important meeting` 整體移到 particle 前或後，保留內部語義。測試走完整 `derive`，不是字串替換。 |
| 從外層拆開不透明的 `phon: /give up/` filler | `{$slot.verb}` 仍插入整體。2026-11-27 起可改為明確宣告 `phon: parts:`，再由 `{$slot.verb[head]}` 引用；見[新機制範例](../phon-parts/README.md)。不會自動切割原子字串。 |
| 重量、訊息結構與頻率偏好 | 可另用 prag／選擇層表達已知條件；本例只定義合法集合，不聲稱實作或估計英語機率模型。不能把長受詞的偏好寫成禁止規則。 |

**不透明詞形的具體限制：**
[引用契約](../../crates/language/src/reference.rs) 的 `SUBJECT_ONLY` 禁止插值引用追加維度／子路徑；
[模板展開](../../crates/language/src/construction.rs) 的 `substitute` 代入整個直接 filler。
所以把一個原子 `/give up/` 放進 `verb` 槽後，不能憑空寫出「它的第一部分／第二部分」。
後續已加入的最小新原語是**具型別的直接形式組件投影**：來源先明確宣告可存取的
head／particle 組件，限制可見性與邊界，沿用既有 slot/template/case 求值，並保留整個詞項
的語義身分。不可用空白切字猜結構，也不必同時新增 move、gap、trace 等多套機制。
本頁及其舊語法 fixture 保留為零擴充基準；新增語法的實作及獨立驗證見
[具名音形部分](../../docs/implementation/phon-parts.md)。

**巢狀 context 的實際邊界：**已推導的 `FullNP` token 可作為 object；但目前某些來源內
巢狀 application 會把外層 `syn.order` context 傳入沒有宣告它的 `FullNP`，
導致 `derivation feature Syn.order is undeclared`。因此不能宣稱上述 CLI 能直接接受任意
巢狀 application。本例採先推導 NP、再把 token 填入 VP 的既有 API。
若要求一次來源內完成且使用不同 context，最小補強是明確的 application／slot context
傳遞範圍；仍應保留頂層未知 feature 的錯誤，不以全域靜默丟棄來掩蓋拼字問題。

## 驗證與範圍

引擎輪廓：不可變 Language／Sign、typed slot 與四維 token；本例是確定性的共時推導，
Sign `case` 採第一個命中分支，錯誤不回退。沒有歷史時間、隨機抽樣或持久化變更。
形的改排不應改變詞項身分、義項與受詞角色；原始詞彙的固定特徵也不應被改寫。

驗證入口：

```powershell
cargo test -p conlang-language --test english_phrasal_verbs --locked --offline
cargo test -p conlang-cli --test english_phrasal_verbs --locked --offline
```

對應[引擎測試](../../crates/language/tests/english_phrasal_verbs.rs)與
[正式 CLI 測試](../../crates/cli/tests/english_phrasal_verbs.rs)，檢查表層、非法配置、
身分、語義、詞彙不可變性、分支 trace、片語受詞及來源 round trip。
本次沒有修改引擎，不把這些局部檢查當作完整英文文法或全 workspace 的驗收。

2026-11-06，Windows 現有工作區（含先前未提交修改）的實測結果：

| 檢查 | 結果 |
|---|---|
| 上方 language 測試命令 | 8 通過，0 失敗，0 忽略 |
| 上方 CLI 測試命令 | 4 通過，0 失敗，0 忽略；共 19 次真實 CLI 呼叫 |
| `cargo test -p conlang-language --test case_condition_parity --locked --offline` | 7 通過，0 失敗 |
| `cargo test -p conlang-language --test fp_v2 public_derive_executes_sign_level_case_and_nested_sign_rules --locked --offline` | 指定的 1 項通過，其餘按名稱過濾 |

測試為確定性推導，沒有 seed／容差。全 workspace、GUI、完整英文屈折、
反向剖析與歷時持久化不在此次驗證範圍。新增檔案限於本教學目錄與上述兩個測試檔。
