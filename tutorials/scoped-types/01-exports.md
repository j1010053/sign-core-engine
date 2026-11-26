# 1｜套件的公開介面

[路線與版本](README.md) · 下一篇：[巢狀作用域](02-scope.md)

先閱讀並編輯 [package-exports](../package-exports/README.md) 的四個來源檔。最小公開宣告是：

```lang
export trait Noun:
    syn:
        feature:
            number = enum(singular, plural)
```

只有 `export` 的 trait／marker trait／global trait／sign／paradigm 可供外部直接使用。私有 `cats` 仍可被包內公開的 CatForms 選出。`exports.tsv` 不能把私有宣告升格。別名在專案 `[packages.aliases]` 設定；裸名先本地，再找外部公開候選，歧義時改寫 `English.Noun`。

## 修改自己的套件副本

```powershell
Copy-Item -Recurse tutorials/package-exports my-package
cargo run -p conlang-cli -- preview my-package/language.lang --project my-package --sign NP --slot head=English.cat
cargo run -p conlang-cli -- preview my-package/language.lang --project my-package --sign plural_cat
```

分別得到 kat、kats。--project 載入該目錄的 project.toml、vendored packages 與既有 lock；不建立演化快照。每次重新解析套件，不會沿用舊編譯結果。

把第一條的 English.cat 改成 English.cats，觀察私有名稱拒絕。第二條仍能透過公開 CatForms 使用包內私有 cats。將副本 packages/natural/english/code/grammar.lang 中 cats 的 /kats/ 改成 /kat/，再跑第二條應得到 kat；恢復來源。這證明結果來自你的檔案。

套件原理見 [I31](../../docs/implementation/package-exports-and-qualified-names.md)。
