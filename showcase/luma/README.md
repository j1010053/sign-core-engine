# Luma 露瑪語展示

為本專案原創的可執行小型語言。用同一套詞彙與規則展示詞形、句法、語義、語用、巢狀構詞及分支音變。

**先看新版 [5 分 22 秒 .lang 語法與功能影片](syntax/build/lang-syntax.mp4)**：1080p、台灣中文神經語音與繁體字幕，逐段對照原始碼、命令和真實結果，示範修改音形、填槽、特徵、語義角色、Paradigm、約束及音形規則。[語法展示入口](syntax/README.md) 附精簡可執行來源、16 章時間索引與 33 次 CLI 驗證；另有 [旁白試聽與前後比較](syntax/VOICE_REVIEW.md)。

另保留先前的 [3 分 37 秒露瑪語總覽](build/luma-demo.mp4)，介紹語言內容與歷史分支。另附 [字幕](build/luma-demo.zh-TW.srt)、[旁白稿](NARRATION.md) 和 [分鏡總覽](build/storyboard.jpg)。兩支都是依真實引擎結果製作的解說動畫。

## 語言內容

- **77 個內容詞／代詞詞根**：74 個詞典詞根，另有我、你、包括聽者的我們。
- 五母音、九子音；名詞單複數及六個格；動詞三時、兩貌。
- SOV 語序；及物、不及物、給予、處所與工具構式。
- 否定、是非問句、疑問詞、尊敬語域、命令與禁止。
- 所有格、形容詞組、數量詞組、並列、指小詞、施事名詞。
- Paradigm 繫詞選擇、嵌套 Sign、語義角色及轉述。
- 四個持久化歷史節點：祖語、海岸語、現代海岸語、山地語。

[語法小冊](GRAMMAR.md) 提供規則、逐詞拆解與實作範圍；[詞典](DICTIONARY.md) 提供可填入的詞根 ID。

```text
tama-ra   pika-ke   maka-ta
孩子-複數 魚-受格   吃-過去
「孩子們吃了魚。」
```

## 執行例句

以下命令從 `sign-core-engine/` 執行，需要專案的 Rust 工具鏈與 Python 3。

```powershell
cargo build -p conlang-cli --bin conlang --locked
python showcase/luma/demo.py list
python showcase/luma/demo.py past
python showcase/luma/demo.py polite
python showcase/luma/demo.py two_boats
python showcase/luma/demo.py report --trace
```

`demo.py` 只組合正式 CLI 參數；表層與觀察值全部由 `conlang preview` 回傳。`--raw` 顯示完整 CLI 輸出，`--trace` 也展開推導記錄。28 個入口的中文解說列在 `list` 中。

也可直接預覽並修改輸入：

```powershell
./target/debug/conlang.exe preview showcase/luma/luma.lang --sign child --context syn.number=pl --context syn.case=acc
./target/debug/conlang.exe preview showcase/luma/luma.lang --sign Predication --slot subject=inclusive_we --slot property=good --trace
```

自訂句子時可在 Python 使用 `demo.utterance(...)` 組合 marker 與 context 參數；或參照 [past 的完整 CLI 記錄](build/transcripts/past.txt)。這些 marker 是語法內的形態選擇，不是 Python 另寫的推導規則。

## 修改語言

| 檔案 | 用途 |
|---|---|
| [grammar.lang](grammar.lang) | 手寫的語法主體、trait、Paradigm 與巢狀例句 |
| [lexicon.tsv](lexicon.tsv) | 詞根、音形、類別與中英文意思 |
| [build_language.py](build_language.py) | 將規則性的屈折表與論元框架展開成正式 `.lang` |
| [luma.lang](luma.lang) | 完整可執行來源；重新組建時會覆寫 |
| [demo.py](demo.py) | 28 個示範入口與已審閱的預期結果 |

```powershell
python showcase/luma/build_language.py
python showcase/luma/verify.py --quick
```

持續修改請編輯 `grammar.lang`、`lexicon.tsv` 或展開器；若直接改 `luma.lang` 作實驗，先留副本，避免下次組建覆蓋。預期結果不是自動從新輸出回填；規則改了，需先判斷語義是否符合設計，再改示範預期。

