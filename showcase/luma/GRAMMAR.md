# Luma 露瑪語：語法小冊

Luma 是為 LangCraft 設計的原創展示語言，設定為河岸聚落的語言。`luma` 意為「人」。這是一套能敘述生活、提出問題、發出指令與轉述話語的小型語言，不是現存民族的語言，也不聲稱具備自然語言的完整表達範圍。

## 音系與書寫

- 五個母音：`a e i o u`；九個子音：`p t k m n s h l r`。
- 字母按 IPA 的一般音值閱讀；`r` 設計為齒齦顫音。詞根採 `(C)V` 音節，可有元音相接；重音設計在倒數第二音節。
- 本版本引擎驗證音段輸出。IPA 發音與重音是語言設計說明，未加語音合成或韻律運算；影片旁白讀中文解說。
- 空格分詞；後綴直接連寫。大小寫不區分詞義。同音詞（如 `meli`「朋友／好」）由詞類與構式區分。
- 74 個詞根收在 [詞典](DICTIONARY.md)，另有三個人稱代詞 `mi`「我」、`ti`「你」、`ni`「包括聽者的我們」；共 77 個內容詞／代詞詞根。語法助詞和零標記另計。

## 名詞

一般順序是 **詞根－數－格**。單數不標記，複數 `-ra`。不標記數時，展示的讀法為單數／一般指稱；不宣稱引擎自動在缺席 feature 裡寫入 `sg`。

| 格 | 後綴 | tama「孩子」 | 用途 |
|---|---|---|---|
| 主格 nom | Ø | tama | 主語 |
| 受格 acc | -ke | tamake | 受事 |
| 屬格 gen | -no | tamano | 所有者 |
| 處格 loc | -se | tamase | 所在地 |
| 與格 dat | -li | tamali | 接受者 |
| 工具格 ins | -to | tamato | 工具 |

`tama-ra-ke` → `tamarake`「孩子們（受格）」；所有名詞詞根都有 2 × 6 個有標記 context 的組合。

代詞 `mi / ti / ni` 的數已固定，分別是單／單／複。格後綴照常接上：`mike`「我（受格）」、`tili`「給你」。把 `mi` 強制當複數會報衝突。第三人稱詞根 `si` 可形成 `sira`，不區分性別。

## 動詞

動詞不與主語作人稱一致。順序是 **詞根－時－貌**。

| 特徵 | 標記 | maka「吃」 |
|---|---|---|
| 現在 present | Ø | maka |
| 過去 past | -ta | makata |
| 未來 future | -lu | makalu |
| 單純 simple | Ø | maka |
| 進行 progressive | -na | makana |
| 過去進行 | -ta-na | makatana |
| 未來進行 | -lu-na | makaluna |

`past + simple` 的中文展示譯成「吃了」，是過去事件的自然翻譯，沒有宣稱 `simple` 代表完成體。

## 基本句法

基本語序 **SOV（主語－受語－動詞）**。格位由構式約束當次填入，原詞根保持不變。

```text
tama      pika-ke   maka
孩子      魚-受格   吃
孩子吃魚。

tama-ra   pika-ke   maka-ta
孩子-複數 魚-受格   吃-過去
孩子們吃了魚。
```

- 不及物：`ama nomata`「母親睡了」。
- 雙及物：`ama pikake tamali mitata`「母親把魚給了孩子」。順序 S－受事－接受者－V。
- 處所：`tama lenase pumi`「孩子在河裡游泳」。
- 工具：`apa paluke takuto pata`「父親用石頭造船」。

及物、不及物、雙及物是不同的 verb trait。把「睡」填進需要及物動詞的構式會拒絕；Transfer 的接受者限制為人。

## 否定、問句、禮貌與命令

- `mo` 緊接在動詞前：`tama pikake mo maka`「孩子不吃魚」。
- `ka` 在句尾標問句：`tama pikake maka ka`「孩子吃魚嗎？」。
- 疑問詞 `ma`「誰」、`ki`「什麼」留在原論元位置：`tama kike maka ka`「孩子吃什麼？」。
- `he` 在句首標尊敬語域：`he tamara pikake mo makata ka`「請問，孩子們沒有吃魚嗎？」。
- 命令省略主語、預設聽者：`he numake numi`「請喝水」；`pikake mo maka`「別吃魚」。

