# .lang 語法與功能：影片分鏡與旁白

中文合成旁白：Microsoft zh-TW-HsiaoChenNeural，語速 -4%，原始音高。畫面為來源與真實 CLI 結果的解說動畫。

所有程式碼均取自附檔，保留原始行號；`…` 表示中間省略。右側為經核對的輸出摘錄，原始診斷與完整 trace 見 `build/transcripts/`。

## 01｜用一個 Sign，寫下音形與意義

01  sign · phon · sem  /  先寫定義，再讓引擎求值

先看一個完整的詞條。sign 宣告孩子，phon 區塊用斜線包住音形。

重點：縮排形成區塊；斜線包住音形。

輸出證據：[`child`](build/transcripts/child.txt)

```powershell
conlang preview demo.lang --sign child --trace
```

語義區塊記錄它的意思。執行預覽後，右邊就能看到讀音、孩子的語義，以及單數特徵。

重點：輸出同時保留表層、特徵與語義。

輸出證據：[`child`](build/transcripts/child.txt)

```powershell
conlang preview demo.lang --sign child --trace
```

## 02｜只改音形，立即比較結果

02  編輯 .lang → preview --compare  /  修改效果看得見

現在只改一行。把原本的音形另存成新版本，其他定義都保留。

重點：先保留 demo.lang，另存修改版本。

輸出證據：[`child`](build/transcripts/child.txt)

```powershell
conlang preview demo.lang --sign child --trace
```

重新執行預覽，並比較兩個版本。你會看到，讀音變了，孩子的意思卻還保留著。

重點：compare 使用相同目標、填槽與 context。

輸出證據：[`edit_phon`](build/transcripts/edit_phon.txt)

```powershell
conlang preview edit-phon.lang --sign child --compare demo.lang --trace
```

## 03｜用 trait 與填槽，限制可組合的詞

03  belongs · slots · [Type]  /  類別是可檢查的條件

trait 定義共用類別，belongs 建立歸屬。填槽旁的方括號，限制可以放進來的詞。

重點：Human 屬於 Noun；head 只接受名詞。

輸出證據：[`word_boat`](build/transcripts/word_boat.txt)

```powershell
conlang preview demo.lang --sign Word --slot head=boat --trace
```

船可以填入名詞槽，動詞吃就會被拒絕。大括號裡的填槽引用，會取出填入的內容。

重點：eat 屬於 Verb，不能填入這個名詞槽。

輸出證據：[`word_invalid`](build/transcripts/word_invalid.txt)

```powershell
conlang preview demo.lang --sign Word --slot head=eat --trace
```

## 04｜宣告特徵範圍，再轉送到語義

04  enum · = · => · $self  /  特徵是有範圍的值

列舉宣告特徵的允許值。這個構式要求單數或複數，預覽時，由上下文條件提供。

重點：enum(sg, pl) 宣告單數／複數的允許值。

輸出證據：[`form_sg`](build/transcripts/form_sg.txt)

```powershell
conlang preview demo.lang --sign PluralForm --slot head=child --context syn.number=sg --trace
```

箭頭把本次構式的數，轉送到語義的數量欄位。裡面原始詞條的單數特徵，仍然保留。

重點：箭頭建立求值規則；$self 指向本次構式。

輸出證據：[`form_pl`](build/transcripts/form_pl.txt)

```powershell
conlang preview demo.lang --sign PluralForm --slot head=child --context syn.number=pl --trace
```

## 05｜依特徵，選擇真正要說出的形式

05  realization · case · base  /  同一個構式產生不同詞形

音形實現區塊，決定這次的表面形式。單數沒有匹配複數分支，就沿用基本模板。

重點：單數走 base，使用原先的音形模板。

輸出證據：[`form_sg`](build/transcripts/form_sg.txt)

```powershell
conlang preview demo.lang --sign PluralForm --slot head=child --context syn.number=sg --trace
```

複數則會選中這一行，加上複數後綴。換成船的詞根，也能套用同一條詞形規則。

重點：符合 pl 時，改用加上 ra 的模板。

輸出證據：[`form_pl`](build/transcripts/form_pl.txt)

```powershell
conlang preview demo.lang --sign PluralForm --slot head=child --context syn.number=pl --trace
```

## 06｜把填槽排成一句話

06  syn.slots · phon 模板  /  孩子、魚、吃 → 孩子吃魚

