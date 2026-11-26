# LangCraft Language for VS Code

為 `.lang` 與 `.chg` 提供語法上色。適用於 `sign-core-engine` 與 `lang-preview` 的檔案。

## 安裝試用

在 VS Code 的擴充套件頁面右上角 `…` 選 **Install from VSIX…**，選取
`dist/langcraft-language-0.1.0.vsix`。也可以在此目錄執行：

```powershell
code --install-extension .\dist\langcraft-language-0.1.0.vsix
```

開啟 `examples/highlighting.lang` 或自己的 `.lang`／`.chg` 檔案，右下角應顯示
**LangCraft** 或 **LangCraft Changeset**。若舊視窗還沒更新，執行
**Developer: Reload Window**。`.lang` 是通用副檔名，若被別的擴充套件識別，
可點右下角語言模式手動選 LangCraft，再選 **Configure File Association for '.lang'**。

顏色沿用目前 VS Code 主題；內建 **Dark+**、**Light+** 都能使用。

## 第一版支援

- sign／trait／paradigm 宣告與名稱、四維區塊、feature、case／when 分支。
- IPA 音韻模板與 `$slot`／`$self` 插值、音變箭頭與環境分隔符。
- `.chg` 操作、selector、identity、digest、`#N:` 編號與內嵌 `.lang`。
- `/* … */` 區塊註解、括號配對、冒號後縮排、依縮排摺疊。
- 預設四空格縮排，只影響這兩種語言模式。

`#` 是詞界或 `.chg` 編號，不是註解；註解快捷鍵使用區塊註解。
不自動補 `/`，避免干擾音變環境輸入。

此版本只做文字語法上色，不執行引擎、不驗證語意，也沒有自動補全或跳轉定義。
上色不代表語法有效。範例 `.chg` 是上色展示片段，未包含可 replay 的 digest 前言。

## 開發與驗證

Node.js 22+，在此目錄執行（獨立 npm 套件）：

```powershell
npm ci
npm test
npm run package
```

測試使用 VS Code 的 `vscode-textmate` 與 `vscode-oniguruma`，檢查真實分詞結果，
包含註解跨行、IPA、字串／音變分隔、引用和 `.chg` 內嵌內容。
在本 repository 裡也會掃描教學與標準庫的 `.lang`／`.chg`，檢查分詞能完成。

使用標準 TextMate scope，沒有可執行的擴充套件程式碼或執行時相依。
