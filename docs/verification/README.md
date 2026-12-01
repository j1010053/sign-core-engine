# 驗證指令與證據

本頁維護如何驗證及去哪裡找證據；規範優先序見[文件地圖](../README.md)。
測試成功只覆蓋實際執行的入口與平台，不能把未跑、忽略或缺工具的項目算成通過。

- [具名音形部分驗證（2026-11-28）](phon-parts_2026-11-28.md)
- [Sign 局部規則循環套用與 realization 模板禁止（2026-12-01）](realization-cyclic-local_2026-12-01.md)

<a id="commands"></a>
## 指令

從 repository 根目錄執行。工具版本以 [package.json](../../package.json) 與
[CI workflow](../../.github/workflows/ci.yml)為準；平台相依見[桌面 README](../../apps/desktop/README.md)。

```sh
cargo test --workspace --locked
cargo test --manifest-path tshiatun/Cargo.toml --workspace --locked
pnpm --filter @langcraft/desktop typecheck
pnpm --filter @langcraft/desktop lint
pnpm --filter @langcraft/desktop test
pnpm --filter @langcraft/desktop typecheck:e2e
pnpm --filter @langcraft/desktop build
cargo check -p langcraft-desktop --locked
```

GUI E2E：Windows 執行 `pnpm --filter @langcraft/desktop e2e`；
Linux 執行 `xvfb-run -a pnpm --filter @langcraft/desktop e2e`，所需平台服務依 CI 設定。
這些是實際執行桌面程式的檢查，只有測試檔存在不算已驗收。

缺桌面相依時，可先做**部分驗證**：

```sh
cargo test --workspace --exclude langcraft-desktop --locked
```

此命令不驗 Tauri、前端、GUI E2E，也不會代跑獨立的 Tshiatūn workspace。
不要為了通過測試而修改 workspace 成員。離線且已有依賴快取時可加 `--offline`。

音變核心的可移植性另驗：

```sh
cargo build --manifest-path tshiatun/Cargo.toml -p tshiatun-core --target wasm32-unknown-unknown --locked
```

需先具備該 Rust target；此檢查不等於桌面或所有 core 行為已驗證。
舊階段的 `scripts/verify-m1pp.ps1`、`verify-step13.ps1`、`verify-step14.ps1`
保留各自的 preflight 和階段驗收用途，不能代替上方完整工作流程。

## 證據索引

- [未綁參數 base 與 Sign 值呼叫（I37，2026-11-22）](partial-value-calls_2026-11-22.md)

| 文件 | 證明範圍 |
|---|---|
| [2026-10-25 具名型別實參](named-type-arguments_2026-10-25.md) | 位置／具名等價、巢狀傳遞、診斷、套件／private、實例身分、rename／replay、CLI 與持久化 |
| [2026-10-23 Sign 實例型別](instance-types_2026-10-23.md) | 參數傳遞至 token、名義匹配、套件／private、語意交換、rename／replay、CLI 與持久化 |
| [2026-10-21 case 共用求值](case-unification_2026-10-21.md) | 分支錯誤不回退、跨入口缺值／巢狀結果／trace、既有 base 政策與模板一致性 |
| [2026-10-19 模板一致性與共用作用域](template-consistency_2026-10-19.md) | 直接 Sign／模板等價、私有存取、接收者別名、衝突、修改／replay、CLI 與持久化 |
| [2026-10-18 巢狀宣告與型別傳遞](nested-types_2026-10-18.md) | 實參捕捉、家族隔離、私有成員、derive、CLI、身分、修改／replay 與持久化 |
| [2026-10-16 套件 export 與限定引用](package-exports_2026-10-16.md) | 公開／私有作用域、限定引用、覆寫、replay、cache 與離線重開 |
| [2026-10-02 模組重構](模組重構驗證_2026-10-02.md) | 模組邊界、日誌隔離、前後輸出與存檔比對、測試證據 |
| [2026-10-01 文件審核](專案文件審核_2026-10-01.md) | 文件同步、來源去重、教學操作及本次測試邊界 |
| [測試案例總索引](測試案例集總索引_v0.1.md) | DSL 範例、架構案例與 Rust 測試的對應 |
| [M1++](M1++_P38-P44_封板證據.md) | ontology、四維 construction、Else、typed patch |
| [Step 13](Step13_PrimitiveEdit與SourceIdentity_封板_v1.md) | source identity、resolver、四原語 |
| [Step 14](Step14_ChangeSetInterpreter_封板_v1.md) | replay、交易、digest、lazy compile |
| [Step 16](Step16_文件契約與驗收矩陣_v1.0.md) | diff/reconstruct、merge/donor、phon authoring、persistence |

歷史報告的日期、測試數與未完成項目限其當時環境。今日能力由[現況頁](../status.md)連到相應契約與證據。
