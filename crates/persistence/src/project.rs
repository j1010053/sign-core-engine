//! Project, view, and package-lock DTOs and validation.
//! Debug: set `CONLANG_LOG=persistence::project=debug` in the host.

use crate::error::StoreError;
use conlang_language::{
    LibraryId, LibrarySpec, PackageId, PackageLayer, PackageRequirement, PackageSource,
    PackageSpec, ResolvedPackages, SelectedPackage,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const PACKAGES_LOCK_SCHEMA: &str = "conlang-packages-lock/v1";

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NodeConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Hash-external host preferences only. The engine never reads these
    /// values while replaying or reconstructing a snapshot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub preferences: BTreeMap<String, Value>,
}

/// 一個視角檔的**資料層**表示(`views/<name>.json`,R4 一套一檔)。
///
/// 本型別刻意只有**資料**,沒有任何應用層語意:它不知道 `GroupingOverride`
/// 是什麼,也不知道 `ViewCommand`。翻譯是 app 的事(裁定 2026-08-04)。
///
/// 欄位對應流 D 框架 §4.2 的三段管線:
/// - `sort` → 呈現設定(不影響入選集合);
/// - `assignments` → **分類指派**(D-f2:不是 merge/split,故不可能衝突);
/// - `labels` → 顯示名(不影響群組身分)。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewDocument {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    /// node id → group id。**sparse**:未列者用 strategy 算出的結果。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assignments: BTreeMap<String, String>,
    /// group id → 顯示名。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
}

/// 專案宣告檔(`project.toml`,R3 的 import 表)。
///
/// # 為什麼需要它
///
/// `GraphStore::load` 要一個 `LibrarySpec`,但此前 store 裡**沒有任何檔案記錄
/// 這個專案需要哪些套件**,呼叫端只能傳 `LibrarySpec::default()`
/// (`natural: None`、`plugins: []`)。用了 `natural:en-standard` 的專案因此
/// 開不起來,而錯誤訊息還說「add it to your import table」——**指向一個不存在
/// 的表**(R13 的措辭當時就預設了 R3)。
///
/// # 為什麼不能從 `.chg` 的 library lock 反推
///
/// 每條主幹邊的 prelude 都有 `library <pkg>@<ver> sha256:`,故有演化的專案
/// 確實 recoverable。但:
///
/// - **只有一個 root 的專案沒有任何 `.chg`** → 零資訊,而那正是最需要它的時候;
/// - lock 是 **replay 產物**(當時用了什麼),import 表是**意圖**(這個專案要
///   什麼)。拿產物反推意圖,就表達不了「想加一個套件但還沒用到」。
///
/// # 為什麼是 TOML
///
/// R3 附則:依「功能與編輯方」分——人編輯的宣告檔用 TOML,機器產生的結果用
/// JSON。本檔是人寫的。
///
/// # `packages.lock.json` 為什麼不在這裡
///
/// **鎖只在套件來自二進位之外時才有工作做。** 目前所有套件都是 `include_str!`
/// 內嵌的,解析結果完全由引擎版本決定,不存在「同一份宣告在不同機器解出不同
/// 版本」。等 R9-a 的注入入口真的被 host 用來讀磁碟套件,再做。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectDocument {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 預設開哪個 `views/<name>.json`(R1)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_view: Option<String>,
    #[serde(default)]
    pub packages: ProjectPackages,
    /// Project-level manual sampling overrides. These are authoring data, not
    /// language snapshots, and therefore never participate in node identity.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weights: BTreeMap<String, f64>,
}

/// import 表本體。**只宣告直接依賴**;遞移依賴由各 package 的 `requires`
/// 展開,走既有的 `LibraryCatalog::visit()`(R3 ①)。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProjectPackages {
    /// Package-loader v2 roots.  Requirements may be unversioned
    /// (`catalog:case`) or exact (`catalog:case@1.0.0`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roots: Vec<String>,
    /// Project-local qualifier to package-id mappings.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub aliases: BTreeMap<String, String>,
    /// Legacy package-loader v1 fields.  They remain readable while old
    /// projects migrate, but must never be mixed with v2 intent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub std: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawProjectPackages {
    pub(crate) roots: Option<Vec<String>>,
    pub(crate) aliases: Option<BTreeMap<String, String>>,
    pub(crate) std: Option<Vec<String>>,
    pub(crate) natural: Option<String>,
    pub(crate) plugins: Option<Vec<String>>,
}

