# 用真實引擎觀察六種能力

這是已讀過基本語法後的操作示範。每篇聚焦一個概念，持續在自己的同一份 `demo.lang` 末尾新增定義，保留先前內容。音形 `a/e/i` 是人造語言的示意材料。

在 repository 根目錄執行 `cargo build -p conlang-cli`。Windows 使用 `target/debug/conlang.exe`，其他平台使用 `target/debug/conlang`。所有命令都從 repository 根目錄執行。

先將以下內容存成 `demo.lang`。這份起點提供音段、兩個詞及其既有的數特徵和意思：

```lang
Symbol a
Symbol e
Symbol i
Class vowel {a, e, i}

sign water:
    syn:
        feature:
            number = enum(singular, plural)
            number = singular
    phon:
        /a/
    sem:
        senses:
            core = WATER

sign fires:
    syn:
        feature:
            number = enum(singular, plural)
            number = plural
    phon:
        /i/
    sem:
        senses:
            core = FIRE
```

```powershell
target/debug/conlang.exe preview demo.lang --sign water
```

應看到 `表層: "a"`、`syn.number = "singular"`、`sem.sense.core = "WATER"`。預設套件可能產生非錯誤診斷；加 `--trace` 可查看推導細節，不需要修改這份語言去消除套件本身的警告。

| 次序 | 一篇一個概念 | 親手改什麼、看什麼 |
|---|---|---|
| 1 | [填槽](01-slots.md) | 對調兩個詞，觀察表層順序 |
| 2 | [特徵傳遞](02-forwarding.md) | 換 filler，觀察構式的 number |
| 3 | [詞形實現](03-realization.md) | 改 context 或規則，觀察詞形 |
| 4 | [語義角色](04-roles.md) | 換詞或改意思，觀察角色內容 |
| 5 | [Paradigm 選擇](05-paradigm.md) | 改 context，觀察選中成員 |
| 6 | [一致性約束](06-constraints.md) | 製造特徵衝突，再修正 |

後面的命令沿用前面新增的內容。若想復原，只移除本篇新增的完整 Sign／Paradigm，或還原自己保留的來源副本；不需要下載 checkpoint，也不用改 Rust。

[返回引擎預覽說明](../引擎預覽與修改比較.md)
