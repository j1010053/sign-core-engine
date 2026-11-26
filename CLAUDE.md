# CLAUDE.md — 開發指引

本 repository 是 Conlang 工作台；音變核心是 `tshiatun/` 的獨立產品。
本檔只維護開發規則，規格與進度各有唯一入口。

## 0. 決策與工作範圍

1. 開工先讀[文件地圖與決策索引](docs/README.md)及[專案現況](docs/status.md)。
   已裁定規格依其權威來源；提案、已實作、測試通過是不同狀態，不互相替代。
   無法由明確的後續裁定解決衝突時，列出差異詢問擁有者；不自行選一個語意。
2. 每個開發階段以對應的測試出口收尾。驗證方法與平台邊界見[驗證入口](docs/verification/README.md)。
3. 若開始逐檔／逐函式翻譯 Lexurgy 的 Kotlin 實作，立即告知擁有者。
   參照其 ANTLR 文法與行為文件不在此限。

架構變更使用 P 系列；實作決策使用 I 系列並登記於
[M0／後續實作決策 §9](docs/implementation/05_M0實作參照_v1.0.md)。
R 系列的來源、覆寫關係與未定案編號均由文件地圖索引，不在本檔重述。

## 1. 文件維護

- 概念定義、決策、進度、驗證結果各只維護一處；其他文件提供連結與必要的閱讀導覽。
- 修改契約時同步其教學和引用；已被取代的段落移除或標為歷史，不能只在遠處追加更正。
- 歷史報告保留日期、當時環境與未驗證範圍；不可拿舊測試數代表今日品質。
- 新術語先查[術語表](docs/glossary.md)，沿用既有名稱；新增時給定義與來源。
- 不因檔名的 v1／v2／v3 或修改時間推定規範優先序。

## 2. 設計約束的查閱入口

| 變更面 | 必查契約 |
|---|---|
| 音變層、局部性、快照、spell-out | [執行語意](docs/specifications/04_執行語意規格_v0.1.md)、[凍結附錄](docs/specifications/03_語法規格_v0.2_凍結附錄.md) |
| Language／Compiled Grammar／歷時四層 | [P1–P19](docs/architecture/架構修補彙整_01-04_v1.0.md) |
| 單向依賴、identity、四原語、node-v2、持久化 | [P20–P64](docs/architecture/架構修補彙整_05-11_v1.0.md) |
| Sign、trait、Paradigm 與分支 | [共時規格索引](docs/specifications/README.md) |
| Sign／trait 共享內容、巢狀宣告與模板作用域 | [模板一致性約束與驗證方案](docs/implementation/trait-template-consistency.md) |
| 旁註、語用維度、使用頻率 | [Language 本體論 §5](docs/specifications/分層結構檔本體論_v0.1.md) |

## 3. 實作與測試原則

- 新能力先查已有元件；具名動詞由原語組合，每個 identity 只有一個權威存放處。
- 以可觀測行為界定完整性，優先刪除不必要的抽象與重複狀態。
- 新增 Sign／trait 的共享內容能力時，核對直接 Sign 與模板套用的行為等價性，並提供作用域／錯誤反例。某一路徑尚未支援時明列缺口，不把局部通過宣稱為整項能力完成；依上表的模板一致性方案檢查共用表示與遍歷。
- 端到端測試使用產品的完整入口：`derive`／`derive_with_context` 會接續 token rules、
  Sign case、realization 與音變。`apply_construction` 只到填槽，不可直接接
  `realize_phon` 冒充完整推導。
- 中間層測試僅用於驗證該層，並註明刻意停止的階段。新增公開函式須有產品消費者，
  或是子系統完整入口；否則使用 `pub(crate)`。
- 改行為時檢查[測試案例索引](docs/verification/測試案例集總索引_v0.1.md)，
  不能只以 parser 成功、編譯成功或表層字串相同判定完整語意正確。

## 4. 可移植性

音變 core 保持單執行緒與純資料運算；禁止 filesystem、系統時間、環境隨機源、
`panic!`、`println!`、`unwrap()`（測試碼除外）。錯誤與診斷回傳為資料，
隨機性注入固定 seed，維持 `#![forbid(unsafe_code)]`。
這是 core 的邊界；host 的持久化、CLI、Tauri 可承擔各自的 I/O 與執行環境。

WASM 的套件名稱與命令見[驗證入口](docs/verification/README.md#commands)。
CI 的實際工作以[工作流程](.github/workflows/ci.yml)為準，不把未列入的檢查宣稱為 CI gate。

### 4.1 桌面相依與部分驗證

平台需求見[桌面 README](apps/desktop/README.md)，缺桌面相依時的命令與
覆蓋限制見[驗證入口](docs/verification/README.md#commands)。
不得為了讓測試通過而把 `langcraft-desktop` 移出 workspace。

## 5. 進度與歷史

[專案現況](docs/status.md)是當前能力索引；
[驗證目錄](docs/verification/README.md)保存有日期與範圍的證據。
原先散落在本檔的里程碑敘述，依決策留於 I 系列、依證據留於各階段封板文件。

## 6. 命名與分層

舊文件引用本節時，請查 [P11／P16 與四層命名表](docs/architecture/架構修補彙整_01-04_v1.0.md)。
一般名詞與舊名映射見[術語表](docs/glossary.md)。
