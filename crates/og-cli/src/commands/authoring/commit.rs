//! CLI check/cook orchestration layered over `og_author::source_transaction`.
use og_author::source_transaction::{self, ApplyError, Plan};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub(crate) struct CommitError {
    pub message: String,
    pub diagnostics: Vec<serde_json::Value>,
}

impl From<String> for CommitError {
    fn from(message: String) -> Self {
        Self {
            message,
            diagnostics: Vec::new(),
        }
    }
}

pub(crate) fn validate(root: &Path) -> Result<(), CommitError> {
    // Use the same structural and TypeScript gate as run/build/test, inside
    // the source transaction so a rejected install restores every source.
    let package = crate::project::engine_package(Some(root))
        .ok_or_else(|| CommitError::from(crate::project::NO_ENGINE.to_string()))?;
    let project = crate::project::Project::open(root)?;
    let report = crate::check::gate(&project, &package, false)?;
    if report.ok() {
        Ok(())
    } else {
        let diagnostics = report.json()["diagnostics"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        Err(CommitError {
            message: format!(
                "{} error(s) in the check with this change; nothing written",
                report.diagnostics.len()
            ),
            diagnostics,
        })
    }
}

/// Apply `plan` under `og_author::source_transaction` and run the structural/TS
/// check (and optional cook) before clearing the recovery journal.
pub(crate) fn commit(root: &Path, plan: &Plan, cook: bool) -> Result<Vec<String>, CommitError> {
    let res = source_transaction::apply(root, plan, |root| -> Result<(), CommitError> {
        validate(root)?;
        if cook {
            crate::cook::cook(root, 0, false).map_err(CommitError::from)?;
        }
        Ok(())
    });
    match res {
        Ok((files, ())) => Ok(files),
        Err(ApplyError::Finish(err)) => Err(err),
        Err(ApplyError::Rollback { finish, rollback }) => {
            let mut msg = finish.message;
            for d in rollback {
                msg.push('\n');
                msg.push_str(&d.to_string());
            }
            Err(CommitError {
                message: msg,
                diagnostics: finish.diagnostics,
            })
        }
        Err(ApplyError::Transaction(diags)) => Err(CommitError::from(
            diags
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )),
    }
}

pub(crate) struct Removal {
    pub files: Vec<String>,
    pub cooked: bool,
    pub validated: bool,
    pub diagnostics: Vec<serde_json::Value>,
}

/// Unlike ordinary edits, forced deletion commits content diagnostics. A
/// checker failure is not a successful check; an inability to run the cooker
/// remains an error and restores both sources and the previous cooked state.
pub(crate) fn remove(root: &Path, plan: &Plan, cook: bool) -> Result<Removal, String> {
    let (files, (cooked, validated, diagnostics)) =
        source_transaction::apply(root, plan, |root| -> Result<_, String> {
            let package =
                crate::project::engine_package(Some(root)).ok_or(crate::project::NO_ENGINE)?;
            let project = crate::project::Project::open(root)?;
            let check = crate::check::gate(&project, &package, false)?;
            let mut diagnostics = check.json()["diagnostics"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if !cook {
                return Ok((false, check.ok(), diagnostics));
            }
            let mut backup = CookBackup::new(root)?;
            let result: Result<_, String> = (|| {
                if !check.ok() {
                    // The cook's graph builder cannot run with dangling content
                    // references (it returns Err before it can produce a Report).
                    // Do not mistake that for a completed cook or keep the old
                    // outputs/index alive. The next successful cook rebuilds them.
                    backup.invalidate()?;
                    og_cook::cook::assets::Index::default()
                        .write(root)
                        .map_err(|e| e.to_string())?;
                    return Ok((false, false, diagnostics));
                }
                let code = crate::cook::code_graph(root)?;
                let mut mesh = crate::cook::mesh_options(root)?;
                mesh.raycast = code.raycast;
                let report = og_cook::cook_project(
                    root,
                    &og_cook::CookOptions {
                        progress: true,
                        schemas: og_cook::cook::engine_schemas(),
                        texture: crate::cook::texture_options(root, false)?,
                        mesh,
                        code,
                        ..Default::default()
                    },
                )
                .map_err(|e| format!("og cook could not run: {e}"))?;
                diagnostics.extend(
                    report
                        .errors()
                        .into_iter()
                        .map(|message| serde_json::json!({"code":"cook","message":message})),
                );
                Ok((report.ok(), report.ok(), diagnostics))
            })();
            match result {
                Ok(result) => Ok(result),
                Err(error) => match backup.restore() {
                    Ok(()) => Err(error),
                    Err(restore) => {
                        backup.keep = true;
                        Err(format!(
                            "{error}\nrollback cooked state: {restore}; recovery copy: {}",
                            backup.saved.display()
                        ))
                    }
                },
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Removal {
        files,
        cooked,
        validated,
        diagnostics,
    })
}

// Cook-owned artifacts only: never snapshot a project source or an install.
// Copies, rather than hard links, preserve rollback when a cooker writes a
// manifest in place. Forced deletion is exceptional; normal edits keep their
// existing incremental path without this backup.
const COOK_STATE: &[&str] = &[
    "cooked",
    ".og/cook",
    ".og/cook-index",
    ".og/publish-assets.json",
    crate::cook::COOK_REPORT,
];

struct CookBackup {
    root: PathBuf,
    saved: PathBuf,
    present: Vec<bool>,
    keep: bool,
}

impl CookBackup {
    fn new(root: &Path) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let saved = loop {
            let path = root.join(format!(
                ".og/authoring-cook-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        };
        let mut backup = Self {
            root: root.into(),
            saved,
            present: Vec::new(),
            keep: false,
        };
        for (i, path) in COOK_STATE.iter().enumerate() {
            let source = root.join(path);
            let mut ancestor = source.parent();
            while let Some(path) = ancestor.filter(|p| p.starts_with(root) && *p != root) {
                if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
                    return Err(format!("{}: refusing a symlink", path.display()));
                }
                ancestor = path.parent();
            }
            match fs::symlink_metadata(&source) {
                Ok(_) => {
                    Self::copy(&source, &backup.saved.join(i.to_string()))?;
                    backup.present.push(true);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => backup.present.push(false),
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(backup)
    }

    fn copy(from: &Path, to: &Path) -> Result<(), String> {
        let meta = fs::symlink_metadata(from).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            fs::create_dir(to).map_err(|e| e.to_string())?;
            for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                Self::copy(&entry.path(), &to.join(entry.file_name()))?;
            }
            Ok(())
        } else if meta.is_file() {
            fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string())
        } else {
            Err(format!(
                "{}: cooked state must contain only regular files/directories",
                from.display()
            ))
        }
    }

    fn invalidate(&self) -> Result<(), String> {
        for path in COOK_STATE {
            let path = self.root.join(path);
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() => fs::remove_dir_all(&path),
                Ok(_) => fs::remove_file(&path),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
            }
            .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    }

    fn restore(&self) -> Result<(), String> {
        self.invalidate()?;
        for (i, present) in self.present.iter().enumerate() {
            if *present {
                let to = self.root.join(COOK_STATE[i]);
                fs::create_dir_all(to.parent().ok_or("cooked state has no parent")?)
                    .map_err(|e| e.to_string())?;
                Self::copy(&self.saved.join(i.to_string()), &to)?;
            }
        }
        Ok(())
    }
}

impl Drop for CookBackup {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.saved);
        }
    }
}
