//! Vendored package discovery and file loading.
//! Debug: set `CONLANG_LOG=persistence::packages=debug` in the host.

use crate::error::StoreError;
use crate::filesystem::read_utf8_file;
use conlang_language::PackageFile;
use serde::Deserialize;
use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Filesystem-routing subset of a v2 `package.toml`.  The complete, original
/// TOML document is still forwarded to `conlang-language` for semantic
/// validation; this host view only decides which in-store files to read.
#[derive(Debug, Deserialize)]
pub(crate) struct VendoredManifest {
    pub(crate) schema: u32,
    #[serde(default = "default_exports_path")]
    pub(crate) exports: String,
    #[serde(default = "default_tables_path")]
    pub(crate) tables: String,
    #[serde(default)]
    pub(crate) code: Vec<String>,
    #[serde(default)]
    pub(crate) functions: Vec<String>,
    #[serde(default)]
    pub(crate) data: Vec<String>,
}

pub(crate) fn default_exports_path() -> String {
    "config/exports.tsv".to_owned()
}

/// `config/tables.tsv` 綁 data 檔到表型穩定 ID。缺檔合法(= 沒有具型別的表)。
pub(crate) fn default_tables_path() -> String {
    "config/tables.tsv".to_owned()
}

pub(crate) fn discover_package_manifests(
    directory: &Path,
    manifests: &mut Vec<PathBuf>,
) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::packages", "discover_package_manifests");
    let metadata = fs::symlink_metadata(directory).map_err(|source| StoreError::Io {
        path: directory.to_path_buf(),
        source,
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StoreError::Format(format!(
            "vendored package directory is not a real directory: {}",
            directory.display()
        )));
    }

    let entries = fs::read_dir(directory).map_err(|source| StoreError::Io {
        path: directory.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| StoreError::Io {
            path: directory.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|source| StoreError::Io {
            path: path.clone(),
            source,
        })?;
        if metadata.file_type().is_symlink() {
            return Err(StoreError::Format(format!(
                "vendored packages may not contain symlinks: {}",
                path.display()
            )));
        }
        if metadata.is_dir() {
            discover_package_manifests(&path, manifests)?;
        } else if metadata.is_file() && entry.file_name() == OsStr::new("package.toml") {
            manifests.push(path);
        }
    }
    Ok(())
}

pub(crate) fn normalize_manifest_path(
    manifest: &Path,
    field: &'static str,
    raw: &str,
) -> Result<(String, PathBuf), StoreError> {
    conlang_observability::trace_entry!("persistence::packages", "normalize_manifest_path");
    let normalized = raw.trim().replace('\\', "/");
    let segments = normalized.split('/').collect::<Vec<_>>();
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.contains(':')
        || segments
            .iter()
            .any(|segment| segment.is_empty() || *segment == "." || *segment == "..")
    {
        return Err(StoreError::InvalidPackagePath {
            manifest: manifest.to_path_buf(),
            field,
            path: raw.to_owned(),
        });
    }
    let mut relative = PathBuf::new();
    for segment in segments {
        relative.push(segment);
    }
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(StoreError::InvalidPackagePath {
            manifest: manifest.to_path_buf(),
            field,
            path: raw.to_owned(),
        });
    }
    Ok((normalized, relative))
}

pub(crate) fn read_manifest_files(
    package_root: &Path,
    manifest: &Path,
    field: &'static str,
    paths: &[String],
) -> Result<Vec<PackageFile>, StoreError> {
    conlang_observability::trace_entry!("persistence::packages", "read_manifest_files");
    paths
        .iter()
        .map(|path| read_manifest_file(package_root, manifest, field, path))
        .collect()
}

pub(crate) fn read_optional_manifest_file(
    package_root: &Path,
    manifest: &Path,
    field: &'static str,
    raw: &str,
) -> Result<Option<PackageFile>, StoreError> {
    conlang_observability::trace_entry!("persistence::packages", "read_optional_manifest_file");
    let (normalized, relative) = normalize_manifest_path(manifest, field, raw)?;
    let root_metadata = fs::symlink_metadata(package_root).map_err(|source| StoreError::Io {
        path: package_root.to_path_buf(),
        source,
    })?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(StoreError::Format(format!(
            "vendored package root is not a real directory: {}",
            package_root.display()
        )));
    }

    let components = relative.components().collect::<Vec<_>>();
    let mut current = package_root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(segment) = component else {
            return Err(StoreError::InvalidPackagePath {
                manifest: manifest.to_path_buf(),
                field,
                path: raw.to_owned(),
            });
        };
        current.push(segment);
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(StoreError::Io {
                    path: current,
                    source,
                })
            }
        };
        if metadata.file_type().is_symlink() {
            return Err(StoreError::InvalidPackagePath {
                manifest: manifest.to_path_buf(),
                field,
                path: raw.to_owned(),
            });
        }
        let is_target = index + 1 == components.len();
        if (!is_target && !metadata.is_dir()) || (is_target && !metadata.is_file()) {
            return Err(StoreError::Format(format!(
                "vendored package path has the wrong file type: {}",
                current.display()
            )));
        }
    }

    Ok(Some(PackageFile {
        path: normalized,
        source: read_utf8_file(&current)?,
    }))
}

pub(crate) fn read_manifest_file(
    package_root: &Path,
    manifest: &Path,
    field: &'static str,
    raw: &str,
) -> Result<PackageFile, StoreError> {
    conlang_observability::trace_entry!("persistence::packages", "read_manifest_file");
    let (normalized, relative) = normalize_manifest_path(manifest, field, raw)?;
    let root_metadata = fs::symlink_metadata(package_root).map_err(|source| StoreError::Io {
        path: package_root.to_path_buf(),
        source,
    })?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err(StoreError::Format(format!(
            "vendored package root is not a real directory: {}",
            package_root.display()
        )));
    }

    let components = relative.components().collect::<Vec<_>>();
    let mut current = package_root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        let Component::Normal(segment) = component else {
            return Err(StoreError::InvalidPackagePath {
                manifest: manifest.to_path_buf(),
                field,
                path: raw.to_owned(),
            });
        };
        current.push(segment);
        let metadata = fs::symlink_metadata(&current).map_err(|source| StoreError::Io {
            path: current.clone(),
            source,
        })?;
        if metadata.file_type().is_symlink() {
            return Err(StoreError::InvalidPackagePath {
                manifest: manifest.to_path_buf(),
                field,
                path: raw.to_owned(),
            });
        }
        let is_target = index + 1 == components.len();
        if (!is_target && !metadata.is_dir()) || (is_target && !metadata.is_file()) {
            return Err(StoreError::Format(format!(
                "vendored package path has the wrong file type: {}",
                current.display()
            )));
        }
    }

    Ok(PackageFile {
        path: normalized,
        source: read_utf8_file(&current)?,
    })
}
