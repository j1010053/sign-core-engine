# 從英文片語動詞到德語分離動詞與漢語離合詞

**這次列出的核心形式都能用現有 `.lang` 描述，不需要新增引擎原語。**
可執行來源分別是 [德語](german-separable-verbs/phrases.lang)與
[漢語](mandarin-separable-verbs/phrases.lang)；英文前例見[原教學](english-phrasal-verbs/README.md)。

三者共享「一個詞項／構式有不連續的形式」，但許可條件不同：

| 語言／本例範圍 | 控制條件 | `.lang` 表示 |
|---|---|---|
| 英語 `give up`、`put off` | 義項、受詞形式與可選語序 | `order` 分支＋受詞 `slot_features` |
| 德語 `aufstehen` | 限定動詞在 V2、V1 或句末；非限定形式另選 | `clause` 分支＋stored Sign／Paradigm |
| 漢語動賓式離合詞 | 各詞允許的體、重疊、量化與參與者配置 | 詞項內 `case`、有型別的插入槽與語義／語用特徵 |

共同做法是先把整體義項、參與者與構式身分保留下來，再選形式。
不能只新增 `separable=true` 就期待引擎推導三種語言各自的限制。
來源中的 feature 名稱都是本例作者定義，並非引擎內建語言知識。

## 德語：句法位置控制分離

`Aufstehen` 是同一個 Sign，必填 `subject`，可填時間成分 `middle`，
`clause = enum(v2, v1, verb_final)` 由呼叫端提供。沒有另一個可以任意開關的 `split` feature。

| 請求 | 實際表層 |
|---|---|
| `clause=v2`，`subject=er`，`middle=early` | `er steht heute früh auf` |
| `clause=v1`，同一組槽值 | `steht er heute früh auf` |
| `clause=verb_final`，同一組槽值 | `dass er heute früh aufsteht` |
| V2，省略時間槽 | `er steht auf` |

核心片段如下；完整來源另有類別、語義與槽宣告：

```lang
phon:
    /{$slot.subject} steht {$slot.middle} auf/
case [syn.clause]:
    [v1]:
        phon:
            /steht {$slot.subject} {$slot.middle} auf/
    [verb_final]:
        phon:
            /dass {$slot.subject} {$slot.middle} aufsteht/
    base:
        phon:
            /{$slot.subject} steht {$slot.middle} auf/
```

這是 SignContext fragment 替換構式的深層模板，沒有在字串產生後移動單字。
`GET_UP`、參與者、時間角色及 SignId 維持不變；本例對應的 `prag.force` 分別為
`assertion`、`question`、`embedded`，避免把陳述、問句與嵌入小句完全視為同一功能。
`participant` 是共用的寬泛參與者角色，不把 `verstehen` 的主體一律分析成施事。
V1 也可以用於其他句式，本例只選一般是非問句的讀法。

