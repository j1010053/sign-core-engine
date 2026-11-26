# .lang 語法與功能展示

**[播放 5 分 22 秒語法影片](build/lang-syntax.mp4)**：1080p、台灣中文神經語音、繁體中文字幕。畫面並排呈現 `.lang` 原始碼、正在解說的行、正式 CLI 命令及真實輸出，展示從撰寫、修改到檢查的流程。

以露瑪語的孩子、魚、船等詞彙作為範例，介紹本專案的核心語法。每段程式碼都來自可執行的 [demo.lang](demo.lang)，保留來源行號；影片中的省略處有明確標示。

- [影片章節與時間](CHAPTERS.md)
- [完整旁白與執行命令](SCRIPT.md)
- [繁體中文字幕 SRT](build/lang-syntax.zh-TW.srt)
- [完成影片的畫面擷取總覽](build/video-contact-sheet.jpg)
- [新版旁白 18 秒試聽](build/voice-preview.mp3)；[語音調整與前後比較](VOICE_REVIEW.md)

## 展示的語法與功能

| 語法 | 可觀察的功能 |
|---|---|
| `sign`、`phon`、`sem.senses` | 定義音形與意義，預覽時同時得到表層和語義 |
| `trait`、`belongs`、`slots`、`[Noun]` | 共用類別及限制填槽，拒絕把動詞填進名詞槽 |
| `enum`、`=`、`=>`、`$self` | 宣告特徵範圍，將這次構式的數轉送到語義 |
| `realization`、`case`、`base` | 依單複數選擇音形模板，將 `tama` 變成 `tamara` |
| `{$slot.actor}` 等填槽引用 | 依模板組成 `tama pikake maka`「孩子吃魚」 |
| `slot_features`、`sem.roles` | 指定格特徵，保留施事、受事與動作的語義結構 |
| `prag.feature` | 依語用條件加入問句標記 `ka` |
| `paradigm`、`map … autofill`、`$slot` | 讀取主語的數，自動選取繫詞成員 |
| `constraints`、`equal` | 接受一致的輸入，拒絕單複數衝突 |
| `when` | 多個成立的條件分支都能更新特徵 |
| `Two(head: Small(head: boat()))` | 以巢狀 Sign application 組出「兩艘小船」 |
| `trait Box<T>`、`belongs Box<Noun>` | 重用帶型別參數的模板，保留填槽檢查 |
| `Symbol`、`Class`、`global trait` | 宣告符號及集合，套用全域共時音形規則 |
| `preview --compare --trace` | 比較表層與語義差異，追到命中的規則和來源行 |

## 直接執行

以下從 `sign-core-engine/` 執行。需要本專案的 Rust 工具鏈；若已有編譯好的 CLI，可跳過第一行。

```powershell
cargo build -p conlang-cli --bin conlang --locked
./target/debug/conlang.exe preview showcase/luma/syntax/demo.lang --sign child
./target/debug/conlang.exe preview showcase/luma/syntax/demo.lang --sign PluralForm --slot head=child --context syn.number=pl --trace
./target/debug/conlang.exe preview showcase/luma/syntax/demo.lang --sign Clause --slot actor=child --slot patient=fish --slot predicate=eat --trace
./target/debug/conlang.exe preview showcase/luma/syntax/demo.lang --sign Predicate --slot subject=children --trace
```

預期表層依序是 `tama`、`tamara`、`tama pikake maka`、`tamara meli ri`。

影片為方便閱讀，以 `conlang` 表示 CLI 執行檔，檔名相對於本 `syntax/` 目錄。完整 transcript 保留每次使用的參數。

## 試著改一行

三份副本保留在目錄內，可直接對照來源並執行：

| 檔案 | 與 demo.lang 的差異 | 已驗證結果 |
|---|---|---|
| [edit-phon.lang](edit-phon.lang) | `child` 的 `/tama/` 改成 `/tami/` | 表層改變，`CHILD` 不變 |
| [edit-meaning.lang](edit-meaning.lang) | `core = CHILD` 改成 `core = PERSON` | 表層相同，語義差異仍被找出 |
| [phonology.lang](phonology.lang) | 附加全域 `phon: p => h` | 船從 `palu` 實現成 `halu`，來源音形與 `BOAT` 保留 |

