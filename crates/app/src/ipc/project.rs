//! Project ownership and dirty-session replacement guard.
//! Debug: set `CONLANG_LOG=app::ipc::project=debug` in the host.

use crate::ipc::model::{ui_error, UiError};
use crate::ipc::session::UiSession;
use crate::wire::ProjectSummaryV1;
use conlang_language::LibrarySpec;
use std::path::Path;

/// Launcher 可以在沒有專案時存在；Tauri 只管理這一個 slot。
#[derive(Debug, Default)]
pub struct ProjectSlot {
    session: Option<UiSession>,
}

impl ProjectSlot {
    pub fn summary(&self) -> Option<ProjectSummaryV1> {
        conlang_observability::trace_entry!("app::ipc::project", "summary");
        self.session.as_ref().map(UiSession::summary)
    }

    pub fn open(
        &mut self,
        path: impl AsRef<Path>,
        discard_dirty: bool,
    ) -> Result<ProjectSummaryV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::project", "open");
        self.ensure_replace_allowed(discard_dirty)?;
        let next = UiSession::open(path, LibrarySpec::default())?;
        let summary = next.summary();
        self.session = Some(next);
        Ok(summary)
    }

    pub fn create(
        &mut self,
        path: impl AsRef<Path>,
        source_path: Option<impl AsRef<Path>>,
        name: Option<String>,
        namespace: &str,
        discard_dirty: bool,
    ) -> Result<ProjectSummaryV1, UiError> {
        conlang_observability::trace_entry!("app::ipc::project", "create");
        self.ensure_replace_allowed(discard_dirty)?;
        let next = UiSession::create(path, source_path, name, namespace)?;
        let summary = next.summary();
        self.session = Some(next);
        Ok(summary)
    }

    pub fn close(&mut self, discard_dirty: bool) -> Result<(), UiError> {
        conlang_observability::trace_entry!("app::ipc::project", "close");
        self.ensure_replace_allowed(discard_dirty)?;
        self.session = None;
        Ok(())
    }

    pub fn session(&self) -> Result<&UiSession, UiError> {
        self.session
            .as_ref()
            .ok_or_else(|| ui_error("APP_NO_PROJECT", "no project is open"))
    }

    pub fn session_mut(&mut self) -> Result<&mut UiSession, UiError> {
        self.session
            .as_mut()
            .ok_or_else(|| ui_error("APP_NO_PROJECT", "no project is open"))
    }

    fn ensure_replace_allowed(&self, discard_dirty: bool) -> Result<(), UiError> {
        if !discard_dirty && self.session.as_ref().is_some_and(UiSession::is_dirty) {
            return Err(ui_error(
                "APP_DIRTY_PROJECT",
                "save or discard the current project before replacing it",
            ));
        }
        Ok(())
    }
}