德語句框與 V1／V2／動詞句末的分工，參見
[IDS 的句框分析](https://grammis.ids-mannheim.de/kontrastive-grammatik/4473)。
分離動詞在不定詞、分詞與動詞句末的連寫，參見
[官方正字法 §34](https://grammis.ids-mannheim.de/rechtschreibung/6153)。

### 不可分、同形異義與非限定形式

`Verstehen` 產生 `er versteht es`、`versteht er es`、`dass er es versteht`，
沒有 `ver` 分離的分支。`umfahren` 則分成兩個義項：

| Sign | V2 | 動詞句末 |
|---|---|---|
| `UmfahrenKnockOver`，撞倒 | `er fährt das Schild um` | `dass er das Schild umfährt` |
| `UmfahrenBypass`，繞過 | `er umfährt das Schild` | `dass er das Schild umfährt` |

兩個句末形式拼字相同，但詞項身分、詞義及實際重音不同。
測試驗證相同字串不會抹掉義項差別；本例未建立聲學／重音表示。
參見 [IDS 的同形異義前綴動詞](https://grammis.ids-mannheim.de/progr@mm/6960)。

非限定形用**各自有身分的 stored Sign** 與既有 Paradigm 選取：

| `form` | `AufstehenWord` | `VerstehenWord` |
|---|---|---|
| `infinitive` | `aufstehen` | `verstehen` |
| `zu_infinitive` | `aufzustehen` | `zu verstehen` |
| `participle` | `aufgestanden` | `verstanden` |

`aufgestanden` 的不規則詞幹已明寫於詞庫，沒有假裝 `stehen + ge + t` 能生成它。
這也不是「所有分離動詞都機械插入 ge」的規則。
詞形及完成式助動詞可核對 [Duden：aufstehen](https://www.duden.de/rechtschreibung/aufstehen)、
[Duden：verstehen](https://www.duden.de/rechtschreibung/verstehen)。

`AufstehenModal` 用名義型別 `[aufstehen_inf]` 限定 predicate，產生
`er muss heute früh aufstehen`；`AufstehenPerfect` 用 `[aufstehen_part]`，產生
`er ist heute früh aufgestanden`。語義分別記錄 necessity 與 perfect，不混同於簡單現在式。
以 `aufzustehen` 填 modal 的 predicate 會被拒絕。

另外，autofill 可以被顯式填槽取代，因此 `AufstehenWord`／`VerstehenWord`
在 `case` 分支中再以 `slot_features member.form = ...` 驗證形態要求。
`form=participle` 搭配顯式 `member=aufstehen_zu` 會報固定特徵衝突，不能繞過選形。

## 漢語：受限制的內部擴展

本例限於普通話／華語的動賓式離合詞常見讀法，不把所有雙音節動詞都當成離合詞，
也不宣稱涵蓋各地區、語域與分析傳統。例句用繁體字，未建立語音、聲調或變調。

| Sign／請求 | 實際表層 | 內部表示的差異 |
|---|---|---|
| `XiZao`，`bare` | 他洗澡 | 體未指定 |
| `perfective` | 他洗了澡 | `aspect=perfective` |
| `experiential` | 他洗過澡 | `aspect=experiential` |
| `aab` | 他洗洗澡 | `event_size=delimitative` |
| `one_event` | 他洗個澡 | 單次事件的簡化表示 |
| `final_le` | 他洗澡了 | `prag.update=new_situation`；體未指定 |
| `XiZaoDuration`，時量槽 | 他洗了半個小時的澡 | 時量角色指向 `half_hour` |
| `JianMian`，`with_partner` | 我跟他見面 | co-participant 在介詞式成分中 |
| `one_meeting` | 我見他一面 | 同一 co-participant，並標單次事件 |
| `aab` | 我跟他見見面 | 同一 co-participant，輕量／短時讀法 |
| `JianMianCount`，次數槽 | 我跟他見過三次面 | 經驗體＋frequency 角色 |
| `BangMang`，`for_beneficiary` | 我給他幫忙 | beneficiary 在動詞前 |
| `internal_de` | 我幫他的忙 | 同一 beneficiary 在內部的字結構中 |
| `JianMianBare`／`BangMangBare` | 我們見面／我們幫忙 | 另一參與者未明說 |

「見他一面」「見過三次面」「見見面」可核對
[上海大學的離合動詞例解](https://sdyywz.shu.edu.cn/info/1023/2007.htm)。
時量、數量等插入成分不只有位置效果，也會改變量化與語用；參見
[陳淑梅：動賓式離合詞與度量成分的插入](https://ling.ccnu.edu.cn/info/1047/1817.htm)。
`個` 的輕量／不定性與「重疊」的完整語用並未由這幾個 enum 窮盡；表中是本例選取的讀法。

核心形式仍是 Sign 層分支，例如：

```lang
case [syn.expansion]:
    [perfective]:
        phon:
            /{$slot.actor}洗了澡/
    [experiential]:
        phon:
            /{$slot.actor}洗過澡/
    [aab]:
        phon:
            /{$slot.actor}洗洗澡/
```

另外以 feature expression 的 `case` 計算 `sem.aspect`、`sem.event_size` 與
`prag.update`。因此「洗澡→洗了澡」保留詞項身分和施事，但**不宣稱完整語義相等**。
相對地，本例「我給他幫忙／我幫他的忙」的核心語義與 beneficiary 完整保留。
`澡`、`面`、`忙` 沒有被硬解讀成自由名詞「澡物／臉／忙碌」再作逐詞相加。

不能一概排除「洗澡了」：句末 `了` 可標示新情況，本例為它保留獨立讀法，
不把它當成錯放的完成體助詞。參見
[Open University 的句末了說明](https://www.open.edu/openlearn/mod/oucontent/view.php?id=108579&section=6)。
這不表示僅憑位置即可判定所有 `了` 的用法，也沒有把未標體等同於「未完成」。

`duration [ZHDuration]` 與 `count [ZHMeetingCount]` 是有型別的必要槽；
拿 `ta` 填 duration、少填 duration、要求不存在的 `gap` 都會報錯。
`XiZao` 的 expansion 不包含 `abab`，不會生成「洗澡洗澡」。
未明說對方的 `JianMianBare`／`BangMangBare` 沒有可直接追加的 `object` 槽；
要表示對方須選已授權的 partner／beneficiary 構式。
這些限制是本例的詞項契約，不是對所有口語形式作普遍的排除判斷。

## 執行與修改

從 repository 根目錄執行：

```powershell
cargo run -p conlang-cli -- preview tutorials/german-separable-verbs/phrases.lang --sign Aufstehen --slot subject=er --slot middle=early --context syn.clause=v2 --trace
cargo run -p conlang-cli -- preview tutorials/german-separable-verbs/phrases.lang --sign Aufstehen --slot subject=er --slot middle=early --context syn.clause=verb_final
cargo run -p conlang-cli -- preview tutorials/german-separable-verbs/phrases.lang --sign AufstehenWord --context syn.form=zu_infinitive
cargo run -p conlang-cli -- preview tutorials/mandarin-separable-verbs/phrases.lang --sign XiZao --slot actor=ta --context syn.expansion=perfective --trace
cargo run -p conlang-cli -- preview tutorials/mandarin-separable-verbs/phrases.lang --sign XiZaoDuration --slot actor=ta --slot duration=half_hour
cargo run -p conlang-cli -- preview tutorials/mandarin-separable-verbs/phrases.lang --sign BangMang --slot actor=wo --slot beneficiary=ta --context syn.frame=internal_de
```

必要的 `clause`、`form`、`expansion`、`frame` 缺值時報錯，不會任意選一個結果。
型別不符、enum 外的值或不合法顯式填槽都以非零狀態結束。
這些是**生成時的許可／拒絕**，不是把任意德文或中文輸入反向判句。

德語採原拼字作為診斷音段，句首大小寫與標點未處理；漢字暫作代理音段，並被列入
診斷用 `Class vowel` 以通過音韻邊界。這不表示漢字是元音，也不是語音學分析。

## 本例的範圍與後續機制

本頁的舊語法 fixture 保留作回歸基準。2026-11-27 新增的
[`phon: parts:` 三語範例](phon-parts/README.md)已能從外層取得明確公開的音形部分。

| 需求 | 本次結論與最小方案 |
|---|---|
| 本例的分離、相鄰、插入與明確配價 | 已能執行；新增引擎機制數為零。 |
| 全套德語人稱、數、時態與詞形 | 本例限定三單有限動詞；先擴充詞庫、Paradigm 與一致特徵，屬語法資料工作，不能把目前模板視為完整德語。 |
| 德語任意前域／中域／後域、嵌套動詞群 | 目前只有主詞前置 V2、是非問句 V1 與 dass 句末的診斷構式。可先用更多既有 typed slots／構式組合，未證明必須新增通用移位引擎。 |
| 所有離合詞自動允許相同擴展 | 不應如此實作。先逐詞記錄可用的擴展 family 與參與者位置；部分離合詞、動補式與主謂式仍未覆蓋。 |
| 統一時量有無的單一入口 | 本例用獨立構式與必要槽保持配價明確；可先由既有 Sign case／入口選擇構式，條件配價的統一寫法未在此驗證。 |
| 把原子 `/aufstehen/` 或 `/洗澡/` 的內部交給外層組合 | 整體 slot 插值仍不拆字串。新範例由來源宣告 `phon: parts:`，以 `{$slot.verb[left]}`／`{$slot.word[head]}` 引用具名部分。不能以空白／字數猜結構。 |
| 任意巢狀 source application 的不同 context | 前例已發現 context 傳入未宣告 feature 的子構式會失敗。本例固定詞形使用 typed stored Sign，避開該路徑；若要普遍解決，最小方向是明確的 application context 範圍，並保留頂層未知 feature 錯誤。 |
| 所有變體一次輸出 | 呼叫端列舉合法 enum 值，逐一完整推導；無須新增分離動詞專用語法。 |

除上述具名部分機制外，其餘延伸不因本次實作自動完成。本例的重疊是詞項內模板，沒有冒稱已實作任意音節／
詞素複製；stored 不規則詞形也沒有冒稱是生產性音變規則。

## 驗證證據

引擎輪廓：不可變 Language／Sign、typed slots、四維 token；確定性的共時推導。
來源經 parse／語義驗證／compile，再從 `derive_with_context` 進入完整實現與音韻流程。
Sign `case` 採先命中，分支錯誤不回退。本次沒有歷時時間、亂數、持久化或引擎變更。

```powershell
cargo test -p conlang-language --test separable_verbs_crosslingual --locked --offline
cargo test -p conlang-cli --test separable_verbs_crosslingual --locked --offline
```

2026-11-07，Windows 現有工作目錄（含先前未提交內容）：

| 測試 | 證據 |
|---|---|
| [語言引擎](../crates/language/tests/separable_verbs_crosslingual.rs) | 10 通過，0 失敗，0 忽略：表層、身分／角色、語義與語用差異、同形異義、詞形選擇、錯誤填槽、來源不變與 canonical round trip |
| [正式 CLI](../crates/cli/tests/separable_verbs_crosslingual.rs) | 4 通過，0 失敗，0 忽略；27 次程序呼叫：表層與語義輸出、trace、錯誤狀態及無成功表層 |

這是新範例的局部驗證，沒有執行全 workspace／GUI，也未驗收完整德語或漢語文法。
