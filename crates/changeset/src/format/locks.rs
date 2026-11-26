//! Package and source identity digests.
//! Debug: set `CONLANG_LOG=changeset::format::locks=debug` in the host.

use crate::format::model::{LibraryLock, ReplayError, CHANGESET_SCHEMA_V1};
use conlang_language::{sha256_hex, LanguageDocument, LibraryId, LibrarySpec, ResolvedPackages};

/// 進 digest 前把 `\r\n` 收斂成 `\n`。
///
/// # 為什麼 digest 不能直接吃原始位元組
///
/// 套件原始碼由 `include_str!` 在**編譯期直接讀工作樹**。工作樹上的位元組
/// 帶有與內容無關的變異——最明顯的是換行符:Windows 檢出預設
/// `core.autocrlf=true`,沒被 `.gitattributes` 釘住的檔案就會是 CRLF。
/// 2026-08-07 的 CI 正是這樣掛的(`.conf`/`.tsv` 漏釘)。
///
/// 釘 `.gitattributes` 只治症狀:下一個副檔名還會踩,而 R9-a 的注入式套件
/// (host 從使用者磁碟讀)根本不受 `.gitattributes` 保護。
///
/// # 為什麼只收斂 `\r\n`,不多做
///
/// 判準是「**引擎解析時本來就看不見的差異,一分不多**」——digest 該是
/// 「引擎讀到什麼」的函數,不是「磁碟上躺著什麼」的函數。
///
/// * **`\r\n`**:`str::lines()` 切 `\n` 並丟掉行尾的 `\r`,每行再 `.trim()`。
///   實證:同一份 `.lang` 的 LF 版與 CRLF 版 canonical dump 完全相同。
///   看不見 ⇒ 收斂。
/// * **落單的 `\r`**:`str::lines()` **不**把它當換行,行中的 `\r` 會留在
///   `.trim()` 之後的文字裡。看得見 ⇒ **不動**。
/// * **尾端空白**:不是每個消費端都 trim,`data` 更是原文保存。看得見 ⇒ 不動。
/// * **檔案順序**:P50 ③ 明文要求路徑與檔案邊界進 digest,正是為了讓重排
///   被偵測到。正規化順序會**抵觸既有決策** ⇒ 不動。
///
/// 寧可 churn,不可讓兩份真的不同的內容撞同一個 digest——後者是 P26 的破口。
/// 一個套件進 lock digest 的**全部內容**。抽成獨立函式是為了可直接斷言
/// 「哪些東西被涵蓋」——digest 漏掉任何一項都會讓對應檔案改了卻不使 lock 失效
/// (破 P26 可重現性)。
///
/// 原始碼與資料一律經 [`lock_normalized`];其餘欄位(id/version/路徑/exports)
/// 是**解析後**的值,載入時已逐行 `.trim()`,不需要也不該再處理。
pub(crate) fn package_lock_content(package: &conlang_language::LibraryPackage) -> String {
    conlang_language::library::package_lock_content(package)
}

/// 測試用:讓外部斷言 digest 涵蓋範圍(見 `function_loading.rs`)。
#[doc(hidden)]
pub fn __lock_content_for_tests(package: &conlang_language::LibraryPackage) -> String {
    package_lock_content(package)
}

/// 一份 `LibrarySpec` 所選套件的**整體**鎖指紋。
///
/// 這是 `.chg` prelude 那組 `library <pkg>@<ver> sha256:<digest>` 的摘要形式:
/// 同一組套件內容 ⇒ 同一個字串。**選了哪些、各是什麼內容,兩者任一改變就改變。**
///
/// 提供它是為了讓呼叫端(如 `conlang-app` 的編譯快取)把「載了哪些套件」
/// 納入鍵,而**不必自己重寫一份鎖計算**——那會讓「鎖怎麼算」有兩個答案。
pub fn library_lock_digest(spec: &LibrarySpec) -> Result<String, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::locks", "library_lock_digest");
    let locks = package_locks(spec)?;
    Ok(lock_set_digest(&locks))
}

pub fn library_lock_digest_with_packages(packages: &ResolvedPackages) -> String {
    lock_set_digest(&package_locks_from_resolved(packages))
}

pub(crate) fn lock_set_digest(locks: &[LibraryLock]) -> String {
    let mut content = String::new();
    for lock in locks {
        content.push_str(&format!(
            "{}@{} sha256:{}\n",
            lock.package, lock.version, lock.digest
        ));
    }
    sha256_hex(content.as_bytes())
}

/// Preserve the historical `LibraryId` ordering for v1 lock files while
/// giving open v2 namespaces a deterministic order after the legacy set.
///
/// The old ID used the derived enum order `Std < Natural < Plugin`; sorting
/// the new string namespace directly would silently change existing lock-set
/// digests to `natural < plugin < std`.
pub(crate) fn package_lock_order_key(id: &LibraryId) -> (u8, &str, &str) {
    match id.namespace.as_str() {
        "std" => (0, "", id.name.as_str()),
        "natural" => (1, "", id.name.as_str()),
        "plugin" => (2, "", id.name.as_str()),
        namespace => (3, namespace, id.name.as_str()),
    }
}

