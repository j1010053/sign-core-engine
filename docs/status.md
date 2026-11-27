# 專案現況

核對日期：2026-10-01。範圍為 `sign-core-engine` 的現有工作目錄（含未提交內容）。
這是全專案能力的唯一現況索引；設計契約見[文件地圖](README.md)，
本次檢查與測試限制見[審核紀錄](verification/專案文件審核_2026-10-01.md)。
相鄰的 `lang-preview` 是獨立 Git 工作樹，本次未合併其程式差異。

## 已有能力與入口

「已有」表示找得到實作與對應測試，不代表所有延伸需求或平台都完成驗收。
步驟編號沿用 [2.0 開發順序](architecture/架構2.0總鳥瞰_v1.0.md)。

| 範圍 | 實作與可觀測證據 | 尚需查閱的邊界 |
|---|---|---|
| M0 音變 | [Tshiatūn](../tshiatun/README.md)，獨立 `.qy`／CLI／workspace | 上游能力與 corpus 以子模組自己的文件為準 |
| M1 共時，8–12e | `crates/language`；[四維系統測試](../crates/language/tests/synchronic_system.rs)、[V3 測試](../crates/language/tests/paradigm_v3.rs) | 共時欠項集中於下方待辦入口 |
| 具名音形部分（2026-11-28） | [實作契約](implementation/phon-parts.md)、[三語操作](../tutorials/phon-parts/README.md)、[驗證紀錄](verification/phon-parts_2026-11-28.md) | `phon: parts:`／`{$slot.verb[head]}`；第一版拒絕 producer 的整體局部音韻改寫 |
| M2 歷時，13–16 | `changeset`／`persistence`；[封板矩陣](verification/Step16_文件契約與驗收矩陣_v1.0.md) | 矩陣只覆蓋其指定契約，不自動涵蓋後續擴充 |
| M2 Recipe／Goal，17 | [function 實作](../crates/changeset/src/function.rs)、[seeded 選擇測試](../crates/changeset/tests/goal_sampling.rs) | 候選列舉、選擇與執行分開；完整四層操作介面另驗 |
| M3 生成／統計／State，18–20 | `generate`／`stats`；[造詞](../crates/generate/tests/coining.rs)、[分佈](../crates/stats/tests/effective_distribution.rs)、[State](../crates/changeset/src/state.rs) | 逆構詞／donor generator、完整先驗資料、NaturalLanguage provider 仍待補 |
| M4 應用層，21 | [Session](../crates/app/src/lib.rs)、Command／Query、[project 測試](../crates/app/tests/project.rs) | 有 working copy、undo/redo、cache、project 與 package lock；不代表原提案所有佈局條款均完成 |
| M4 桌面，22 | [LangCraft](../apps/desktop/README.md)，Overview／Evolution／Generate／Analysis／Source／Settings 與 IPC | 完整 GUI 驗收、Paradigm catalog UI、階層 Diff wire 分開追蹤 |
| 套件匯出與限定引用（2026-10-16） | [I31 契約](implementation/package-exports-and-qualified-names.md)、[操作範例](../tutorials/package-exports/README.md)、[驗證紀錄](verification/package-exports_2026-10-16.md) | 本地覆寫不改套件原檔；function 名稱仍沿用既有契約 |
| 巢狀宣告、型別傳遞與模板成員（2026-10-19 更新） | [I32 型別契約](implementation/nested-types-and-specialization.md)、[I33 共用作用域](implementation/trait-template-consistency.md)、[操作範例](../tutorials/template-scopes/README.md)、[驗證紀錄](verification/template-consistency_2026-10-19.md) | 同名成員報錯；builder、同名覆寫及執行時新實參家族未實作 |
| case 共用求值（2026-10-21） | [I34 契約](implementation/case-evaluation-unification.md)、[驗證紀錄](verification/case-unification_2026-10-21.md) | base 政策不變；統一 base 控制與 Paradigm 分類 selector 仍為提案；filler phon projection application 仍有限制 |
| Sign 實例型別（2026-10-23） | [I35 契約](implementation/sign-instance-types.md)、[操作範例](../tutorials/instance-types/README.md)、[驗證紀錄](verification/instance-types_2026-10-23.md) | 型別推導與 Sign 內容掛載未實作；來源身分與編譯實例身分分開 |
| 具名型別實參（2026-10-25） | [I36 契約](implementation/named-type-arguments.md)、[操作範例](../tutorials/named-type-arguments/README.md)、[驗證紀錄](verification/named-type-arguments_2026-10-25.md) | 支援具名與先位置後具名；所有必要參數仍須指定，沒有預設值或推導 |
| 未綁參數 base 與 Sign 值呼叫（2026-11-22） | [I37 契約](implementation/partial-base-and-value-calls.md)、[過去式範例](../tutorials/partial-value-calls/README.md)、[驗證紀錄](verification/partial-value-calls_2026-11-22.md) | 局部重新套用；未新增全域延後排程、Paradigm class selector 或 callable slot。TP 邊界見契約 |
| 來源預覽 | [CLI 教學](../tutorials/引擎預覽與修改比較.md)、[實作契約](implementation/lang_preview.md)、[真實 CLI 測試](../crates/cli/tests/preview.rs) | 2026-10-28 工作區新增套件預覽、音段清單、Paradigm／partial／application 檢視並修正重複前綴；尚未發布。詳見實作契約 |

## 下一步與決策邊界

| 工作 | 唯一維護處 |
|---|---|
| 共時缺口、語料遷移、待裁定項目 | [P72–P96 待辦清冊](implementation/待辦清冊_P72-P96_v0.1.md) |
| 語義特徵的近期撰寫順序 | [9/30 最小語義特徵規劃](implementation/semantic-features-usage-plan.md)；先前圖結構提案保留為後續方向 |
| Phase 2 延後範圍 | [Phase 2 清單](phase2/README.md) |
| 提案與已裁定規格如何區分 | [決策索引](README.md#decisions) |

尚未裁定的 Q4／Q6、每槽 Paradigm context、trait 內容通道、phon `when` 與 P93–P96 正式編號，
只在共時清冊維護原問題與來源。本次文件整理不替這些問題作新決策。

## 如何更新

能力變更先更新契約或待辦的權威文件；只有影響全專案能力索引時才改本頁。
測試數、執行指令、忽略項和環境限制寫入有日期的驗證報告，再由本頁連結。