```powershell
./target/debug/conlang.exe preview showcase/luma/syntax/edit-phon.lang --sign child --compare showcase/luma/syntax/demo.lang --trace
./target/debug/conlang.exe preview showcase/luma/syntax/edit-meaning.lang --sign child --compare showcase/luma/syntax/demo.lang --trace
./target/debug/conlang.exe preview showcase/luma/syntax/phonology.lang --sign boat --compare showcase/luma/syntax/demo.lang --trace
```

反例也可直接執行；以下命令應回傳失敗，而非產生表層：

```powershell
./target/debug/conlang.exe preview showcase/luma/syntax/demo.lang --sign Word --slot head=eat
./target/debug/conlang.exe preview showcase/luma/syntax/demo.lang --sign Pair --slot left=child --slot right=children
```

## 範例範圍與證據

這是一份逐項說明語法機制的精簡來源。例如 `Describe` 的預設值是為了呈現 `when` 的效果；`Clause` 的受格特徵由 `slot_features` 指定，後綴 `ke` 則由音形模板明寫，不能推論所有名詞遇到受格都會自動加上該後綴。`Class` 宣告符號集合，也不會自行施加音節限制。全域 `p => h` 示範 `.lang` 共時推導中的音形規則；持久化歷史與 `.chg` 另見 [Luma 完整語言展示](../README.md#在工作台查看歷史)。

本影片的 [CLI 證據](build/evidence.json) 包含 **33 次真實執行、其中 7 次預期拒絕**，驗證表層、內部特徵與語義、型別／列舉／約束錯誤、修改比較，以及重複推導和來源不變性。每份來源與 CLI 都記錄 SHA-256。這些是本語法影片的驗證範圍，與先前完整語言展示的 943 項報告分開。

目前 CLI 仍會回傳 `ONTOLOGY_DEF_CONFLICT_RESOLVED`、`BELONGS_WITHOUT_REFERENCE`、`CONSTRUCTION_MEANING_MISSING` 等診斷；逐概念簡化的構式也可能缺少完整 meaning pole。影片摘錄重點輸出，完整警告與錯誤保留於 [transcripts](build/transcripts)，沒有宣稱零警告或全引擎驗收完成。

重跑 CLI 證據：

```powershell
python showcase/luma/syntax/verify.py
```

此命令會依 `demo.lang` 重新產生三份對照副本，覆寫它們及 `build/evidence.json`。若要保留自己的修改，請另存檔名。實際結果必須符合腳本內明寫的預期值，不會用新輸出自動回填預期。

## 重製影片

畫面為程式碼解說動畫。輸出使用 H.264／AAC，附燒錄字幕及 SRT；製作需要 Windows 的微軟正黑體、Consolas，以及 Python 的 Pillow、edge-tts 和 FFmpeg。新版使用 Microsoft `zh-TW-HsiaoChenNeural`，設定見 [voice.json](voice.json)。

語音合成需要網路，會將 manifest 中的旁白文字傳送至 Microsoft；不會讀取或上傳 `.lang` 來源。此次製作已取得使用者明確同意。`--reuse-audio` 可使用既有音檔離線重製影片。

```powershell
python -m pip install Pillow imageio-ffmpeg edge-tts==7.3.1
python showcase/luma/syntax/build_video.py --prepare
python showcase/luma/syntax/speech.py
python showcase/luma/syntax/build_video.py --reuse-audio
python showcase/luma/syntax/audit_delivery.py
```

`--prepare` 產生分鏡、旁白稿與 manifest；`--reuse-audio` 會核對旁白、聲音設定與音檔雜湊。製作腳本核對來源、CLI 與證據，從實際音檔計算字幕時間，統一整軌音量、完整解碼完成的影片，並擷取 32 個畫面供檢視。合成證據見 [speech-generation.json](build/speech-generation.json)，音量處理見 [audio-mastering.json](build/audio-mastering.json)。

結果見 [影音驗證](build/video-verification.json) 與 [交付核對](build/delivery-audit.json)。更多語法及進階功能見 [專案教學目錄](../../../tutorials/README.md)。