pub(crate) fn package_locks(spec: &LibrarySpec) -> Result<Vec<LibraryLock>, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::locks", "package_locks");
    let catalog = conlang_language::library::embedded_catalog()
        .map_err(|error| ReplayError::Library(error.to_string()))?;
    let packages = catalog
        .resolve_legacy(spec)
        .map_err(|error| ReplayError::Library(error.to_string()))?;
    Ok(package_locks_from_resolved(&packages))
}

pub(crate) fn package_locks_from_resolved(packages: &ResolvedPackages) -> Vec<LibraryLock> {
    conlang_observability::trace_entry!("changeset::format::locks", "package_locks_from_resolved");
    let mut locks = packages
        .selection
        .resolved
        .iter()
        .map(|package| LibraryLock {
            package: package.id.clone(),
            version: package.version.clone(),
            digest: package.digest.clone(),
        })
        .collect::<Vec<_>>();
    locks.sort_by(|left, right| {
        package_lock_order_key(&left.package).cmp(&package_lock_order_key(&right.package))
    });
    locks
}

pub fn identity_manifest_digest(document: &LanguageDocument) -> Result<String, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::locks", "identity_manifest_digest");
    Ok(sha256_hex(document.manifest_json()?.as_bytes()))
}

pub fn change_set_prelude(
    document: &LanguageDocument,
    spec: &LibrarySpec,
    namespace: &str,
) -> Result<String, ReplayError> {
    conlang_observability::trace_entry!("changeset::format::locks", "change_set_prelude");
    let locks = package_locks(spec)?;
    change_set_prelude_with_locks(document, namespace, &locks)
}

pub fn change_set_prelude_with_packages(
    document: &LanguageDocument,
    packages: &ResolvedPackages,
    namespace: &str,
) -> Result<String, ReplayError> {
    conlang_observability::trace_entry!(
        "changeset::format::locks",
        "change_set_prelude_with_packages"
    );
    let mut source =
        change_set_prelude_with_locks(document, namespace, &package_locks_from_resolved(packages))?;
    if let Some(digest) = packages.alias_digest() {
        source.push_str(&format!("    package_aliases = sha256:{digest}\n"));
    }
    Ok(source)
}

pub(crate) fn change_set_prelude_with_locks(
    document: &LanguageDocument,
    namespace: &str,
    locks: &[LibraryLock],
) -> Result<String, ReplayError> {
    conlang_observability::trace_entry!(
        "changeset::format::locks",
        "change_set_prelude_with_locks"
    );
    let mut source = format!(
        "changeset {namespace}:\n    schema = {CHANGESET_SCHEMA_V1}\n    base_source = sha256:{}\n    base_identities = sha256:{}\n",
        document.identities().source_sha256,
        identity_manifest_digest(document)?
    );
    for lock in locks {
        source.push_str(&format!(
            "    library {}@{} sha256:{}\n",
            lock.package, lock.version, lock.digest
        ));
    }
    Ok(source)
}

pub(crate) fn verify_base_and_locks(
    base: &LanguageDocument,
    spec: &LibrarySpec,
    source_digest: &str,
    identity_digest: &str,
    locks: &[LibraryLock],
    aliases: Option<&str>,
) -> Result<(), ReplayError> {
    conlang_observability::trace_entry!("changeset::format::locks", "verify_base_and_locks");
    let catalog = conlang_language::library::embedded_catalog()
        .map_err(|error| ReplayError::Library(error.to_string()))?;
    let packages = catalog
        .resolve_legacy(spec)
        .map_err(|error| ReplayError::Library(error.to_string()))?;
    verify_base_and_locks_with_packages(
        base,
        &packages,
        source_digest,
        identity_digest,
        locks,
        aliases,
    )
}

pub(crate) fn verify_base_and_locks_with_packages(
    base: &LanguageDocument,
    packages: &ResolvedPackages,
    source_digest: &str,
    identity_digest: &str,
    locks: &[LibraryLock],
    aliases: Option<&str>,
) -> Result<(), ReplayError> {
    conlang_observability::trace_entry!(
        "changeset::format::locks",
        "verify_base_and_locks_with_packages"
    );
    if base.identities().source_sha256 != source_digest {
        return Err(ReplayError::BaseSourceMismatch);
    }
    if identity_manifest_digest(base)? != identity_digest {
        return Err(ReplayError::BaseIdentitiesMismatch);
    }
    if packages.alias_digest().as_deref() != aliases {
        return Err(ReplayError::LibraryLockMismatch(
            "package alias bindings differ".into(),
        ));
    }
    let actual = package_locks_from_resolved(packages);
    if actual != locks {
        return Err(ReplayError::LibraryLockMismatch(
            "resolved package/version/content set differs".to_owned(),
        ));
    }
    Ok(())
}
