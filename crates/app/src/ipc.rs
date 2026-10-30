//! **前端邊界**:Tauri command 會 1:1 呼叫的那組函數。
//!
//! # 為什麼邏輯在這裡而不是在 Tauri crate
//!
//! 與 CLI 同一個作法(應用邏輯在 library，host 處理輸入輸出):
//! **能測的部分不要跟不能測的部分綁在一起**。
//!
//! Tauri crate 需要 `webkit2gtk` 之類的系統庫與 Node 建置鏈;把邏輯放進去,
//! 整組就只能在有那套環境的機器上驗證。放在這裡,它能與核心測試一起執行。
//!
//! Tauri 那層因此只剩:
//!
//! ```ignore
//! #[tauri::command]
//! fn tree(state: State<Mutex<UiSession>>) -> Result<EvolutionTreeV1, UiError> {
//!     state.lock().unwrap().tree()
//! }
//! ```
//!
//! # 單一 session(裁定 ③)
//!
//! [`UiSession`] 是整個應用**唯一**的狀態,Tauri 以 `State<Mutex<UiSession>>`
//! 持有。它同時握 store(檔案側)與 workspace(記憶體側)——編輯頁要的
//! State/annotation 住檔案系統,詞典住記憶體,兩者都要。
//!
//! # 錯誤形狀沿用既有慣例
//!
//! `UiError { code, message }` 對映 repo 既有的 `Diagnostic { code, message }`
//! ——不發明第二種錯誤表示。`code` 是可比對的字串(`APP_*`/`PERSISTENCE_*`…),
//! 前端據此分辨,而不是解析人類可讀訊息。

//! DTO、authoring、session 與 project 分檔；此入口維持既有公開路徑。

mod authoring;
mod model;
mod project;
mod session;
pub use model::{
    BodyItemInput, GroupingQuery, LexiconQuery, MovePlacementInput, PackageSelectionInput,
    ProposalQuery, SegmentWeight, SoundChangeInput, StructuredEdit, StructuredEditInput, UiError,
};
pub use project::ProjectSlot;
pub use session::UiSession;
