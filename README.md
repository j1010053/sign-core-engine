# Conlang 工作台

以 Rust 實作的共時／歷時語言核心，搭配 **LangCraft** 桌面工作台（React、TypeScript、Tauri）。
共時來源 `.lang` 經編譯與推導產生表層；歷時 `.chg` 編輯來源並保留可重播的演化紀錄。
獨立音變引擎 **Tshiatūn（切韻）** 位於 `tshiatun/` Git submodule，使用 `.qy` 規則，授權見[子模組 LICENSE](tshiatun/LICENSE)。

## 從這裡開始

| 目的 | 入口 |
|---|---|
| 看 .lang 語法影片與完整語言範例 | [.lang 語法與功能展示](showcase/luma/syntax/README.md)、[Luma 露瑪語](showcase/luma/README.md) |
| 撰寫語言、查看修改結果 | [教學目錄](tutorials/README.md)、[來源預覽](tutorials/引擎預覽與修改比較.md) |
| 啟動桌面工作台 | [LangCraft 開發與操作](apps/desktop/README.md) |
| 確認已實作能力與缺口 | [專案現況](docs/status.md) |
| 查架構、規格、決策與術語 | [文件地圖](docs/README.md) |
| 修改程式或文件 | [開發指引](CLAUDE.md) |
| 執行驗證 | [驗證指令與證據](docs/verification/README.md) |

## 最小操作

以下命令從本 repository 根目錄執行。首次取得專案時先初始化音變引擎：

```sh
git submodule update --init --recursive
cargo run -p conlang-cli -- preview my-language.lang --sign word
```

`my-language.lang` 與 `word` 請換成自己的來源檔與 Sign 名稱；可直接複製的起始檔、
填槽、context、修改前後比較及 trace 操作均見[來源預覽教學](tutorials/引擎預覽與修改比較.md)。
專案進度與測試結果只在各自的入口維護，首頁不另存一份能力清單。
