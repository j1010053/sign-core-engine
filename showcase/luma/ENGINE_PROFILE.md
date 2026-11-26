# 展示的引擎契約

範圍：新增可執行展示材料，不變更引擎。以本工作樹的 `conlang` CLI 為唯一執行入口。

- 表徵：`.lang` 的 Sign、trait、Paradigm、syn/sem/prag feature、語義角色與 phon 模板。
- 變化單位：共時推導產生 occurrence；歷時 `evolve` 經應用服務加入音變，提交新節點。
- 邊界：slot_features 約束當次填入；不改 stored Sign。一般 phon 規則在組合後的末端管線執行。
- 分支：realization/case 第一匹配；Paradigm autofill 選既有成員。必要 feature 缺值、非法值與類別衝突必須失敗。
- 時間：詞形推導與歷史節點分開。年代是展示標籤，不冒充人口模型或真實年代估計。
- 隨機性：核心語料與歷史為決定性。造詞如有展示，另標明為候選，不作已存在詞彙。
- 身分與軌跡：preview trace、slot provenance、semantic roles；歷史透過 store 的 immutable nodes / edges / changesets 保存。
- 匯入：只有自製來源；無自然語言資料、Lexurgy 匯入或外部語料等價性主張。
- 公開表面：正式 CLI preview/init/evolve/open/lexicon/state；產生可由 LangCraft 開啟的 project。
- 驗證：執行真實 CLI，核對表層與內部觀察；正例、非法 context、錯誤 filler、缺槽；重開專案、重跑分支、核對 ancestor 不變。
- 已知邊界：CLI 不接受內嵌 application；巢狀例句寫進合法 Sign body。模板替換是目前可執行的 authoring 方式，不宣稱尚未完成的通用 suffix primitive。

展示完成證據另存 `build/verification.json` 與 `build/transcripts/`；影片必須取用已通過的結果，不自行假造引擎輸出。