impl<'de> Deserialize<'de> for ProjectPackages {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = RawProjectPackages::deserialize(deserializer)?;
        let declares_v2 = raw.roots.is_some() || raw.aliases.is_some();
        let declares_legacy = raw.std.is_some() || raw.natural.is_some() || raw.plugins.is_some();
        if declares_v2 && declares_legacy {
            return Err(serde::de::Error::custom(
                "legacy std/natural/plugins cannot be combined with v2 roots/aliases",
            ));
        }
        Ok(Self {
            roots: raw.roots.unwrap_or_default(),
            aliases: raw.aliases.unwrap_or_default(),
            std: raw.std.unwrap_or_default(),
            natural: raw.natural,
            plugins: raw.plugins.unwrap_or_default(),
        })
    }
}

impl ProjectDocument {
    /// 由既有的 `LibrarySpec` 產生一份宣告(存檔用)。
    pub fn from_spec(spec: &LibrarySpec) -> ProjectDocument {
        ProjectDocument {
            packages: ProjectPackages {
                std: spec.std.iter().map(ToString::to_string).collect(),
                natural: spec.natural.as_ref().map(ToString::to_string),
                plugins: spec.plugins.iter().map(ToString::to_string).collect(),
                ..ProjectPackages::default()
            },
            ..ProjectDocument::default()
        }
    }

    /// Create a project declaration from package-loader v2 intent.
    pub fn from_package_spec(spec: &PackageSpec) -> ProjectDocument {
        ProjectDocument {
            packages: ProjectPackages {
                roots: spec.roots.iter().map(ToString::to_string).collect(),
                aliases: spec
                    .aliases
                    .iter()
                    .map(|(alias, package)| (alias.clone(), package.to_string()))
                    .collect(),
                ..ProjectPackages::default()
            },
            ..ProjectDocument::default()
        }
    }

    /// 翻成 `LibrarySpec`。
    ///
    /// **`std` 為空表示「不載入任何 std」,不是「用預設」。** 兩者必須分得開,
    /// 否則 R12 剛做出來的「不載入 `std:grambank`」就表達不了——而那正是
    /// 裁定 S 的重點:特權是一份**可覆寫**的預設值。
    /// 「用預設」由**檔案不存在**表達(見 [`GraphStore::read_project`])。
    pub fn to_spec(&self) -> Result<LibrarySpec, StoreError> {
        conlang_observability::trace_entry!("persistence::project", "to_spec");
        self.packages.validate_format()?;
        if self.packages.has_v2() {
            return Err(StoreError::ProjectFormat(
                "v2 package roots/aliases cannot be represented as a legacy LibrarySpec".to_owned(),
            ));
        }
        let parse = |text: &str| {
            text.parse::<LibraryId>()
                .map_err(|_| StoreError::InvalidPackageId(text.to_owned()))
        };
        Ok(LibrarySpec {
            std: self
                .packages
                .std
                .iter()
                .map(|id| parse(id))
                .collect::<Result<_, _>>()?,
            natural: self.packages.natural.as_deref().map(parse).transpose()?,
            plugins: self
                .packages
                .plugins
                .iter()
                .map(|id| parse(id))
                .collect::<Result<_, _>>()?,
        })
    }

