//! Shared function call and runtime-error models; independent of evaluation.

/// rebase 對一個 function runtime 失敗的歸類(P57 的四桶去掉 `Clean`)。
///
/// 桶的定義來自 P57 本身:**衝突** = 這筆編輯在新 base 上套不上去;**環境變動** =
/// 檔案宣告的外部依賴與實際提供的對不上;**輸入錯** = 使用者寫的東西本身壞了。
/// 每個變體歸哪一桶寫在 [`FunctionError::class`],不散落到 `evolution.rs`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FunctionErrorClass {
    Conflict,
    Environment,
    Broken,
}

/// Step 17 函數／Goal **runtime** 的分型錯誤(P57 鐵律:分類靠型別變體,絕不靠訊息字串)。
///
/// ## 為什麼非分型不可
///
/// `.chg` 的語句可以呼叫 function(`UnresolvedChangeSet::resolve` 的語句迴圈),
/// 而 rebase 依 `ReplayError` 的**變體**分類。這些失敗原本全部是 `ReplayError::Parse`,
/// 於是 `RebaseOutcome::classify` 一律判成 `Broken`「changeset 本身壞了」。
/// 具體反例:`.chg` 呼叫一個帶 `/ $sign.syn.category == VERB` guard 的 Recipe,
/// rebase 到「該 sign 已被 reanalyze 成 AUX」的新 base——這是**最典型的衝突**,
/// 卻會被告知去修自己的檔案,而且句號一併丟失。
///
/// ## 邊界:只收 runtime,不收載入期
///
/// 定義文件的解析錯、weight DB 的格式錯留在 `ReplayError::Parse`——它們在任何語句
/// 開始前就發生,永遠到不了 rebase,而且「檔案格式壞掉」確實就是 `Broken` 的本意。
/// 這裡只收**求值中**才可能發生的那些。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FunctionError {
    // ── 語言狀態面:新 base 上套不上去 ⇒ Conflict ──
    #[error("FUNCTION_GUARD_UNSATISFIED: function {function:?} guard {guard:?} does not hold")]
    GuardUnsatisfied { function: String, guard: String },
    #[error("FUNCTION_CASE_NO_BRANCH: function {function:?} has no matching branch and no else")]
    CaseNoBranch { function: String },
    #[error(
        "FUNCTION_GUARD_UNKNOWN_SIGN: {function:?} guard {guard:?} names unknown sign {sign:?}"
    )]
    GuardUnknownSign {
        function: String,
        guard: String,
        sign: String,
    },
    #[error("FUNCTION_GUARD_ERROR: {function:?} guard {guard:?}: {message}")]
    GuardEvaluation {
        function: String,
        guard: String,
        message: String,
    },
    #[error("FUNCTION_ARGUMENT_UNKNOWN_SIGN: {function:?} parameter {parameter:?} names unknown sign {sign:?}")]
    ConstraintUnknownSign {
        function: String,
        parameter: String,
        sign: String,
    },
    #[error("FUNCTION_ARGUMENT_CONSTRAINT: {function:?} parameter {parameter:?} requires [{constraint}], but sign {sign:?} does not belong to it")]
    ConstraintUnsatisfied {
        function: String,
        parameter: String,
        constraint: String,
        sign: String,
    },

    // ── 載入表面:套件／權重表換版就會變 ⇒ Environment ──
    #[error("FUNCTION_UNKNOWN: unknown function {name:?}")]
    Unknown { name: String },
    #[error("FUNCTION_NOT_VISIBLE: {name:?} is defined but not exported from its package")]
    NotVisible { name: String },
    #[error("FUNCTION_AMBIGUOUS: ambiguous function {name:?} at equal priority; qualify it as `package::{name}`")]
    Ambiguous { name: String },
    #[error("WEIGHT_DB_MISSING: Goal {goal:?} candidate Recipe {recipe:?} has no weight")]
    WeightMissing { goal: String, recipe: String },
    #[error("GOAL_SAMPLING: Goal {goal:?} cannot be sampled: {message}")]
    Sampling { goal: String, message: String },
    /// P52:候選已經成立(`path(...)` guard 過了),卻查不到 δ。這代表路徑表
    /// 在 guard 與取值之間變了,或兩者查了不同的表——**環境**問題,不是誰寫錯。
    /// 欄名是 `source_concept` 而不是 `source`:`thiserror` 把叫 `source` 的
    /// 欄位當成錯誤鏈的上游來源,而這裡的 source 是路徑表的來源概念欄。
    #[error("PATH_DB_MISSING: no grammaticalization path {source_concept:?} -> {target:?}")]
    PathMissing {
        source_concept: String,
        target: String,
    },

    // ── 呼叫端寫錯 ⇒ Broken ──
    #[error(
        "FUNCTION_CANDIDATES_REQUIRE_SELECTION: {function:?} yields candidates and cannot execute here"
    )]
    CandidatesRequireSelection { function: String },
    #[error("FUNCTION_CANDIDATE_LAYER: {function:?} yields candidate {candidate:?}, which is another candidate function")]
    CandidateLayer { function: String, candidate: String },
    #[error("FUNCTION_GUARD_NO_SUBJECT: {function:?} guard {guard:?} reads no bound parameter")]
    GuardNoSubject { function: String, guard: String },
    #[error("FUNCTION_GUARD_SUBJECT_NOT_A_SIGN: {function:?} guard {guard:?} needs sign(\"…\"), got {value:?}")]
    GuardSubjectNotASign {
        function: String,
        guard: String,
        value: String,
    },
    #[error("FUNCTION_ARGUMENT_NOT_A_SIGN: {function:?} parameter {parameter:?} [{constraint}] expects sign(\"…\"), got {value:?}")]
    ConstraintNotASign {
        function: String,
        parameter: String,
        constraint: String,
        value: String,
    },
    #[error("FUNCTION_ARGUMENT: function {function:?} {message}")]
    Argument { function: String, message: String },
    #[error("PATH_BUILTIN_ARITY: {function:?} {call:?} expects path(<sign>, <sense>, <target>)")]
    PathBuiltinArity { function: String, call: String },
    #[error("PATH_BUILTIN_SUBJECT: {function:?} {call:?} needs sign(\"…\"), got {value:?}")]
    PathBuiltinSubject {
        function: String,
        call: String,
        value: String,
    },
    #[error("PATH_BUILTIN_UNKNOWN_SIGN: {function:?} {call:?} references unknown sign {sign:?}")]
    PathBuiltinUnknownSign {
        function: String,
        call: String,
        sign: String,
    },
    #[error("PATH_BUILTIN_NO_SENSE: {function:?} {call:?}: sign {sign:?} has no sense {sense:?}")]
    PathBuiltinNoSense {
        function: String,
        call: String,
        sign: String,
        sense: String,
    },
    #[error("FUNCTION_UNEXPECTED_BLOCK: function {name:?} does not accept an indented block")]
    UnexpectedBlock { name: String },
}

