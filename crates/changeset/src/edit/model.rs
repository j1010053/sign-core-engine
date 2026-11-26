//! Primitive edit and diff models.
//! Data contracts only; diagnostics are emitted by the consuming service.

use conlang_language::{
    BinaryConstraint, Block, CaseBranch, DerivationKind, Dim, Expression, FeatureDecl,
    FeatureValue, IdentityError, LanguageDocument, NodeAddress, NodeId, NodeKind, NodeRef,
    ParadigmDef, PhonBlock, RoleBinding, RoleDecl, SenseTransparency, Severity, SignApplication,
    SignDef, SignItem, SlotConstraint, SlotFeatureBinding, SlotMapOp, Stage, TraitDef,
    TraitTypeParam, ValidationReport,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Anchor {
    Start,
    End,
    Before(NodeRef),
    After(NodeRef),
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum DetachedNode {
    DslDeclaration(String),
    Distribution {
        key: String,
        value: String,
    },
    Trait(TraitDef),
    Paradigm(ParadigmDef),
    Sign(SignDef),
    Block(Block),
    Item(SignItem),
    RuleElseBranch(String),
    RuleThenBranch(String),
    /// A single phon `Leaf` statement line (P46 S3).
    PhonStatement(String),
    /// A whole phon sub-block — one element of a `Then`/`Else` vec (P46 S3).
    PhonBlockNode(PhonBlock),
    CaseBranch(CaseBranch),
}

impl DetachedNode {
    pub fn kind(&self) -> NodeKind {
        match self {
            DetachedNode::DslDeclaration(_) => NodeKind::DslDeclaration,
            DetachedNode::Distribution { .. } => NodeKind::Distribution,
            DetachedNode::Trait(_) => NodeKind::Trait,
            DetachedNode::Paradigm(_) => NodeKind::Paradigm,
            DetachedNode::Sign(_) => NodeKind::Sign,
            DetachedNode::Block(_) => NodeKind::Block,
            DetachedNode::Item(item) => item_kind(item),
            DetachedNode::RuleElseBranch(_) => NodeKind::RuleElseBranch,
            DetachedNode::RuleThenBranch(_) => NodeKind::RuleThenBranch,
            DetachedNode::PhonStatement(_) => NodeKind::PhonStatement,
            DetachedNode::PhonBlockNode(_) => NodeKind::PhonBlockNode,
            DetachedNode::CaseBranch(_) => NodeKind::CaseBranch,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum NodeUpdate {
    Exported(bool),
    Rename(String),
    TraitGlobal(bool),
    TraitMarker(bool),
    TraitTypeParams(Vec<TraitTypeParam>),
    DslDeclaration(String),
    Distribution {
        key: String,
        value: String,
    },
    DefinitionPath(String),
    DefinitionValue(String),
    RuleName(Option<String>),
    RuleBody(String),
    RuleStage(Stage),
    RuleDimension(Dim),
    RuleBranchBody(String),
    /// P46 S4: rule-level or block-element fixpoint iteration (`propagate`).
    Propagate(bool),
    /// §10.3 義項/衍生邊(Atomic Rewrite drift / lexicalize_sense 的落點)。
    SenseGloss(String),
    SenseEdgeKind(DerivationKind),
    SenseEdgeTransparency(SenseTransparency),
    SlotName(String),
    SlotConstraint(SlotConstraint),
    SlotOptional(bool),
    TraitUse {
        name: String,
        block: Option<u32>,
    },
    Belongs(String),
    FeatureDeclaration(FeatureDecl),
    FeatureValue(FeatureValue),
    /// P71-B:只改 `feature:` 賦值的**值**(`feature[syn.category].value = verb`)。
    ///
    /// 與整節點替換的 [`NodeUpdate::FeatureValue`] 分開,是因為只有值可寫的形式
    /// 才進得了 `.chg` 的 `field = value` 語法(整個 `FeatureValue` 結構無法
    /// 以一個字串表達,`dump_update` 對它回 `None`)。
    FeatureAssignment(String),
    SlotFeatureBinding(SlotFeatureBinding),
    SlotMap(SlotMapOp),
    RoleDeclaration(RoleDecl),
    RoleBinding(RoleBinding),
    PhonPartName(String),
    PhonPartTemplate(Option<String>),
    CaseSelection(conlang_language::CaseSelection),
    CaseMatchFeatures(Vec<String>),
    /// The addressable, non-child fields of a typed case. Branches retain
    /// their own stable identities and are reconciled independently.
    CaseHeader {
        selection: conlang_language::CaseSelection,
        expected: conlang_language::ExpressionType,
        scrutinee: Option<String>,
        match_features: Vec<String>,
        name: Option<String>,
    },
    CaseBranch(CaseBranch),
    CaseCondition(conlang_language::CaseCondition),
    SignApplication(SignApplication),
    /// Root expression wrapper/owner metadata (`FeatureExpression`,
    /// `RoleExpression`, `Projection`, interpolation vs application). This is
    /// deliberately restricted to an expression-bearing SignItem root.
    ExpressionItem(SignItem),
    /// Explicit flat → structured phon authoring/update. A structural root
    /// replacement is never inferred from a child insert.
    PhonBlockRoot(PhonBlock),
    Constraint(BinaryConstraint),
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)]
pub enum PrimitiveEdit {
    Insert {
        parent: NodeRef,
        anchor: Anchor,
        subtree: DetachedNode,
    },
    Delete {
        node: NodeRef,
    },
    Update {
        node: NodeRef,
        change: NodeUpdate,
    },
    Move {
        node: NodeRef,
        new_parent: NodeRef,
        anchor: Anchor,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveKind {
    Insert,
    Delete,
    Update,
    Move,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeSnapshot {
    pub id: NodeId,
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub address: NodeAddress,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguageDiffEntry {
    Inserted(NodeSnapshot),
    Deleted(NodeSnapshot),
    Updated {
        before: NodeSnapshot,
        after: NodeSnapshot,
    },
    Moved {
        before: NodeSnapshot,
        after: NodeSnapshot,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LanguageDiff {
    pub entries: Vec<LanguageDiffEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDiagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimitiveRecord {
    pub operation: PrimitiveKind,
    pub target: Option<NodeRef>,
    pub parent: Option<NodeRef>,
    pub anchor: Option<Anchor>,
    pub before: Option<NodeSnapshot>,
    pub after: Option<NodeSnapshot>,
    pub allocated_ids: Vec<NodeId>,
    pub deleted_ids: Vec<NodeId>,
    pub moved_ids: Vec<NodeId>,
    pub diagnostics: Vec<RecordDiagnostic>,
    pub diff: LanguageDiff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditOutcome {
    pub document: LanguageDocument,
    pub record: PrimitiveRecord,
}

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("EDIT_TARGET_NOT_FOUND: {0:?}")]
    TargetNotFound(NodeRef),
    #[error("EDIT_EXTERNAL_TARGET: {0}")]
    ExternalTarget(NodeId),
    #[error("EDIT_ROOT_IMMUTABLE")]
    RootImmutable,
    #[error("EDIT_PARENT_KIND: cannot place {child:?} under {parent:?}")]
    ParentKind { child: NodeKind, parent: NodeKind },
    #[error("EDIT_ANCHOR_INVALID: {0}")]
    AnchorInvalid(String),
    #[error("EDIT_FIELD_MISMATCH: {0}")]
    FieldMismatch(String),
    #[error("EDIT_CYCLE: a node cannot be moved into its own subtree")]
    Cycle,
    #[error("EDIT_ID_EXHAUSTED")]
    IdExhausted,
    #[error("EDIT_IDENTITY: {0}")]
    Identity(#[from] IdentityError),
    #[error("EDIT_VALIDATION_FAILED")]
    Validation(Box<ValidationReport>),
}

pub(crate) fn item_kind(item: &SignItem) -> NodeKind {
    match item {
        SignItem::Pass => NodeKind::Pass,
        SignItem::TraitMount {
            kind:
                conlang_language::TraitMountKind::Whole | conlang_language::TraitMountKind::Block(_),
            ..
        } => NodeKind::TraitUse,
        SignItem::TraitMount {
            name: _,
            kind: conlang_language::TraitMountKind::Declaration,
            ..
        } => NodeKind::Belongs,
        SignItem::Slot(_) => NodeKind::Slot,
        SignItem::SlotMap(_) => NodeKind::SlotMap,
        SignItem::FeatureDecl(_) => NodeKind::FeatureDeclaration,
        SignItem::FeatureValue(_) => NodeKind::FeatureValue,
        SignItem::SlotFeatureBinding(_) => NodeKind::SlotFeatureBinding,
        SignItem::RoleDecl(_) => NodeKind::RoleDeclaration,
        SignItem::RoleBinding(_) => NodeKind::RoleBinding,
        SignItem::PhonPart(_) => NodeKind::PhonPart,
        SignItem::Sense(_) => NodeKind::Sense,
        SignItem::SenseEdge(_) => NodeKind::SenseEdge,
        // **必須與 `identity::item_kind` 一致**:取徑 A 之後 realization 塌陷成
        // 自己的 expression root(`Case`)。兩表對不上就會排出自己讀不回來的 `.chg`。
        SignItem::Realization(_) => NodeKind::Case,
        SignItem::SignExpression(expression) => {
            expression_node_kind(&expression.expression).unwrap_or(NodeKind::Case)
        }
        SignItem::FeatureExpression(expression) => {
            expression_node_kind(&expression.expression).unwrap_or(NodeKind::Case)
        }
        SignItem::RoleExpression(expression) => {
            expression_node_kind(&expression.expression).unwrap_or(NodeKind::Case)
        }
        SignItem::Constraint(_) => NodeKind::Constraint,
        SignItem::FeatureRule(_) => NodeKind::FeatureRule,
        SignItem::Def(_) => NodeKind::Definition,
        SignItem::Rule(_) => NodeKind::Rule,
    }
}

pub(crate) fn expression_node_kind(expression: &Expression) -> Option<NodeKind> {
    match expression {
        Expression::SignApplication(_) | Expression::PhonInterpolation(_) => {
            Some(NodeKind::Application)
        }
        Expression::Projection { value, .. } => expression_node_kind(value),
        Expression::Case(_) => Some(NodeKind::Case),
        _ => None,
    }
}
