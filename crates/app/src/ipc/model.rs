//! IPC request DTOs and error conversion.
//! Debug: set `CONLANG_LOG=app::ipc::model=debug` in the host.

use crate::AppError;
use conlang_generate::{Need, Proposal};
use conlang_language::{sha256_hex, LanguageDocument};
use conlang_query::{LexiconFilter, SortKey, ViewConfig};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 過 IPC 的錯誤。**帶可比對的 `code`**,前端不必解析訊息文字。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiError {
    pub code: String,
    pub message: String,
}

impl UiError {
    pub fn of(error: impl std::fmt::Display) -> UiError {
        let text = error.to_string();
        // 既有錯誤一律是 `CODE: 詳細` 的形狀(APP_*/PERSISTENCE_*/CHANGESET_*…)
        let (code, message) = match text.split_once(": ") {
            Some((code, rest))
                if code
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') =>
            {
                (code.to_owned(), rest.to_owned())
            }
            _ => ("APP_ERROR".to_owned(), text.clone()),
        };
        let error = UiError { code, message };
        log_error(&error);
        error
    }
}

pub(crate) fn ui_error(code: &str, message: impl Into<String>) -> UiError {
    let error = UiError {
        code: code.to_owned(),
        message: message.into(),
    };
    log_error(&error);
    error
}

#[inline(never)]
fn log_error(error: &UiError) {
    tracing::error!(target: "app::ipc::model", code = %error.code, error = %error.message);
}

impl From<AppError> for UiError {
    fn from(error: AppError) -> UiError {
        UiError::of(error)
    }
}

impl From<conlang_persistence::StoreError> for UiError {
    fn from(error: conlang_persistence::StoreError) -> UiError {
        UiError::of(error)
    }
}

/// 前端送來的詞典查詢條件。
///
/// 刻意**不**直接收 `LexiconFilter`——那是 query 的內部型別,讓它出現在入境
/// 契約上等於把內部形狀綁死。這裡只收前端真的會給的三個東西。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LexiconQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gloss_contains: Option<String>,
    /// `"name"` | `"form"` | `"gloss"`。其餘值視為 `"name"`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentWeight {
    pub segment: String,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalQuery {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gloss: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default = "default_template")]
    pub template: String,
    #[serde(default = "default_proposal_count")]
    pub count: usize,
    #[serde(default)]
    pub seed: u64,
    pub weights: Vec<SegmentWeight>,
}

pub(crate) fn default_template() -> String {
    "CVC".to_owned()
}