impl FunctionError {
    /// 這個失敗對 rebase 而言屬於哪一桶。**窮盡 match**:日後新增變體時編譯器會
    /// 強迫在這裡表態,不會有變體悄悄落進預設桶。
    pub fn class(&self) -> FunctionErrorClass {
        match self {
            // guard／參數約束讀的是 Language 當前狀態,換了 base 答案就會變——
            // 這正是「編輯套不上新 base」,不是使用者寫錯。
            FunctionError::GuardUnsatisfied { .. }
            | FunctionError::CaseNoBranch { .. }
            | FunctionError::GuardUnknownSign { .. }
            | FunctionError::GuardEvaluation { .. }
            | FunctionError::ConstraintUnknownSign { .. }
            | FunctionError::ConstraintUnsatisfied { .. } => FunctionErrorClass::Conflict,
            // 名字解不開／權重查不到:function 與權重都住套件,換版就沒了。
            // 與 `LibraryLockMismatch` 同類——不該要求人去改 changeset。
            FunctionError::Unknown { .. }
            | FunctionError::NotVisible { .. }
            | FunctionError::Ambiguous { .. }
            | FunctionError::WeightMissing { .. }
            | FunctionError::PathMissing { .. }
            | FunctionError::Sampling { .. } => FunctionErrorClass::Environment,
            // 呼叫端自己寫的東西壞了:引數對不上簽名、guard 讀不到主體、
            // 把候選函數直接當語句用。這些換幾個 base 都一樣錯。
            FunctionError::CandidatesRequireSelection { .. }
            | FunctionError::CandidateLayer { .. }
            | FunctionError::GuardNoSubject { .. }
            | FunctionError::GuardSubjectNotASign { .. }
            | FunctionError::ConstraintNotASign { .. }
            | FunctionError::Argument { .. }
            | FunctionError::PathBuiltinArity { .. }
            | FunctionError::PathBuiltinSubject { .. }
            | FunctionError::PathBuiltinUnknownSign { .. }
            | FunctionError::PathBuiltinNoSense { .. }
            | FunctionError::UnexpectedBlock { .. } => FunctionErrorClass::Broken,
        }
    }
}

/// 一次呼叫(body 的一行)。與 `.chg` 執行區的呼叫同構(P47)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionCall {
    pub name: String,
    pub positional: Option<String>,
    pub named: Vec<(String, String)>,
}