## 在工作台查看歷史

在 LangCraft 的開啟專案介面，選取本次產生的 [Luma 專案目錄](build/projects/luma-a00e4f23)。可在 Evolution 查看四個節點，在 Source 檢查各期來源。檔案格式與重播已透過正式應用服務驗證；本交付沒有另做 GUI 操作錄影。

```powershell
./target/debug/conlang.exe open showcase/luma/build/projects/luma-a00e4f23
python showcase/luma/demo.py past --source showcase/luma/build/history/coastal.lang
```

祖語 `palu`「船」在海岸支系依序變成 `halu → salu`；山地支系從祖語變成 `paru`。`build/history/` 的 `.lang` 和 `.chg` 是從真實 store 匯出且核對雜湊的證據，未以手改來源冒充歷時操作。

重跑完整驗證會新增一個專案目錄。**最新位置以 [verification.json](build/verification.json) 的 `history.project` 為準**；本 README 上述路徑指向本次交付版本。

## 驗證與重現

```powershell
python showcase/luma/verify.py --history
cargo run -p conlang-cli --example luma_audit --locked
```

先前露瑪語展示交付（2026-10-06）的 [943 項 CLI 檢查](build/verification.json) 包括以下範圍；新版語法影片的檢查另見 [syntax/build/evidence.json](syntax/build/evidence.json)：

| 檢查 | 數量 |
|---|---:|
| 展示例句，含內部觀察值 | 28 |
| 必須失敗的非法輸入 | 12 |
| 每個詞根的裸形式與意思 | 74 |
| 43 個名詞 × 2 數 × 6 格 | 516 |
| 18 個動詞 × 3 時 × 2 貌 | 108 |
| 句子數／時／貌／肯否／問句／語域組合 | 192 |
| 歷史輸出、重開、祖先不變性 | 12 |
| 重複推導與來源不變性 | 1 |

[語義審核](build/semantic-audit.json) 另外檢查三個巢狀例子的正規化前後語義、四節點 replay、所有儲存 Sign 的身分，以及音變後「船」的意思。完整 trace 與反例錯誤保存在 `build/transcripts/`。

這是展示材料的驗證，不代表整個引擎的新一輪全平台驗收。現有編譯器會回傳 `ONTOLOGY_DEF_CONFLICT_RESOLVED`、`BELONGS_WITHOUT_REFERENCE`，以及尚待加入音變的空 `Core` 所產生的 `BLOCK_EMPTY_WITHOUT_PASS` 警告；原始證據保留它們，沒有宣稱零診斷。

## 重製露瑪語總覽影片

新版 `.lang` 語法影片的神經語音、設定與重製指令見 [syntax/README.md](syntax/README.md#重製影片)。以下保留原 3 分 37 秒語言總覽的製作流程。

需要 Windows 的 `Microsoft Hanhan Desktop` 中文語音、微軟正黑體，以及 Python 的 Pillow、imageio-ffmpeg（或 PATH 內的 FFmpeg）。一般播放不需要安裝這些工具。

```powershell
python -m pip install Pillow imageio-ffmpeg
python showcase/luma/build_video.py
```

若受限環境不允許語音合成，可在具有 Windows 語音權限的 PowerShell 中先執行：

```powershell
./showcase/luma/narrate.ps1 -Manifest ./showcase/luma/build/narration.json
python showcase/luma/build_video.py --reuse-audio
```

`--reuse-audio` 要求旁白 manifest 完全相同，避免使用過期音檔。影片會核對來源與驗證報告雜湊，燒錄字幕並附 `.srt`，最後完整解碼；結果見 [影音驗證](build/video-verification.json)。

`python showcase/luma/audit_delivery.py` 可再檢查來源／影音雜湊、28 段字幕時間、音檔非靜音、嚴格完整解碼與文件連結。本次的 [交付檢查](build/delivery-audit.json) 已通過，並逐畫面檢視了 [實際影片擷取總覽](build/video-contact-sheet.jpg)。
