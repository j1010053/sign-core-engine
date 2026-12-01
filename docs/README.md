# 文件地圖

先依問題選入口，不必通讀所有歷史修補。這裡維護「去哪裡查」，不重寫各文件的契約。

## 閱讀入口

| 我想知道 | 唯一入口 |
|---|---|
| 如何操作、撰寫自己的語言 | [教學目錄](../tutorials/README.md) |
| 現在做到哪裡 | [專案現況](status.md) |
| 整體資料流與開發步驟 | [2.0 架構](architecture/架構2.0總鳥瞰_v1.0.md) |
| 哪一份規格適用 | 下方決策索引與[規格目錄](specifications/README.md) |
| 術語與舊稱的意思 | [術語表](glossary.md) |
| 如何實作、有哪些待辦 | [實作目錄](implementation/README.md) |
| 測試方法及歷史證據 | [驗證目錄](verification/README.md) |
| 舊設計與實作為何不同 | [對照報告](comparison/README.md)；已退休文件在 [archive](archive/README.md) |

## 權威與狀態

- **規格**定義應有行為；**實作現況**描述程式已有什麼。程式與規格不同時記錄缺口，不自動改規格遷就程式。
- **提案**尚非契約；只有明確的擁有者裁定才可升格。**歷史快照**只證明當時狀態。
- 有明確覆寫關係時，以後續裁定為準；否則回到對應決策的權威文件。無法判斷時詢問擁有者。
- 檔名版本代表該文件自己的演進，不是全專案的時序。`case_when…v2.md` 已承載 V3 契約；identity sidecar v2、node-v2、Wire V1 又是不同格式。
- 文件之間只連結權威段落。教學保留解釋與例子，驗證保留輸入、斷言、環境和日期，不各自複製規格全文。

<a id="decisions"></a>
## 決策索引

| 決策／範圍 | 權威來源與覆寫關係 |
|---|---|
| D1–D14 | [語法 v0.2 凍結附錄](specifications/03_語法規格_v0.2_凍結附錄.md)；後續修改依 v0.3 的明示決策 |
| D15–D28 | [音變 DSL 語法 v0.3](specifications/02_語法規格_v0.3.md) |
| A1–A4／B5–B9／C10–C11 | [執行語意](specifications/04_執行語意規格_v0.1.md) |
| I 系列（含 I19–I40） | [實作決策 §9](implementation/05_M0實作參照_v1.0.md)；I30 修訂並列 feature 合併，I31 定義 export／限定名稱，I32 定義巢狀宣告與型別傳遞，I33 統一 Sign／trait 作用域與接收者成員，I34 統一 case 求值並取消命中後回退，I35 接通 Sign 實例型別與 token 推導，I36 加入具名型別實參，I37 加入未綁參數 base 與 Sign 值呼叫，I38 定義 D23 lazy reparse，I39 讓 Sign 局部 phon 規則循環套用，I40 禁止 realization 分支模板 |
| P1–P19 | [修補彙整 01–04 §1](architecture/架構修補彙整_01-04_v1.0.md)；P7→P14，P19 的 nativization 放置由 P56／P58／P64 覆寫 |
| P20–P64 | [修補彙整 05–11 §1](architecture/架構修補彙整_05-11_v1.0.md)；個別修補保留推導和細部契約 |
| P65–P68 | [授權面與封裝面分離提案](architecture/架構修補12_授權面與封裝面分離_v0.1_提案.md)，未定案 |
| P69–P70 | [歷時 function 分支與選擇](specifications/function分支語意與選擇層_v1.0.md)，修訂 P48 |
| P71（含增修 A–E） | [Def 封閉清單與 feature](specifications/Def路徑封閉清單與feature分工_v1.0.md)；Phase 2 見[延後清單](phase2/README.md) |
| P72–P74 | [年代切片與歷時分期](architecture/年代切片與歷時分期_v1.0.md) |
| P75 | [feature 缺值與 optional](specifications/feature缺席語意與optional標記_v1.0.md) |
| P76 | [參數化 trait](specifications/參數化trait宣告_v0.1.md)；決策狀態依該檔；巢狀宣告與型別傳遞依 [I32](implementation/nested-types-and-specialization.md) 修訂；builder 等延伸仍是提案 |
| P77–P83 | [語意錨層本體論 §11](specifications/語意錨層本體論_v0.1.md) |
| P84–P92 | [引用與插值統一 §3](architecture/架構修補13_引用與插值語法統一_v0.1.md)；原編號 P72–P80 已順延 |
| realization 收縮（擬編 P93–P96） | [收縮契約及補裁](implementation/realization收縮與規則分支_v0.1.md)；核心方向已定，正式編號尚待確認 |
| V3 Sign／Paradigm／bundle | [Paradigm 與 SignApplication](specifications/Paradigm與SignApplication_V3.md)、[case／when／fragment](specifications/case_when與context_fragment_v2.md) |
| 套件 W/E/S、R7′、R9-a、R11–R15 | [修補06 §8](architecture/架構修補06_插件服務與DSL_API_v0.1.md)；解析與鎖格式見 [Package Loader v2](architecture/package_loader_v2.md)；匯出可見性見 [I31 契約](implementation/package-exports-and-qualified-names.md) |
| 專案結構 R1–R6 | [演化專案結構](architecture/演化專案結構與套件載入_v0.1.md)，不編 P 號 |
| 統計增修 A／生成增修 C1／State 增修 A | [統計 §6](specifications/統計先驗與抽樣引擎_v0.1.md)、[生成 §12](specifications/Sign生成引擎本體論_v0.1.md)、[修補04 增修 A](architecture/架構修補04_共時／歷時分離與歷時實作分層_v0.1.md) |

同名「修補13」有兩份文件：引用／插值統一已裁定；[跨界表層回傳](architecture/架構修補13_跨界表層回傳與唯讀範圍_v0.1_提案.md)仍是提案。
引用時寫主題或完整檔名，不只寫「修補13」。

## 舊文件編號對照

歷史文件中的 `docs/01` 等是舊索引，不是現存路徑。新增引用使用下列實際連結。

| 舊編號 | 現存文件 |
|---|---|
| 01 | [產品架構書](architecture/架構書_v0.3.md) |
| 02／03／04 | 上方 D 與 A/B/C 決策來源 |
| 05 | [實作決策](implementation/05_M0實作參照_v1.0.md) |
| 06 | [演化圖本體論](specifications/演化圖本體論_v0.1.md) |
| 07 | [Language 本體論](specifications/分層結構檔本體論_v0.1.md) |
| 08 | [A/B 模組需求](architecture/AB模組需求分配_v0.2.md) |
| 09 | [Sign 生成](specifications/Sign生成引擎本體論_v0.1.md) |
| 10 | [統計先驗](specifications/統計先驗與抽樣引擎_v0.1.md) |
| 11 | [測試案例索引](verification/測試案例集總索引_v0.1.md) |
| 12 | [邏輯分層](architecture/邏輯分層架構_v0.1.md) |
| 13 | [2.0 實作盤點及擁有者裁決](comparison/實作盤點_2.0對照_v0.1.md) |
| 14／15／16 | [共時資料貼合度](comparison/共時lang語法與資料貼合度_v0.1.md)、[Grambank](comparison/std_Grambank預設traits_v0.1.md)、[標準構式與英語庫](comparison/lib_std_cxg與標準英語參考庫_v0.1.md) |
| 19 | [M1+ 共時完整性](implementation/M1plus_共時完整性_英語格位與歷時入口_v0.1.md) |

未在此對照的舊編號須依上下文追查，不能推測對應新檔案。
