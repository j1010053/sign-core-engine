# 具名音形部分：英語、德語與漢語

本範例使用新語法 `{$slot.verb[head]}`，在這份 checkout 可執行。
完整來源為 [phrases.lang](phrases.lang)，契約見[具名音形部分](../../docs/implementation/phon-parts.md)。
Symbol 表只供正字法診斷，不是三種語言的完整音系。

## 從外層使用

生產者在 `phon: parts:` 定義材料，外層依自己的語序放置：

```lang
phon:
    /{$slot.verb[head]} {$slot.object} {$slot.verb[particle]}/
```

`[head]` 是靜態名稱；`{$slot.verb}` 仍取整體模板。沒有隱含消耗或自動補齊，
所以可以插入其他成分、省略已定義部分，或明寫同一部分兩次。
來源 Sign 的語義不會隨發音次數複製。

從 repository 根目錄執行：

```powershell
cargo run --locked -p conlang-cli -- preview tutorials/phon-parts/phrases.lang --sign ParticleVP --slot verb=GiveUpLexeme --slot object=plan --context syn.order=split --trace
```

預期 `give the plan up`；把 order 改為 `joined` 得到 `give up the plan`。
`verb=PutOffLexeme`、`object=meeting`、`order=split` 得到 `put the meeting off`。

| 呼叫條件 | 預期 |
|---|---|
| GiveUpLexeme + it + split | `give it up` |
| GiveUpLexeme + it + joined | 拒絕：弱代詞必須放在粒子前 |
| LookAfter 填入 ParticleVP | 拒絕：不滿足可分詞項介面 |

## 德語：先決定句法位置，再取部分

```powershell
cargo run --locked -p conlang-cli -- preview tutorials/phon-parts/phrases.lang --sign DEClause --slot verb=Aufstehen3sg --slot subject=er --slot middle=early --context syn.position=final --trace
```

| position | 預期 |
|---|---|
| v2 | `er steht heute früh auf` |
| v1 | `steht er heute früh auf` |
| final | `dass er heute früh aufsteht` |

DEClause 把 position 傳給這次 verb occurrence。Aufstehen3sg 選定 `left`／`right`，
句末形式的 left 是 `//`，right 是 `/aufsteht/`，外層無須切割字串。

## 漢語：插入與重複由構式明寫

```powershell
cargo run --locked -p conlang-cli -- preview tutorials/phon-parts/phrases.lang --sign Bathing --slot actor=ta --slot word=XiZaoLexeme --context syn.expansion=aab --trace
```

| expansion | 預期 | 構式增加的語義 |
|---|---|---|
| bare | 他洗澡 | unmarked |
| perfective | 他洗了澡 | aspect=perfective |
| aab | 他洗洗澡 | event_size=delimitative |

AAB 明寫兩次 `{$slot.word[head]}`。trace 有兩個材料區間和同一來源，
predicate 仍指向一個 XiZaoLexeme。`了` 和量義由 Bathing 的分支明確提供。

## Rust 呼叫

```rust,ignore
let selected = system.evaluate_sign_expression("GiveUpLexeme", &DerivationContext::new())?;
let head = system.realize_sign_part(&selected.value, "head")?;
assert_eq!(head.text, "give");
```

取得完整句子的方式仍是 `derive_with_context` 搭配 `SlotFiller`。
若只定義 parts 而未定義整體模板，可查詢部分；要求整體發音會得到
`PHON_WHOLE_UNDEFINED`。第一版不允許 parts owner 自己另帶整體局部 phon 規則／realization。

舊語法的[英語範例](../english-phrasal-verbs/README.md)及
[德語／漢語對照](../separable-verbs-comparison.md)保留作為回歸基準。
