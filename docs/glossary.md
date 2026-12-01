# 術語表

本表提供閱讀用的短定義；語法、邊界與例外由連結的規格維護。

| 術語 | 本專案的意思 | 詳細來源 |
|---|---|---|
| 共時（synchronic） | 同一份語言狀態內的編譯與推導 | [2.0 架構](architecture/架構2.0總鳥瞰_v1.0.md) |
| 歷時（diachronic） | 編輯 Language，保存變化及演化節點 | 同上 |
| Language／`.lang` | 語言知識的來源表示；包含 trait、Sign、Paradigm 等 | [Language 本體論](specifications/分層結構檔本體論_v0.1.md) |
| Sign | 形式與意義的配對；詞與帶槽構式使用同一類型 | [V3 規格](specifications/Paradigm與SignApplication_V3.md) |
| trait／belongs／mount | 可重用模板或分類；`belongs` 指定所屬，mount 指內容展開位置 | [共時語法教學](../tutorials/共時lang語法教學_v1.md#section-5) |
| Sign 實例型別 | 以具體 SignId 限定該 Sign 產生的值；與 trait 分類、填槽飽和度分開 | [I35](implementation/sign-instance-types.md) |
| 具名型別實參 | 用型別參數名稱綁定型別，如 `XP<Comp=VP, Head=TenseHead, Spec=DP>`；依宣告順序整理後與位置寫法共用實例 | [I36](implementation/named-type-arguments.md) |
| slot／filler | 構式等待的具名參數／本次填入該參數的 Sign 或推導值 | [共時四維系統](architecture/架構修補07_共時四維系統_v0.1.md) |
| occurrence／derived token | 某一次填入或推導的暫態實現，可帶本次的 feature 約束；不改原 stored Sign | [M1+ 完整性](implementation/M1plus_共時完整性_英語格位與歷時入口_v0.1.md) |
| phon／syn／sem／prag | 音形／句法／語義／語用四個內容維度；分類樹只有一棵 | [P38–P44](architecture/架構修補彙整_05-11_v1.0.md) |
| feature／domain | 已宣告的特徵／它允許的值域；宣告不等於賦值 | [feature 與角色](specifications/sem_roles_self_phon_realization_v1.md) |
| `?`／缺值 | 宣告允許沒有值；未編碼不等於否定值 | [P75](specifications/feature缺席語意與optional標記_v1.0.md) |
| Paradigm／bundle | 選擇既存成員 Sign 的水平關係／用來比對分支的有序特徵座標組 | [V3 規格](specifications/Paradigm與SignApplication_V3.md) |
| UR／deep form／surface | UR（底層表示）與 deep form 指底層音形或模板；surface 是推導與音變後的表層，不作來源儲存 | [音形實現](specifications/sem_roles_self_phon_realization_v1.md) |
| realization | 在深層 Sign 上依範疇條件選擇音段規則；分支不放模板（I40） | [realization 契約](implementation/realization收縮與規則分支_v0.1.md) |
| 循環／後循環規則 | 循環（cyclic）規則逐層作用於單一 Sign 的產物：Sign 局部規則與 realization 分支規則（I39）；後循環（post-cyclic）規則是 global trait 規則，末端對整個片語跑一次 | [realization 契約 §2.1](implementation/realization收縮與規則分支_v0.1.md) |
| Compiled Grammar／IR | 可重算的編譯產物／管線階段之間的中介表示 | [2.0 架構](architecture/架構2.0總鳥瞰_v1.0.md) |
| Primitive Edit／Atomic Rewrite／Recipe／Goal | 歷時處理的四個抽象層；各層職責與命名以右列總表為準 | [P11／P16、§3](architecture/架構修補彙整_01-04_v1.0.md) |
| ChangeSet／`.chg`／replay | 變更表示及檔案／在指定來源、身分與套件鎖上重播變更 | [Step 14 契約](verification/Step14_ChangeSetInterpreter_封板_v1.md) |
| snapshot | 某一時點凍結的資料；規則匹配快照與演化節點快照是不同用途 | [執行語意](specifications/04_執行語意規格_v0.1.md)、[P56](architecture/架構修補彙整_05-11_v1.0.md) |
| identity sidecar／digest | 來源節點穩定身分的附檔／用來驗證內容的摘要值 | [Step 13](verification/Step13_PrimitiveEdit與SourceIdentity_封板_v1.md) |
| State | 撰寫變更時的年代、地理、社會與接觸環境；既有 ChangeSet 的 replay 不讀它 | [修補04 增修 A](architecture/架構修補04_共時／歷時分離與歷時實作分層_v0.1.md) |
| E1／provider | 套件中的先驗資料／提供導入分佈的介面 | [統計契約 §6](specifications/統計先驗與抽樣引擎_v0.1.md) |
| 封板／驗證邊界 | 某階段在指定契約與環境下的驗證紀錄；不是全產品完成宣告 | [驗證目錄](verification/README.md) |

**舊稱**：`Grammar Store` 已拆成來源 `Language` 與產物 `Compiled Grammar`；
`ChangeEntry.op` 與 L1/L2/L3 的舊三層名稱不再代表現行歷時格式。
更名和廢止原因見 [P1–P19 彙整 §4–5](architecture/架構修補彙整_01-04_v1.0.md)。

**時間單位**：一次共時推導、一次 ChangeSet 編輯、演化圖的歷史節點與一次抽樣是不同操作。
`State.time` 是顯示用字串；年代切片依[拓撲契約](architecture/年代切片與歷時分期_v1.0.md)判斷。
