# 歷史教學整合驗證（2026-10-26）

本頁保留當日證據，不是現在的安裝或操作指南。2026-10-28 已新增 --project、--paradigm、--inspect 等入口；目前操作見[路線頁](README.md)。

## 兩個證據範圍

1. 已發布引擎：獨立 worktree `F:/Project/conlang-craft/tutorial-i31-audit`，HEAD 為 `fe9ac6e0461d080cb16d63ce34baf7866a91c9a1`；Tshiatūn 使用該提交指向的 `269d6e4`。沒有把主工作樹未提交功能加入此測試。
2. 讀者預覽：在 `F:/Project/conlang-craft/sign-core-engine` 建置現有未提交 preview，讀取 `lang-preview` 的教學來源／暫存修改。這是本機整合驗證，不是純發布版的 CLI 能力保證。舊 `lang-preview` 的引擎來源沒有升級或覆寫。

## 已發布測試

```powershell
cargo test -p conlang-language --test package_exports --test nested_types --test template_contract --test case_evaluation_unification --test instance_types --test named_type_arguments --locked --offline
```

結果：73 passed、0 failed、0 ignored。分別為 package_exports 15、nested_types 11、template_contract 12、case_evaluation_unification 9、instance_types 13、named_type_arguments 13。

包含真正的 package resolver 讀取、教學檔端到端推導、captured type 的 role／錯誤類別、接收者別名與私有拒絕，以及位置／具名實參的成員 SignId 等價。不能把相同表層字串當成相同型別的唯一證據。

## 讀者操作實跑

| 操作 | 觀察 |
|---|---|
| 巢狀 demo、單獨 bar-comp | ba、a；head role 來源 noun、型別 N |
| noun `/a/` 改 `/u/` | demo 為 bu |
| XP<V>.bar-comp 填 noun／改 verb | 前者拒絕：requires [V]，後者 u |
| NP、NP.head、Phrase<N>.head、Container | a、a、a、ba；公開別名相同具體 source |
| NP.private-head | NESTED_PRIVATE_MEMBER |
| 在 NP 加自己的 head 成員 | TEMPLATE_MEMBER_CONFLICT |
| TP demo | a u b，外層 source demo、phrase source TP |
| comp 的 VP(...) 改 DP() | requires [VP]，DP 不符合 |
| 四種位置／具名綁定 | 均為 a u b，phrase 仍為 TP |
| Comp 誤寫 comp | TYPE_ARGUMENT_UNKNOWN_NAME |
| SelectAnimal singular／plural | dog／cat |
| plural 命中後填 run | requires [Numbered]，未退回 dog |
| when 原例／第二 guard off／改讀 outcome==first | second／first／first，均為 dog |
| 只有 inner 宣告、移除 autofill | 缺 body，不會自動實例化 |
| 既有六篇 preview demo 在新引擎重跑 | Pair a i、Head i、Form e、Meaning a、Select e、Agree a a |

預覽驗證使用文章片段、已發布範例及它們的暫存副本，未新增 runner、測試程式或新語法。暫存資料位於 `target/i31-doc-check`，不是教學前置依賴。

## 未完成的產品入口與未驗證範圍

套件範例有真實 resolver 測試，但尚無可自由修改專案後推導的 package-aware CLI。已明說此缺口，沒有用單檔拼接冒充套件解析。preview 未發布；本次沒有修改引擎或補產品入口，也沒有重跑無關完整 workspace、桌面／前端、獨立 Tshiatūn 或 WASM。

class selector、新 base 政策、型別預設／推導／部分特化、Sign 自有泛型、執行期任意特化仍不教成已支援功能。

[回到操作路線](README.md)
