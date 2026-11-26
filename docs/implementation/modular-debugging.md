# 模組分工與除錯

此頁是程式模組分工與診斷設定的維護入口。語義規格仍依[文件地圖](../README.md)，
驗證結果見[本次重構報告](../verification/模組重構驗證_2026-10-02.md)。

## 目錄與單一責任

```text
crates/
  observability/src/
    lib.rs                   共用 entry event；不安裝 subscriber
    config.rs                host 日誌開關、JSON stderr 輸出
    request.rs               host request span 與 Trace ID
  changeset/src/
    lib.rs                   既有公開 API 的 re-export
    edit.rs                  原語執行與交易
    edit/
      model.rs               原語、快照與錯誤型別
      access.rs              typed AST 導航
      references.rs          名稱變更後的參照同步
      snapshot.rs            快照、差異與原語紀錄
    format.rs                .chg 子模組宣告
    format/
      model.rs               .chg 資料契約
      syntax.rs              語法解析
      codec.rs               AST 片段轉換與 dump
      address.rs             selector／anchor 解析
      locks.rs               source／identity／package digest
      resolve.rs             指令與 donor 解析
      statement.rs           單一 statement 的原子提交
      interpreter.rs         ChangeInterpreter／ChangeSession
    function_model.rs        共用呼叫、錯誤型別
    function.rs              函式執行；保留原有型別匯出路徑
  persistence/src/
    lib.rs                   公開 API
    error.rs                 StoreError 契約
    project.rs               project／lock／view 資料與驗證
    packages.rs              vendored package 探索與載入
    filesystem.rs            路徑驗證、檔案 I/O、原子替換
    store.rs                 GraphStore、物件與演化圖存取
  app/src/ipc/
    model.rs                 request DTO、UiError 轉換
    authoring.rs             編輯選項、revision 檢查與降階
    session.rs               應用服務協調
    project.rs               專案切換與未儲存變更保護
  language/src/phon_rules.rs  共用純音韻輸入判定
  cli/
    build.rs                 Windows 執行檔堆疊預算
    src/main.rs              CLI request 與錯誤輸出邊界
apps/desktop/src/
  ipc.ts                     既有 api、錯誤與最近專案匯出入口
  ipc/transport.ts           invoke、response schema、錯誤轉換
  ipc/recents.ts             最近專案的讀取、去重、排序與儲存
  debug.ts                   瀏覽器模組日誌
```

`app/src/ipc.rs` 仍是 Rust IPC 的公開入口。既有 `conlang_changeset::*`、
`conlang_persistence::*`、`conlang_app::ipc::*` 與前端 `./ipc` 呼叫位置不必改寫。
這些入口只匯出實作，不保留第二份邏輯。

DTO（Data Transfer Object）指邊界傳輸資料；facade 指對外匯出入口；
subscriber 指接收及篩選診斷事件的 host 元件。純資料型別不自行產生操作日誌，
由使用它的服務記錄 entry 或捕獲的錯誤。

## 依賴方向

- CLI／Tauri → app → command、query、generate、persistence → changeset → language。
  各服務僅使用所需的下層；language 不反向依賴 changeset。
- 共用 `observability` 位於底層，不依賴任何業務 crate。
  只有 CLI／Tauri 啟用其 `host` feature，讀取環境變數及安裝 subscriber。
- ChangeSet 的 model 不依賴 interpreter。selector 定位集中在 `address`，
  函式共用資料集中在 `function_model`，避免 rewrite、resolve、function 互相繞回。
- Persistence 的 store → project／packages／filesystem → error；
  filesystem 不呼叫 store。Windows FFI 僅留在原子替換函式。
- IPC 的 project → session → authoring／model；model 不呼叫 session。
  前端 ipc → transport／recents → debug／contracts，不從下層反向匯入 facade。

既有 `Generator` 與 `Strategies` 保留造詞、驗證、阻擋及選擇的分工。
此重構不新增平行規則引擎，也不將有順序或優先權意義的 match 改為無序查表。
三處重複的純音韻輸入判定共用 `phon_rules::is_pure_input`；錯誤訊息仍由原呼叫端決定。

## Rust：單獨啟用模組

PowerShell 範例，先在 repository 根目錄設定，再執行 CLI 或桌面開發指令：

