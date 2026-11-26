# 02｜Sign：讓自己的詞完成推導

上一篇：[Class](01-class.md) · [課程目錄](../README.md#course) · 下一篇：[trait](03-trait.md)

保留前兩篇的 Symbol 與 Class，在同一份 `my-language.lang` 末尾加入一個 Sign：

```lang
sign dog:
    phon:
        /dog/
    sem:
        senses:
            core = DOG
```

Sign 把形式與意思放在一起。`dog` 是你自訂的名稱，`/dog/` 是深層音形，`DOG` 是義項的 gloss。這是練習語言，不是英語分析。

```sh
cargo run -p conlang-cli -- preview my-language.lang --sign dog
```

查看 `表層: "dog"` 和 `sem.sense.core = "DOG"`。把 /dog/ 改成 /god/ 再執行，表層跟著改；只改 DOG，表層不變而意思改變。你可自行改名，並同步修改 --sign。新發音若使用未宣告音段，先補 Symbol。

需要比較時，修改前用 `Copy-Item my-language.lang before.lang` 保存副本；修改後在相同命令後加 `--compare before.lang`。後續保留你的來源，文章的 dog 代表你選用的詞名。

繼續課程時可保留自訂詞形；後文的 dog／DOG 表示你對應的詞。若要逐字核對範例輸出，先恢復 /dog/ 與 DOG。
