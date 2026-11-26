//! Traversal checks and atomic filesystem operations.
//! Debug: set `CONLANG_LOG=persistence::filesystem=debug` in the host.

use crate::error::StoreError;
use conlang_changeset::evolution::NodeId;
use conlang_language::PackageFile;
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub(crate) fn checked_relative(path: &Path) -> Result<&Path, StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "checked_relative");
    let mut any = false;
    for component in path.components() {
        match component {
            Component::Normal(_) => any = true,
            _ => return Err(StoreError::InvalidAnnotationPath(path.to_path_buf())),
        }
    }
    if !any {
        return Err(StoreError::InvalidAnnotationPath(path.to_path_buf()));
    }
    Ok(path)
}

pub(crate) fn annotation_target(
    root: &Path,
    relative: &Path,
    create_parents: bool,
) -> Result<PathBuf, StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "annotation_target");
    let root_metadata = fs::symlink_metadata(root).map_err(|source| StoreError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    if root_metadata.file_type().is_symlink() {
        return Err(StoreError::Format(format!(
            "annotation root is a symlink: {}",
            root.display()
        )));
    }
    let components = relative
        .components()
        .map(|component| match component {
            Component::Normal(value) => Ok(value),
            _ => Err(StoreError::InvalidAnnotationPath(relative.to_path_buf())),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut current = root.to_path_buf();
    for (index, component) in components.iter().enumerate() {
        current.push(component);
        let is_target = index + 1 == components.len();
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(StoreError::Format(format!(
                    "annotation path crosses symlink {}",
                    current.display()
                )));
            }
            Ok(metadata) if !is_target && !metadata.is_dir() => {
                return Err(StoreError::Format(format!(
                    "annotation parent {} is not a directory",
                    current.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !is_target && create_parents {
                    fs::create_dir(&current).map_err(|source| StoreError::Io {
                        path: current.clone(),
                        source,
                    })?;
                }
            }
            Err(source) => {
                return Err(StoreError::Io {
                    path: current,
                    source,
                });
            }
        }
    }
    Ok(current)
}

pub(crate) fn read_utf8_file(path: &Path) -> Result<String, StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "read_utf8_file");
    String::from_utf8(read_bytes(path)?).map_err(|_| StoreError::PackageFileNotUtf8(path.into()))
}

pub(crate) fn join_package_files(files: &[PackageFile]) -> String {
    files
        .iter()
        .map(|file| file.source.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn path_to_slash_string(path: &Path) -> Option<String> {
    let mut segments = Vec::new();
    for component in path.components() {
        let Component::Normal(segment) = component else {
            return None;
        };
        segments.push(segment.to_str()?);
    }
    Some(segments.join("/"))
}

pub(crate) fn json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "json_bytes");
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(crate) fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "read_json");
    Ok(serde_json::from_slice(&read_bytes(path)?)?)
}

pub(crate) fn read_bytes(path: &Path) -> Result<Vec<u8>, StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "read_bytes");
    let mut file = File::open(path).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut content = Vec::new();
    file.read_to_end(&mut content)
        .map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(content)
}

pub(crate) fn write_new_file(path: &Path, content: &[u8]) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "write_new_file");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(content).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    file.sync_all().map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn atomic_write(path: &Path, content: &[u8]) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "atomic_write");
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| StoreError::Format("target filename is not UTF-8".to_owned()))?;
    let temporary = path.with_file_name(format!(".{name}.tmp"));
    if temporary.exists() {
        remove_file(&temporary)?;
    }
    write_new_file(&temporary, content)?;
    replace_file(&temporary, path)
}

#[cfg(not(windows))]
pub(crate) fn replace_file(temporary: &Path, path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "replace_file");
    fs::rename(temporary, path).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(windows)]
pub(crate) fn replace_file(temporary: &Path, path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "replace_file");
    if path.exists() {
        windows_atomic_replace::replace_existing(path, temporary)
    } else {
        fs::rename(temporary, path).map_err(|source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        })
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows_atomic_replace {
    use super::{Path, StoreError};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

    pub(super) fn replace_existing(path: &Path, temporary: &Path) -> Result<(), StoreError> {
        let replaced = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        let replacement = temporary
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<_>>();
        // SAFETY: both paths are owned, NUL-terminated UTF-16 buffers that
        // remain alive for the call. Backup/exclusion/preserved pointers are
        // null as allowed by ReplaceFileW. No Rust references cross the FFI.
        let replaced = unsafe {
            ReplaceFileW(
                replaced.as_ptr(),
                replacement.as_ptr(),
                ptr::null(),
                0,
                ptr::null(),
                ptr::null(),
            )
        };
        if replaced == 0 {
            Err(StoreError::Io {
                path: path.to_path_buf(),
                source: std::io::Error::last_os_error(),
            })
        } else {
            Ok(())
        }
    }
}

pub(crate) fn ensure_same(
    path: &Path,
    expected: &[u8],
    id: &NodeId,
    field: &'static str,
) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "ensure_same");
    if read_bytes(path)? == expected {
        Ok(())
    } else {
        Err(StoreError::ImmutableNode {
            node: id.as_str().to_owned(),
            field,
        })
    }
}

pub(crate) fn create_dir_all(path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "create_dir_all");
    fs::create_dir_all(path).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn require_directory(path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "require_directory");
    let metadata = fs::metadata(path).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if metadata.is_dir() {
        Ok(())
    } else {
        Err(StoreError::Format(format!(
            "{} is not a directory",
            path.display()
        )))
    }
}

pub(crate) fn require_node_dir(path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "require_node_dir");
    require_directory(path)
}

pub(crate) fn remove_file(path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "remove_file");
    fs::remove_file(path).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn remove_dir_all(path: &Path) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "remove_dir_all");
    fs::remove_dir_all(path).map_err(|source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn collect_files(
    root: &Path,
    current: &Path,
    output: &mut Vec<PathBuf>,
) -> Result<(), StoreError> {
    conlang_observability::trace_entry!("persistence::filesystem", "collect_files");
    let mut entries = fs::read_dir(current).map_err(|source| StoreError::Io {
        path: current.to_path_buf(),
        source,
    })?;
    while let Some(entry) = entries
        .next()
        .transpose()
        .map_err(|source| StoreError::Io {
            path: current.to_path_buf(),
            source,
        })?
    {
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| StoreError::Io {
            path: path.clone(),
            source,
        })?;
        if file_type.is_symlink() {
            return Err(StoreError::Format(format!(
                "annotation tree contains symlink {}",
                path.display()
            )));
        }
        if file_type.is_dir() {
            collect_files(root, &path, output)?;
        } else if file_type.is_file() {
            output.push(
                path.strip_prefix(root)
                    .map_err(|error| StoreError::Format(error.to_string()))?
                    .to_path_buf(),
            );
        } else {
            return Err(StoreError::Format(format!(
                "annotation tree contains unsupported entry {}",
                path.display()
            )));
        }
    }
    Ok(())
}
