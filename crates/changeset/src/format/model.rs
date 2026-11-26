//! Unresolved and resolved ChangeSet models.
//! Data contracts only; diagnostics are emitted by the consuming service.

use crate::edit::model::{EditError, LanguageDiff, PrimitiveEdit, PrimitiveRecord};
use conlang_language::{CompileSystemError, IdentityError, LanguageDocument, LibraryId, NodeRef};
use std::collections::BTreeMap;

pub const CHANGESET_SCHEMA_V1: &str = "conlang.changeset/v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryLock {
    pub package: LibraryId,
    pub version: String,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Selector {
    Stable(NodeRef),
    Language,
    Sign(String),
    Trait(String),
    Paradigm(String),
    Path(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UnresolvedOperation {
    Update {
        selector: Selector,
        field: String,
        value: String,
    },
    UpdateBlock {
        selector: Selector,
        field: String,
        block: String,
    },
    Delete(Selector),
    Move {
        node: Selector,
        parent: Selector,
        anchor: UnresolvedAnchor,
    },
    InsertSign {
        parent: Selector,
        anchor: UnresolvedAnchor,
        source: String,
    },
    /// General single-payload insert: the block is a verbatim `.lang` fragment
    /// yielding exactly one node (a `trait NAME:` / `sign NAME:`, or one sign
    /// body item). Lowers to a single `Insert`; the block reuses the `.lang`
    /// grammar and its dimension validation.
    InsertBlock {
        target: Selector,
        anchor: UnresolvedAnchor,
        block: String,
    },
    /// Authoring sugar: copy an existing sign under a fresh name. Lowers to a
    /// single `Insert` of a deep copy, so the resolved/dumped ChangeSet holds
    /// only the four primitives — `clone` never persists as its own operation.
    Clone {
        source: Selector,
        name: String,
    },
    /// 層②③④ **統一呼叫語法**:`name(位置參數, key: value, …)`,可尾接 `:` 帶
    /// 一段 `.lang` block 當最後一個參數。層級**由名字解析決定**,不靠關鍵字——
    /// 現階段只有 P16 的 12 個內建 Atomic Rewrite 解析得出來(封閉內建集);
    /// Recipe/Goal(步驟 16–17)落地後沿用同一文法,不必改 parser。
    ///
    /// 與 `clone` 同構:呼叫是**未解析層的授權糖**,`resolve` 時降成四原語,
    /// `ResolvedChangeSet` 維持 primitive-only(步驟 14 已封板的契約)。
    Call {
        name: String,
        positional: Option<String>,
        named: Vec<(String, String)>,
        block: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UnresolvedAnchor {
    Start,
    End,
    Before(Selector),
    After(Selector),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedStatement {
    pub ordinal: u64,
    pub(crate) operations: Vec<UnresolvedOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedChangeSet {
    pub schema: String,
    pub namespace: String,
    pub base_source: String,
    pub base_identities: String,
    pub libraries: Vec<LibraryLock>,
    /// Locked project qualifier bindings; absent for the default empty map.
    pub package_aliases: Option<String>,
    /// **本 changeset 讀得到哪些別的語言**(P62 `ContactInjection` 的宣告面)。
    pub donors: Vec<DonorRef>,
    pub statements: Vec<UnresolvedStatement>,
}

/// 一筆借入的**引用結構**(docs/06 §3.2)。
///
/// 規格明定「`source` **不是獨立欄位**……由引用結構派生」(§3.1),故借來的 sign 上
/// 只記 `provenance = loan`(是不是借的),**「從哪借」不存成欄位**——它由這裡派生。
///
/// 提供這個**窄入口**而非公開整棵未解析 AST:派生來源只需要「哪個 sign 來自哪個
/// donor」,把 `UnresolvedOperation`/`Selector` 全部公開會讓大量內部形狀變成對外契約。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adoption {
    /// 已解析過 prelude 宣告的 donor(別名 + node-id)。
    pub donor: DonorRef,
    /// donor 裡的 sign 名字。
    pub sign: String,
}

/// donor 的**內容**來源(P62/P63 §8.2)。
///
/// 檔案裡的 `donor <別名> <node-id>` 只是**指標 + 摘要**,不含內容;`adopt` 要複製一個
/// sign,需要那份文件本身。這與 prelude 既有的 `library` 鎖是**同一個模式**——
/// 鎖也只宣告身分與摘要,內容由 `LibrarySpec` 參數注入。故 donor 照辦,
/// **不碰 `ServiceContext`**(那是 P34 的 History 側表,語意上與 donor 相反:
/// donor 內容定址、讀兩次必同、不需記錄;外部服務不可重現、必須記 History)。
///
/// **範圍靠「不放進去」達成**(P63 §8.3):建構者(演化圖)只放本節點的 parents 與
/// 本 `.chg` 宣告的 donor。範圍外的節點在**型別上**就取不到,不需要另一道檢查。
///
/// 鍵是 **node-id 而非別名**:別名只在單一檔案內有意義,身分是 node-id。
#[derive(Debug, Clone, Default)]
pub struct DonorSpec {
    pub(crate) documents: BTreeMap<String, LanguageDocument>,
}

impl DonorSpec {
    pub fn new() -> DonorSpec {
        DonorSpec::default()
    }

    pub fn insert(&mut self, node: impl Into<String>, document: LanguageDocument) {
        self.documents.insert(node.into(), document);
    }

    pub fn get(&self, node: &str) -> Option<&LanguageDocument> {
        self.documents.get(node)
    }

    pub fn len(&self) -> usize {
        self.documents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }
}

/// prelude 的 `donor <別名> <node-id>` 宣告(P62 §7.3)。
///
/// ## 為什麼要有別名
///
/// §7.3 定「body 的條目**按名引用**已宣告的 donor」,而 P58 之下 node-id 是 64 字元的
/// 內容雜湊——直接寫進每一個條目沒法用。形狀比照既有的
/// `library <package>@<version> sha256:<digest>`:**名字 + 摘要**,同一個先例。
///
/// ## 為什麼 `node` 是 `String` 而不是 `evolution::NodeId`
///
/// `.chg` 這一層不該依賴演化圖——它只是解析出一個 token,由圖在需要時去解析。
/// (`NodeId` 的欄位也是私有的,只能由內容雜湊產生,正是為了「身分不能自取」。)
///
/// **不需要另外的 digest 欄位**:P58 之下 `NodeId` 就是內容雜湊,故 `node` 本身
/// 已經是 digest——donor 的內容變了就是另一個 `NodeId`,引用自然失效。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DonorRef {
    /// 檔案內的短名,供 body 引用。
    pub alias: String,
    /// 演化圖的節點識別(P58:內容雜湊)。
    pub node: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStatement {
    pub ordinal: u64,
    pub edits: Vec<PrimitiveEdit>,
}

/// 一次**已解析**的 function 呼叫(Step 17「resolved call trace」)。
///
/// ## 為什麼是獨立欄位,不併進 `ResolvedStatement`
///
/// 步驟 14 封板的契約是 `edits` **只含四原語**。trace 是「執行事實」的觀察,不是
/// 操作;混進 edits 會讓 replay 不再是純原語重放。故並行記錄、以 `statement` 回指。
///
/// ## 為什麼要有它
///
/// `.chg` 寫的是 `VerbToTense(sign("go"), …)` 一行,展開後是十幾筆原語。沒有 trace
/// 就只看得到原語,答不出「這筆 update 是誰產生的」——層級介入(docs/12)要的正是
/// 這個對應。堆疊記錄擁有關係,`call` 是**代換後**的呼叫(參數已綁定成實值)。
///
/// `(statement, 同句內的序)` 也正是 P34 給 History 定的鍵形狀。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCall {
    pub statement: u64,
    /// 呼叫堆疊,外到內。空 = 直接寫在 `.chg` 語句裡的那一層。
    pub stack: Vec<String>,
    pub call: crate::function_model::FunctionCall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedChangeSet {
    pub schema: String,
    pub namespace: String,
    pub base_source: String,
    pub base_identities: String,
    pub libraries: Vec<LibraryLock>,
    /// Locked project qualifier bindings; absent for the default empty map.
    pub package_aliases: Option<String>,
    /// 承 `UnresolvedChangeSet`:donor 是 prelude 的**外部依賴宣告**(與 library lock
    /// 同類),不是操作,故不影響步驟 14「`ResolvedChangeSet` 只含四原語」的封板契約。
    pub donors: Vec<DonorRef>,
    pub statements: Vec<ResolvedStatement>,
    /// 展開過程的 resolved call trace。**不入 `dump()`**——dump 的契約是排出降階後
    /// 的原語,trace 進去就變成可 replay 的操作了。
    pub calls: Vec<ResolvedCall>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementRecord {
    pub ordinal: u64,
    pub records: Vec<PrimitiveRecord>,
    pub diff: LanguageDiff,
    pub source_sha256: String,
    pub identities_sha256: String,
}

#[derive(Debug, Clone)]
pub struct ReplayOutcome {
    pub document: LanguageDocument,
    pub records: Vec<StatementRecord>,
    pub diff: LanguageDiff,
}

#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("CHANGESET_PARSE: {0}")]
    Parse(String),
    #[error("CHANGESET_SCHEMA: unsupported schema {0}")]
    Schema(String),
    #[error("CHANGESET_BASE_SOURCE_MISMATCH")]
    BaseSourceMismatch,
    #[error("CHANGESET_BASE_IDENTITIES_MISMATCH")]
    BaseIdentitiesMismatch,
    #[error("CHANGESET_LIBRARY_LOCK_MISMATCH: {0}")]
    LibraryLockMismatch(String),
    /// 宣告的 donor 在注入的 `DonorSpec` 裡找不到——與 `LibraryLockMismatch` 同類:
    /// **檔案宣告的外部依賴,與實際提供的內容對不上**。
    #[error("CHANGESET_UNKNOWN_DONOR: {alias} -> {node}")]
    UnknownDonor { alias: String, node: String },
    #[error("CHANGESET_NAMESPACE_MISMATCH: {0}")]
    NamespaceMismatch(String),
    #[error("CHANGESET_SELECTOR: {0}")]
    Selector(String),
    /// 語句**內**的 selector 解析失敗:與 `Statement` 對稱地帶上句號。
    ///
    /// 獨立變體而非把 ordinal 加進 `Selector(String)`:後者有約 20 處建構點,
    /// 且那些地方都不知道自己屬於哪一句;句號只有 `UnresolvedChangeSet::resolve`
    /// 的語句迴圈知道,故在該處單點包裝(《修補11》§3.3)。
    ///
    /// **為什麼需要它**:rebase 最常見的衝突就是「目標在新 base 上不存在」,而依
    /// 名字定址找不到目標時錯誤發生在 selector 層、不在 `Statement` 層——沒有這個
    /// 變體,最重要的那類衝突反而說不出是哪一句。
    #[error("CHANGESET_STATEMENT_{ordinal}_SELECTOR: {message}")]
    StatementSelector { ordinal: u64, message: String },
    #[error("CHANGESET_STATEMENT_{ordinal}: {source}")]
    Statement {
        ordinal: u64,
        #[source]
        source: EditError,
    },
    /// Step 17 function／Goal runtime 失敗。**分型的理由見 [`crate::function_model::FunctionError`]**
    /// ——這些失敗以前全是 `Parse`,rebase 因此把「guard 在新 base 上不成立」誤判成
    /// 「changeset 本身壞了」。
    ///
    /// `ordinal` 與 `StatementSelector` 同理:語句歸屬只有 `resolve` 的語句迴圈知道,
    /// 而授權時直接呼叫 `evaluate_function_offline` 並不在任何語句裡,故是 `Option`。
    /// 它**不進 `Display`**——分類與定位讀欄位,不讀訊息(P57)。
    #[error("CHANGESET_FUNCTION: {source}")]
    Function {
        ordinal: Option<u64>,
        #[source]
        source: crate::function_model::FunctionError,
    },
    #[error("CHANGESET_IDENTITY: {0}")]
    Identity(#[from] IdentityError),
    #[error("CHANGESET_LIBRARY: {0}")]
    Library(String),
    #[error("CHANGESET_COMPILE: {0}")]
    Compile(#[from] CompileSystemError),
}

/// 手寫而非 `#[from]`:`Function` 是結構變體,`ordinal` 由 `resolve` 的語句迴圈
/// 事後補上,構造點本身不知道自己屬於哪一句。
impl From<crate::function_model::FunctionError> for ReplayError {
    fn from(source: crate::function_model::FunctionError) -> ReplayError {
        ReplayError::Function {
            ordinal: None,
            source,
        }
    }
}

/// `dump()` 遇到排不出來的編輯。
///
/// **不排出來就必須報錯,不能丟掉。** `dump()` 是工作副本存檔的路徑
/// (`Session::save_working_copy`),靜默丟棄等於存出一份**不等於記憶體狀態**的
/// `.chg`——replay 回來會少那些編輯,而 base digest 驗的是基底不是結果,擋不到。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "CHANGESET_DUMP_UNREPRESENTABLE: {kind} 的這種改動排不成 `.chg` 的一行 `field = value`;\
         它的酬載是結構,需要先給它表面語法"
)]
pub struct DumpError {
    /// 排不出來的那種 update(`NodeUpdate` 的變體名)。
    pub kind: &'static str,
}