    /// Translate either a v2 declaration or a legacy declaration into the
    /// open-namespace package intent consumed by the v2 resolver.
    pub fn to_package_spec(&self) -> Result<PackageSpec, StoreError> {
        conlang_observability::trace_entry!("persistence::project", "to_package_spec");
        self.packages.validate_format()?;
        if !self.packages.has_v2() {
            return Ok(PackageSpec::from_legacy(&self.to_spec()?));
        }

        let roots = self
            .packages
            .roots
            .iter()
            .map(|requirement| {
                requirement
                    .parse::<PackageRequirement>()
                    .map_err(|_| StoreError::InvalidPackageRequirement(requirement.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut spec = PackageSpec {
            roots,
            aliases: BTreeMap::new(),
        };
        for (alias, package) in &self.packages.aliases {
            let id = package
                .parse::<PackageId>()
                .map_err(|_| StoreError::InvalidPackageId(package.clone()))?;
            spec = spec
                .with_alias(alias.clone(), id)
                .map_err(|error| StoreError::ProjectFormat(error.to_string()))?;
        }
        Ok(spec)
    }
}

impl ProjectPackages {
    fn has_v2(&self) -> bool {
        !self.roots.is_empty() || !self.aliases.is_empty()
    }

    fn has_legacy(&self) -> bool {
        !self.std.is_empty() || self.natural.is_some() || !self.plugins.is_empty()
    }

    pub(super) fn validate_format(&self) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::project", "validate_format");
        if self.has_v2() && self.has_legacy() {
            return Err(StoreError::ProjectFormat(
                "legacy std/natural/plugins cannot be combined with v2 roots/aliases".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Typed contents of `packages.lock.json`.
///
/// Unlike [`PackageSpec`], this is not dependency intent: every entry is an
/// exact resolver result and therefore records version, semantic digest,
/// provenance, and compilation layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackagesLock {
    pub schema: String,
    pub packages: Vec<LockedPackage>,
}

impl Default for PackagesLock {
    fn default() -> Self {
        Self {
            schema: PACKAGES_LOCK_SCHEMA.to_owned(),
            packages: Vec::new(),
        }
    }
}

impl PackagesLock {
    pub fn from_resolved(resolved: &ResolvedPackages) -> Self {
        conlang_observability::trace_entry!("persistence::project", "from_resolved");
        let mut lock = Self {
            packages: resolved
                .selection
                .resolved
                .iter()
                .cloned()
                .map(LockedPackage::from)
                .collect(),
            ..Self::default()
        };
        lock.sort_canonical();
        lock
    }

    /// Prove that a fresh offline resolution is byte-for-byte compatible with
    /// the persisted exact records.  Project open must call this before using
    /// a lock-backed resolution for compile or replay.
    pub fn verify_resolved(&self, resolved: &ResolvedPackages) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::project", "verify_resolved");
        self.validate()?;
        let mut expected = self.clone();
        expected.sort_canonical();
        let actual = Self::from_resolved(resolved);
        let expected_ids = expected
            .packages
            .iter()
            .map(|package| package.id.to_string())
            .collect::<Vec<_>>();
        let actual_ids = actual
            .packages
            .iter()
            .map(|package| package.id.to_string())
            .collect::<Vec<_>>();
        if expected_ids != actual_ids {
            return Err(StoreError::PackageLockMismatch {
                package: "<package-set>".to_owned(),
                field: "packages",
                expected: expected_ids.join(","),
                actual: actual_ids.join(","),
            });
        }
        for (expected, actual) in expected.packages.iter().zip(&actual.packages) {
            if expected.version != actual.version {
                return Err(lock_mismatch(
                    expected,
                    "version",
                    expected.version.clone(),
                    actual.version.clone(),
                ));
            }
            if expected.digest != actual.digest {
                return Err(lock_mismatch(
                    expected,
                    "digest",
                    expected.digest.clone(),
                    actual.digest.clone(),
                ));
            }
            if expected.source != actual.source {
                return Err(lock_mismatch(
                    expected,
                    "source",
                    source_lock_text(&expected.source),
                    source_lock_text(&actual.source),
                ));
            }
            if expected.layer != actual.layer {
                return Err(lock_mismatch(
                    expected,
                    "layer",
                    expected.layer.keyword().to_owned(),
                    actual.layer.keyword().to_owned(),
                ));
            }
        }
        Ok(())
    }

    pub(super) fn sort_canonical(&mut self) {
        self.packages.sort_by(|left, right| {
            left.id
                .cmp(&right.id)
                .then(left.version.cmp(&right.version))
                .then(left.digest.cmp(&right.digest))
                .then(left.layer.cmp(&right.layer))
                .then(source_sort_key(&left.source).cmp(&source_sort_key(&right.source)))
        });
    }

    pub(super) fn validate(&self) -> Result<(), StoreError> {
        conlang_observability::trace_entry!("persistence::project", "validate");
        if self.schema != PACKAGES_LOCK_SCHEMA {
            return Err(StoreError::Format(format!(
                "packages.lock.json has unsupported schema {:?}",
                self.schema
            )));
        }
        let mut ids = BTreeSet::new();
        for package in &self.packages {
            if package.version.trim().is_empty() {
                return Err(StoreError::Format(format!(
                    "packages.lock.json package {} has an empty version",
                    package.id
                )));
            }
            if package.digest.len() != 64
                || !package
                    .digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            {
                return Err(StoreError::Format(format!(
                    "packages.lock.json package {} has an invalid sha256 digest",
                    package.id
                )));
            }
            if !ids.insert(package.id.clone()) {
                return Err(StoreError::Format(format!(
                    "packages.lock.json contains duplicate package {}",
                    package.id
                )));
            }
        }
        Ok(())
    }
}

pub(crate) fn lock_mismatch(
    package: &LockedPackage,
    field: &'static str,
    expected: String,
    actual: String,
) -> StoreError {
    StoreError::PackageLockMismatch {
        package: package.id.to_string(),
        field,
        expected,
        actual,
    }
}

impl From<&ResolvedPackages> for PackagesLock {
    fn from(value: &ResolvedPackages) -> Self {
        Self::from_resolved(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedPackage {
    pub id: PackageId,
    pub version: String,
    pub digest: String,
    pub source: PackageSource,
    pub layer: PackageLayer,
}

impl From<SelectedPackage> for LockedPackage {
    fn from(value: SelectedPackage) -> Self {
        Self {
            id: value.id,
            version: value.version,
            digest: value.digest,
            source: value.source,
            layer: value.layer,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPackagesLock {
    pub(crate) schema: String,
    pub(crate) packages: Vec<RawLockedPackage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawLockedPackage {
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) digest: String,
    pub(crate) source: RawPackageSource,
    pub(crate) layer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "location", rename_all = "snake_case")]
pub(crate) enum RawPackageSource {
    Embedded,
    Vendored(String),
    Installed(String),
    Injected(String),
}

impl From<&PackageSource> for RawPackageSource {
    fn from(value: &PackageSource) -> Self {
        match value {
            PackageSource::Embedded => Self::Embedded,
            PackageSource::Vendored(location) => Self::Vendored(location.clone()),
            PackageSource::Installed(location) => Self::Installed(location.clone()),
            PackageSource::Injected(location) => Self::Injected(location.clone()),
        }
    }
}

impl From<RawPackageSource> for PackageSource {
    fn from(value: RawPackageSource) -> Self {
        match value {
            RawPackageSource::Embedded => Self::Embedded,
            RawPackageSource::Vendored(location) => Self::Vendored(location),
            RawPackageSource::Installed(location) => Self::Installed(location),
            RawPackageSource::Injected(location) => Self::Injected(location),
        }
    }
}

pub(crate) fn source_sort_key(source: &PackageSource) -> (&'static str, &str) {
    match source {
        PackageSource::Embedded => ("embedded", ""),
        PackageSource::Vendored(location) => ("vendored", location),
        PackageSource::Installed(location) => ("installed", location),
        PackageSource::Injected(location) => ("injected", location),
    }
}

pub(crate) fn source_lock_text(source: &PackageSource) -> String {
    let (kind, location) = source_sort_key(source);
    if location.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind}:{location}")
    }
}

pub(crate) fn package_layer_from_keyword(value: &str) -> Result<PackageLayer, StoreError> {
    conlang_observability::trace_entry!("persistence::project", "package_layer_from_keyword");
    match value {
        "reference" => Ok(PackageLayer::Reference),
        "overlay" => Ok(PackageLayer::Overlay),
        "data" => Ok(PackageLayer::Data),
        _ => Err(StoreError::Format(format!(
            "packages.lock.json contains unknown layer {value:?}"
        ))),
    }
}

impl From<&PackagesLock> for RawPackagesLock {
    fn from(value: &PackagesLock) -> Self {
        Self {
            schema: value.schema.clone(),
            packages: value
                .packages
                .iter()
                .map(|package| RawLockedPackage {
                    id: package.id.to_string(),
                    version: package.version.clone(),
                    digest: package.digest.clone(),
                    source: RawPackageSource::from(&package.source),
                    layer: package.layer.keyword().to_owned(),
                })
                .collect(),
        }
    }
}

impl TryFrom<RawPackagesLock> for PackagesLock {
    type Error = StoreError;

    fn try_from(value: RawPackagesLock) -> Result<Self, Self::Error> {
        let mut lock = Self {
            schema: value.schema,
            packages: value
                .packages
                .into_iter()
                .map(|package| {
                    Ok(LockedPackage {
                        id: package
                            .id
                            .parse::<PackageId>()
                            .map_err(|_| StoreError::InvalidPackageId(package.id.clone()))?,
                        version: package.version,
                        digest: package.digest,
                        source: package.source.into(),
                        layer: package_layer_from_keyword(&package.layer)?,
                    })
                })
                .collect::<Result<Vec<_>, StoreError>>()?,
        };
        lock.validate()?;
        lock.sort_canonical();
        Ok(lock)
    }
}