引擎把肯否放在 `sem.polarity`，把言語行為、語域放在 `prag.force/register`。陳述產生 `commitment=asserted`，疑問產生 `unasserted`。這是展示語的明訂編碼，不能從問句推論說話者相信命題為假。

## 名詞組與構詞

| 結構 | 例子 | 解讀 |
|---|---|---|
| 所有者-GEN ＋ 名詞 | amano palu | 母親的船 |
| 形容詞 ＋ 名詞 | nuli palu | 新船 |
| 動詞 ＋ -mi | sela-mi | 唱歌的人／歌者 |
| 名詞 ＋ -ni | palu-ni | 小船 |
| 數詞 ＋ 名詞 | ne paluni | 兩艘小船 |
| 名詞 e 名詞 | ama e tama | 母親和孩子 |

數詞後不再加複數後綴，但組合保留數資訊；`one` 是單數，`two` 至 `five` 是複數。並列組合為複數，不在整組末尾再加 `-ra`。一般衍生名詞、所有格組與形容詞組可在最外層增加數、格後綴；此版本用模板分支表達後綴，不使用尚未支援的插入規則。

`TwoSmallBoats` 在來源中實際呼叫 `CountedNoun(quantity: two(), head: Diminutive(head: boat()))`。內部語義保留 TWO → SMALL_ENTITY → BOAT 的角色結構，並非只存一句翻譯。

## 表語與轉述

表語句為 **主語－性質－繫詞**。繫詞的單數形式是 `i`，複數是 `ri`，由 `Copula` Paradigm 自動選取。

- `mi meli i`「我很好」。
- `ni meli ri`「我們很好」。
- `tamara niki ri`「孩子們很小」。此例把 `PluralNoun(head: child())` 作為主語。

表語構式從主語取得 `number`；直接填入尚未指定數的裸詞根不能假裝已確定一致關係。使用已帶數的代詞、`PluralNoun` 或具體 applied Sign。錯誤的單數繫詞不能配複數主語。

轉述用 **說話者 lo 內容 loma**：`nalo lo ni meli ri loma`「長者說我們很好」。`Report` 的 content role 保存被嵌入命題，不把所有語義攤平成一個字串。

## 示範歷史

三條規則形成四個不可變快照；期別是虛構敘事標籤。

```text
祖語：palu「船」
├─ 海岸語 p → h：halu
│  └─ 現代海岸語 h → s：salu
└─ 山地語 l → r：paru
```

規則加入 `Core` 的 phon 層，經末端管線作用於實現結果；詞根儲存形式和 BOAT 意義保持。`pika`「魚」也得到 `hika / sika`，沒有相關音段的 `tama` 保持。祖語 `salu`「海」與現代海岸語「船」同音，是這組音變造成的詞彙合流，不代表意義合併。

`p → h` 再 `h → s` 必須保留順序；山地分支從祖語出發，不接續海岸語。專案保存規則 `.chg`、來源快照與身分 manifest，重開時由正式 persistence 層驗證。

## 實作範圍

這個展示涵蓋音段、詞彙、屈折、派生、五類論元結構、名詞組、巢狀 Sign、語義角色、語用、Paradigm 與可重播音變。沒有實作自由翻譯、自然語言輸入解析、詞序自由變換、完整關係子句、量詞作用域、對話記憶、語音合成或人口演化；展示影片不暗示這些能力。

句子中的數與時貌選擇，先以明示的形態 Sign 傳入，再由 `slot_features` 唯讀引用它們。零標記使用 `//`；已實現在名詞／動詞上的標記不重複發音。這是目前引擎的實際流程：slot binding 早於 autofill，所以不把尚未自動填入的槽當作 feature 來源。繫詞則在主語明示後，使用已驗證的 autofill 流程。