pub(crate) const fn default_proposal_count() -> usize {
    8
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundChangeInput {
    pub rule: String,
    #[serde(default = "default_rule_home")]
    pub home: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

pub(crate) fn default_rule_home() -> String {
    "Core".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredEditInput {
    pub revision: String,
    #[serde(flatten)]
    pub edit: StructuredEdit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StructuredEdit {
    InsertSign {
        name: String,
        #[serde(default)]
        belongs: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        phon: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gloss: Option<String>,
    },
    InsertTrait {
        name: String,
        #[serde(default)]
        global: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
    },
    CloneSign {
        source: String,
        name: String,
    },
    InsertBody {
        container: String,
        body: BodyItemInput,
    },
    Delete {
        target: String,
    },
    Update {
        target: String,
        field: String,
        value: String,
    },
    Move {
        target: String,
        placement: MovePlacementInput,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum BodyItemInput {
    Belongs {
        trait_name: String,
    },
    TraitUse {
        trait_name: String,
    },
    Slot {
        name: String,
        constraint: String,
        #[serde(default)]
        optional: bool,
    },
    Feature {
        dim: String,
        name: String,
        #[serde(default)]
        enum_values: Vec<String>,
        value: String,
    },
    Sense {
        name: String,
        gloss: String,
    },
    Phon {
        form: String,
    },
    Definition {
        dim: String,
        path: String,
        value: String,
    },
    Rule {
        dim: String,
        body: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        stage: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovePlacementInput {
    pub parent: String,
    pub position: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sibling: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupingQuery {
    #[serde(default = "default_view_name")]
    pub view: String,
    #[serde(default = "default_grouping_threshold")]
    pub threshold: f64,
}

/// Root package declarations written to `project.toml` after validation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PackageSelectionInput {
    /// Package-loader v2 exact or unversioned roots. `Some` records that the
    /// caller chose the v2 shape even when the list is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roots: Option<Vec<String>>,
    /// Project-local qualifier intent. Phase A persists and validates these
    /// targets but does not yet expose qualified symbols in the DSL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aliases: Option<BTreeMap<String, String>>,
    /// Legacy v1 selection fields retained for older IPC clients.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub std: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<String>,
    /// Set by deserialization when any legacy key was present, including an
    /// explicitly empty array. External Rust callers may also set this when
    /// they intentionally submit an all-empty legacy shape.
    #[doc(hidden)]
    #[serde(skip)]
    pub legacy_shape: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPackageSelectionInput {
    #[serde(default, deserialize_with = "present_optional")]
    pub(crate) roots: Option<Option<Vec<String>>>,
    #[serde(default, deserialize_with = "present_optional")]
    pub(crate) aliases: Option<Option<BTreeMap<String, String>>>,
    #[serde(default, deserialize_with = "present_optional")]
    pub(crate) std: Option<Option<Vec<String>>>,
    #[serde(default, deserialize_with = "present_optional")]
    pub(crate) natural: Option<Option<String>>,
    #[serde(default, deserialize_with = "present_optional")]
    pub(crate) plugins: Option<Option<Vec<String>>>,
}

pub(crate) fn present_optional<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    conlang_observability::trace_entry!("app::ipc::model", "present_optional");
    Option::<T>::deserialize(deserializer).map(Some)
}

pub(crate) fn non_null<T, E>(field: &'static str, value: Option<Option<T>>) -> Result<Option<T>, E>
where
    E: serde::de::Error,
{
    conlang_observability::trace_entry!("app::ipc::model", "non_null");
    match value {
        None => Ok(None),
        Some(Some(value)) => Ok(Some(value)),
        Some(None) => Err(E::custom(format!("{field} cannot be null"))),
    }
}

impl<'de> Deserialize<'de> for PackageSelectionInput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawPackageSelectionInput::deserialize(deserializer)?;
        let declares_v2 = raw.roots.is_some() || raw.aliases.is_some();
        let declares_legacy = raw.std.is_some() || raw.natural.is_some() || raw.plugins.is_some();
        if declares_v2 && declares_legacy {
            return Err(serde::de::Error::custom(
                "v2 roots/aliases cannot be combined with legacy std/natural/plugins",
            ));
        }
        // `natural = null` is the legacy representation of no natural root;
        // collection/map fields, in contrast, must be arrays/objects.
        let roots = non_null::<_, D::Error>("roots", raw.roots)?;
        let aliases = non_null::<_, D::Error>("aliases", raw.aliases)?;
        let std = non_null::<_, D::Error>("std", raw.std)?.unwrap_or_default();
        let plugins = non_null::<_, D::Error>("plugins", raw.plugins)?.unwrap_or_default();
        Ok(Self {
            roots,
            aliases,
            std,
            natural: raw.natural.flatten(),
            plugins,
            legacy_shape: declares_legacy,
        })
    }
}

pub(crate) fn default_view_name() -> String {
    "default".to_owned()
}

pub(crate) const fn default_grouping_threshold() -> f64 {
    0.6
}

#[derive(Debug)]
pub(crate) struct CachedProposals {
    pub(crate) query: ProposalQuery,
    pub(crate) need: Need,
    pub(crate) proposals: Vec<Proposal>,
}

impl LexiconQuery {
    pub(super) fn split(&self) -> (LexiconFilter, ViewConfig) {
        let mut filter = LexiconFilter::all();
        if let Some(category) = &self.category {
            filter = filter.with_category(category.clone());
        }
        if let Some(needle) = &self.gloss_contains {
            filter = filter.with_gloss_containing(needle.clone());
        }
        let view = ViewConfig {
            sort: match self.sort.as_deref() {
                Some("form") => SortKey::UnderlyingForm,
                Some("gloss") => SortKey::Gloss,
                _ => SortKey::Name,
            },
        };
        (filter, view)
    }
}

/// 整個應用的**唯一**狀態(裁定 ③:單一 session)。
pub(crate) fn authoring_revision(document: &LanguageDocument) -> Result<String, UiError> {
    conlang_observability::trace_entry!("app::ipc::model", "authoring_revision");
    let source = document.source();
    let identities = document
        .manifest_json()
        .map_err(|error| ui_error("APP_AUTHORING_REVISION", error.to_string()))?;
    let mut payload = Vec::with_capacity(source.len() + identities.len() + 1);
    payload.extend_from_slice(source.as_bytes());
    payload.push(b'\n');
    payload.extend_from_slice(identities.as_bytes());
    Ok(sha256_hex(&payload))
}