句子也是一個 Sign。先宣告施事、受事和動詞三個槽，再從命令列填入詞條。

重點：三個具名槽，分別接收三個 Sign。

輸出證據：[`clause_fish`](build/transcripts/clause_fish.txt)

```powershell
conlang preview demo.lang --sign Clause --slot actor=child --slot patient=fish --slot predicate=eat --trace
```

音形模板決定主語、受語、動詞的順序，也在受語後面加上受格標記，得到孩子吃魚。

重點：這一行明寫語序、空格與受格後綴 ke。

輸出證據：[`clause_fish`](build/transcripts/clause_fish.txt)

```powershell
conlang preview demo.lang --sign Clause --slot actor=child --slot patient=fish --slot predicate=eat --trace
```

## 07｜填槽之外，也要寫出誰做了什麼

07  slot_features · sem.roles  /  表層與語義結構各有定義

填槽特徵，指定了這些詞在句子裡的格。受格特徵和剛才的後綴，各有明確的來源。

重點：格特徵在這裡設定；ke 由 phon 模板寫出。

輸出證據：[`clause_fish`](build/transcripts/clause_fish.txt)

```powershell
conlang preview demo.lang --sign Clause --slot actor=child --slot patient=fish --slot predicate=eat --trace
```

語義角色再接入三個詞的意義。結果能分辨孩子是施事，魚是受事，而動作是吃。

重點：角色綁定接入填槽的語義，保留事件結構。

輸出證據：[`clause_fish`](build/transcripts/clause_fish.txt)

```powershell
conlang preview demo.lang --sign Clause --slot actor=child --slot patient=fish --slot predicate=eat --trace
```

## 08｜讓語用條件影響說法

08  prag.feature  /  同一個內容，可以陳述，也可以詢問

語用區塊，記錄說話時的功能與條件。這個簡化範例，用言語行為特徵，區分陳述和詢問。

重點：prag.force 由 context 指定。

輸出證據：[`assertion`](build/transcripts/assertion.txt)

```powershell
conlang preview demo.lang --sign Ask --slot head=child --context prag.force=assertion --trace
```

把上下文條件切換成詢問，就會選中問句分支，並加上句尾的問句標記。

重點：詢問分支加上句尾 ka。

輸出證據：[`question`](build/transcripts/question.txt)

```powershell
conlang preview demo.lang --sign Ask --slot head=child --context prag.force=question --trace
```

## 09｜用 Paradigm 自動選取繫詞

09  paradigm · map autofill · $slot  /  複數主語，自動搭配複數成員

箭頭也能讀取填槽的特徵。這裡先取得主語的數，再由自動填槽功能，呼叫繫詞範式。

重點：$slot.subject 讀取已填入的主語。

輸出證據：[`copula_sg`](build/transcripts/copula_sg.txt)

```powershell
conlang preview demo.lang --sign Predicate --slot subject=child --trace
```

主語改成孩子們，範式便選出複數繫詞。呼叫端只需填主語，不必手動選成員。

重點：傳入 children，即選到 copula_pl。

輸出證據：[`copula_pl`](build/transcripts/copula_pl.txt)

```powershell
conlang preview demo.lang --sign Predicate --slot subject=children --trace
```

## 10｜把一致性寫成可執行的約束

10  constraints · equal  /  規則不成立，就拒絕推導

約束區塊，描述必須滿足的條件。這裡要求兩側的數相等，兩個單數就可以通過。

重點：這個 Pair 要求左右兩側的數相等。

輸出證據：[`pair_ok`](build/transcripts/pair_ok.txt)

```powershell
conlang preview demo.lang --sign Pair --slot left=child --slot right=fish --trace
```

換成一個單數和一個複數，引擎直接拒絕。展示功能，也要展示錯誤如何被攔下。

重點：退出碼為 1；不會產生不合法的表層。

輸出證據：[`pair_invalid`](build/transcripts/pair_invalid.txt)

```powershell
conlang preview demo.lang --sign Pair --slot left=child --slot right=children --trace
```

## 11｜用 when 累積多條符合的規則

11  when · 類別 guard  /  多個成立分支都能提供結果

條件規則可以補充特徵。這裡先把兩個欄位設為否，再檢查填入的詞，是否屬於人類。

重點：本例的預設值刻意設為 no。

輸出證據：[`when_boat`](build/transcripts/when_boat.txt)