```powershell
$env:CONLANG_LOG = 'app::preview=debug,language::system=debug'
cargo run -p conlang-cli -- preview example.lang --sign Example --trace

$env:CONLANG_LOG = 'changeset=debug,changeset::format::syntax=off'
cargo run -p conlang-cli -- open ./my-project

Remove-Item Env:CONLANG_LOG -ErrorAction SilentlyContinue
```

`example.lang`、`Example`、`my-project` 換成自己的輸入。模組名前綴涵蓋其子模組，
更精確的設定優先；未選中的模組預設關閉。未設定、空字串或 `off` 都不輸出。
無效設定不使業務操作失敗；host 忽略初始化錯誤。已有 subscriber 時也不取代它。

| 觀察範圍 | 常用 target |
|---|---|
| 語言載入、推導、語義投影 | `language`、`language::system`、`language::sem` |
| 結構編輯、replay、function | `changeset::edit`、`changeset::format`、`changeset::function` |
| 路徑、存檔、package | `persistence::filesystem`、`persistence::store`、`persistence::packages` |
| 查詢、造詞、統計、命令 | `query`、`generate`、`stats`、`command` |
| 應用服務、錯誤、預覽、快取 | `app::ipc::session`、`app::ipc::model`、`app::preview`、`app::cache` |
| CLI 入口與捕獲錯誤 | `cli`、`cli::preview` |

事件包含 `target`、`operation`、`event`；捕獲錯誤另含 `error`，IPC 錯誤含 `code`。
啟用日誌時會一併保留 `conlang_request` 的 request 起訖紀錄及 `trace_id`，
其他業務模組仍由各自設定控制。JSON 寫入 stderr，stdout 與原有錯誤文字維持原格式。

**診斷 trace** 用來連結一次 host 請求中的事件；**語言學 trace** 是 `preview --trace`、
replay 等既有推導證據。兩者分開：診斷 ID 不進入 source identity、資料 schema、
digest 或 RNG。直接呼叫 library 而未設定 host span 時，事件只有模組標籤。

同步核心以輕量 entry event 記錄入口，不在每層遞迴持有 span guard 或包裝 Result。
CLI 預覽的 worker 明確攜帶 subscriber 與 parent span；Tauri 非同步 command 使用
`#[instrument]`，讓 span 跟隨 future 的 poll，避免不同請求混用 Trace ID。

Windows CLI 的主執行緒堆疊設為 16 MiB，與既有 preview worker 相同。
這是 host 資源預算，不改變規則或提交順序；其他平台不添加 linker 設定。

## 前端：IPC 與最近專案分開開關

在開發者工具 Console 設定，下一次操作即生效：

```javascript
localStorage.setItem("CONLANG_LOG", "desktop::ipc=debug,desktop::recents=off");
// 操作頁面後，查看 { module, operation, traceId, event }。
localStorage.setItem("CONLANG_LOG", "off");
localStorage.removeItem("CONLANG_LOG");
```

也可在啟動 Vite 前設定 `VITE_CONLANG_LOG`；localStorage 的值優先。
前端支援 `debug`、`trace`、`off` 與父／子模組覆寫。console 故障或錯誤物件無法轉字串，
仍保留原本的回傳值、同步拋錯或 Promise rejection。

前端 `ui-N` 與 Rust request ID 各自對應所在程序的請求；目前不跨 IPC 傳遞同一 ID，
以保留現有 request／response 契約。不要將兩邊 ID 當成端到端共用識別碼。

## 分模組驗證

```sh
cargo test -p conlang-observability --features host --test filtering --locked
cargo test -p conlang-cli --test logging --locked
cargo test -p conlang-changeset --test primitive_edits --test step14_interpreter --locked
cargo test -p conlang-persistence --test store_roundtrip --locked
cargo test -p conlang-app --test ipc --locked
pnpm --filter @langcraft/desktop test -- src/debug.test.ts src/ipc/transport.test.ts src/ipc/recents.test.ts
```

第一組測模組隔離與 request correlation；第二組啟動真正的 CLI，檢查預覽、
查詢、造詞、提交、原始錯誤及存檔位元組。其餘分別驗證拆分後的服務。
完整驗證指令仍集中在[驗證入口](../verification/README.md#commands)。