```powershell
conlang preview demo.lang --sign Describe --slot head=boat --trace
```

填入孩子時，兩個條件都成立，所以兩個欄位都更新為是。也就是說，多個分支的結果可以累積。

重點：兩個 guard 都成立，兩個欄位都變成 yes。

輸出證據：[`when_human`](build/transcripts/when_human.txt)

```powershell
conlang preview demo.lang --sign Describe --slot head=child --trace
```

## 12｜把 Sign 呼叫放進另一個呼叫

12  Sign application  /  船 → 小船 → 兩艘小船

構式可以一層一層組合。先把船放進指小構式，得到小船，同時保留船的語義。

重點：Small 加上 ni，同時保留船的語義角色。

輸出證據：[`small`](build/transcripts/small.txt)

```powershell
conlang preview demo.lang --sign Small --slot head=boat --trace
```

再把整個小船構式，填進數量構式。畫面上這行巢狀呼叫，就能產生兩艘小船的形式。

重點：由內向外：boat() → Small(...) → Two(...)。

輸出證據：[`nested`](build/transcripts/nested.txt)

```powershell
conlang preview demo.lang --sign TwoSmallBoats --trace
```

## 13｜讓模板的型別也能帶參數

13  trait Box<T> · belongs Box<Noun>  /  共用結構，替換填槽限制

模板也能帶型別參數。這裡的 T 代表填槽類別，建立名詞版本時，就用名詞類別替換它。

重點：Noun 代入 T，head 就接受名詞。

輸出證據：[`generic_noun`](build/transcripts/generic_noun.txt)

```powershell
conlang preview demo.lang --sign NounBox --slot head=boat --trace
```

代入動詞類別，就能接受動詞；名詞版本仍會拒絕動詞。重用模板，也保留型別檢查。

重點：同一模板能供名詞與動詞版本重用。

輸出證據：[`generic_verb`](build/transcripts/generic_verb.txt)

```powershell
conlang preview demo.lang --sign VerbBox --slot head=eat --trace
```

## 14｜先宣告符號，再整理符號類別

14  Symbol · Class  /  音系資料也寫在同一份 .lang

音系資料也能寫在同一份檔案。先宣告可用的符號，詞條的音形，再由這些符號組成。

重點：Symbol 宣告可用符號；p、a、l、u 組成 palu。

輸出證據：[`boat`](build/transcripts/boat.txt)

```powershell
conlang preview demo.lang --sign boat --trace
```

接著，用符號集合把母音和子音分組，方便規則引用。定義集合本身，並不會自動限制音節形狀。

重點：Class 命名符號集合；不會自動限制音節形狀。

輸出證據：[`boat`](build/transcripts/boat.txt)

```powershell
conlang preview demo.lang --sign boat --trace
```

## 15｜加入全域音形規則，查看實際變化

15  global trait · phon · p => h  /  本次推導中的音形處理

接下來，在副本加入全域音形規則。船的來源音形仍然保留，詞條本身沒有被改寫。

重點：另存 phonology.lang，再附加全域規則。

輸出證據：[`boat`](build/transcripts/boat.txt)

```powershell
conlang preview demo.lang --sign boat --trace
```

推導時，p 會變成 h，船的意思保持不變。這裡展示的是共時音形處理，歷史版本則由變更檔管理。

重點：這是 .lang 的共時規則；歷史節點另由 .chg 管理。

輸出證據：[`phonology`](build/transcripts/phonology.txt)

```powershell
conlang preview phonology.lang --sign boat --compare demo.lang --trace
```

## 16｜比較內部語義，追查規則來源

16  --compare · --trace  /  可執行，也可檢查的語言來源

最後，只把孩子的意思改成人。即使表層形式相同，比較模式仍能找出內部語義的差異。

重點：表層相同，也能找出內部語義的改動。

輸出證據：[`edit_meaning`](build/transcripts/edit_meaning.txt)

```powershell
conlang preview edit-meaning.lang --sign child --compare demo.lang --trace
```

開啟推導紀錄，還能追到命中的規則和來源行。從編寫、執行到檢查，就是這份語法展示的完整流程。

重點：完整來源、命令與 trace，請見展示目錄。

輸出證據：[`form_pl`](build/transcripts/form_pl.txt)

```powershell
conlang preview demo.lang --sign PluralForm --slot head=child --context syn.number=pl --trace
```
