//! One authoring operation, including raw files and newly created declarations.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone)]
pub(crate) struct Change {
    pub file: String,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}

#[derive(Default)]
pub(crate) struct Plan {
    changes: BTreeMap<String, Change>,
    directories: BTreeSet<String>,
}

impl Plan {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn planned_files(&self) -> Vec<String> {
        self.changes
            .values()
            .filter(|c| c.before != c.after)
            .map(|c| c.file.clone())
            .collect()
    }
}

impl Deref for Plan {
    type Target = BTreeMap<String, Change>;

    fn deref(&self) -> &Self::Target {
        &self.changes
    }
}

impl DerefMut for Plan {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.changes
    }
}

pub(crate) fn checked(root: &Path, file: &str) -> Result<PathBuf, String> {
    if file.is_empty()
        || file.contains(['\\', ':', '\0'])
        || file.chars().any(char::is_control)
        || file
            .split('/')
            .any(|s| s.is_empty() || s.starts_with('.') || s.ends_with(['.', ' ']))
    {
        return Err(
            "use a canonical project-relative path with no hidden segments or traversal".into(),
        );
    }
    let mut path = root.to_path_buf();
    for part in file.split('/') {
        if matches!(
            part.to_ascii_lowercase().as_str(),
            "node_modules" | "cooked" | "og-out" | "dist" | "target"
        ) {
            return Err("cannot edit an install or generated output".into());
        }
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!("{}: refusing a symlink", path.display()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(path)
}

pub(crate) fn read(root: &Path, file: &str) -> Result<Option<Vec<u8>>, String> {
    let path = checked(root, file)?;
    match fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{file}: {e}")),
    }
}

pub(crate) fn put(
    plan: &mut Plan,
    root: &Path,
    file: &str,
    after: Option<Vec<u8>>,
    force: bool,
) -> Result<(), String> {
    if let Some(change) = plan.get_mut(file) {
        change.after = after;
        return Ok(());
    }
    let before = read(root, file)?;
    if before.is_some() && after.is_some() && !force {
        return Err(format!("{file}: exists; use --force to replace"));
    }
    plan.insert(
        file.into(),
        Change {
            file: file.into(),
            before,
            after,
        },
    );
    Ok(())
}

pub(crate) fn text(plan: &Plan, root: &Path, file: &str) -> Result<String, String> {
    let bytes = match plan.get(file) {
        Some(c) => c.after.clone(),
        None => read(root, file)?,
    }
    .ok_or_else(|| format!("{file}: missing source"))?;
    String::from_utf8(bytes).map_err(|e| format!("{file}: {e}"))
}

/// Snapshot only this explicitly owned tree, without following symlinks or
/// accepting generated/hidden paths. Later additions are not in the read set
/// and survive: directory cleanup uses rmdir, never a recursive delete.
pub(crate) fn remove_tree(
    plan: &mut Plan,
    root: &Path,
    directory: &str,
) -> Result<Vec<String>, String> {
    let path = checked(root, directory)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(format!("{directory}: owned root must be a real directory")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{directory}: {e}")),
    }
    let mut directories = vec![directory.to_owned()];
    let mut files = Vec::new();
    while let Some(directory) = directories.pop() {
        let path = checked(root, &directory)?;
        plan.directories.insert(directory.clone());
        for entry in fs::read_dir(&path).map_err(|e| format!("{directory}: {e}"))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let name = name.to_str().ok_or("owned source paths must be UTF-8")?;
            let file = format!("{directory}/{name}");
            let path = checked(root, &file)?;
            let meta = fs::symlink_metadata(&path).map_err(|e| format!("{file}: {e}"))?;
            if meta.is_dir() {
                directories.push(file);
            } else if meta.is_file() {
                put(plan, root, &file, None, true)?;
                files.push(file);
            } else {
                return Err(format!(
                    "{file}: owned sources must be regular files/directories"
                ));
            }
        }
    }
    files.sort();
    Ok(files)
}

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

fn write(
    root: &Path,
    file: &str,
    bytes: Option<&[u8]>,
    created: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let path = checked(root, file)?;
    if let Some(bytes) = bytes {
        let parent = path.parent().ok_or("source has no parent")?;
        let mut directory = root.to_path_buf();
        for part in parent.strip_prefix(root).map_err(|e| e.to_string())? {
            directory.push(part);
            match fs::create_dir(&directory) {
                Ok(()) => created.push(directory.clone()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let meta = fs::symlink_metadata(&directory).map_err(|e| e.to_string())?;
                    if !meta.is_dir() || meta.file_type().is_symlink() {
                        return Err(format!(
                            "{}: source parent must be a real directory",
                            directory.display()
                        ));
                    }
                }
                Err(e) => return Err(format!("{}: {e}", directory.display())),
            }
        }
        let permissions = fs::metadata(&path).ok().map(|m| m.permissions());
        if permissions.as_ref().is_some_and(|p| p.readonly()) {
            return Err(format!("{file}: read-only source"));
        }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let (temporary, mut output) = loop {
            let temporary = parent.join(format!(
                ".og-authoring-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)
            {
                Ok(output) => break (temporary, output),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        };
        let result = (|| {
            output.write_all(bytes)?;
            if let Some(permissions) = permissions {
                output.set_permissions(permissions)?;
            }
            output.sync_all()?;
            drop(output);
            fs::rename(&temporary, &path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result.map_err(|e: std::io::Error| e.to_string())
    } else {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Compare the entire read set under the same lock as inspector source edits.
/// Rollback restores original bytes if validation or the optional cook rejects,
/// preserving structured check diagnostics on failure.
pub(crate) fn commit(root: &Path, plan: &Plan, cook: bool) -> Result<Vec<String>, CommitError> {
    let mut validation_diagnostics: Vec<serde_json::Value> = Vec::new();
    let res = apply(root, plan, |root| {
        if let Err(err) = validate(root) {
            validation_diagnostics = err.diagnostics;
            return Err(err.message);
        }
        if cook {
            crate::cook::cook(root, 0, false)?;
        }
        Ok(())
    });
    match res {
        Ok((files, ())) => Ok(files),
        Err(message) => Err(CommitError {
            message,
            diagnostics: validation_diagnostics,
        }),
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
    let (files, (cooked, validated, diagnostics)) = apply(root, plan, |root| {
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
            // An Ok report has already pruned gone/failed outputs and updated
            // the incremental index, even when individual assets failed.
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
    })?;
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
            // Reject symlinked ancestors as well as entries in the tree.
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

fn apply<T>(
    root: &Path,
    plan: &Plan,
    finish: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<(Vec<String>, T), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let state = root.join(".og");
    match fs::symlink_metadata(&state) {
        Ok(m) if m.file_type().is_symlink() || !m.is_dir() => {
            return Err(".og must be a real directory".into());
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(&state).map_err(|e| e.to_string())?
        }
        Err(e) => return Err(e.to_string()),
    }
    let lock_path = state.join("source-edit.lock");
    if fs::symlink_metadata(&lock_path).is_ok_and(|m| m.file_type().is_symlink() || !m.is_file()) {
        return Err("source-edit.lock must be a regular file".into());
    }
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|e| e.to_string())?;
    lock.lock().map_err(|e| e.to_string())?;
    if state.join("source-transaction.json").exists() {
        return Err("interrupted source save needs recovery before authoring; retry the inspector save first".into());
    }
    for change in plan.values() {
        if read(&root, &change.file)? != change.before {
            return Err(format!(
                "{}: source changed while preparing the operation",
                change.file
            ));
        }
    }
    let changes: Vec<_> = plan.values().filter(|c| c.before != c.after).collect();
    let mut applied = Vec::new();
    let mut created = Vec::new();
    let mut removed = Vec::new();
    let result = (|| {
        for change in &changes {
            write(&root, &change.file, change.after.as_deref(), &mut created)?;
            applied.push(*change);
        }
        let mut directories = plan.directories.iter().collect::<Vec<_>>();
        directories.sort_by_key(|path| std::cmp::Reverse(path.split('/').count()));
        for directory in directories {
            let path = checked(&root, directory)?;
            let permissions = match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() => meta.permissions(),
                Ok(_) => {
                    return Err(format!(
                        "{directory}: owned directory changed during transaction"
                    ));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("{directory}: {e}")),
            };
            match fs::remove_dir(&path) {
                Ok(()) => removed.push((directory.clone(), permissions)),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
                    ) => {}
                Err(e) => return Err(format!("{directory}: {e}")),
            }
        }
        finish(&root)
    })();
    let value = match result {
        Ok(value) => value,
        Err(error) => {
            let mut errors = vec![error];
            // Parents first, preserving both originally empty directories and
            // externally re-created directories when the operation rolls back.
            for (directory, permissions) in removed.into_iter().rev() {
                let restored = (|| -> Result<(), String> {
                    let path = checked(&root, &directory)?;
                    match fs::create_dir(&path) {
                        Ok(()) => {
                            fs::set_permissions(&path, permissions).map_err(|e| e.to_string())
                        }
                        Err(e)
                            if e.kind() == std::io::ErrorKind::AlreadyExists && path.is_dir() =>
                        {
                            Ok(())
                        }
                        Err(e) => Err(e.to_string()),
                    }
                })();
                if let Err(e) = restored {
                    errors.push(format!("rollback directory {directory}: {e}"));
                }
            }
            for change in applied.into_iter().rev() {
                let current = read(&root, &change.file);
                if current.as_ref().is_ok_and(|bytes| bytes == &change.before) {
                    continue;
                }
                if !current.as_ref().is_ok_and(|bytes| bytes == &change.after) {
                    errors.push(format!(
                    "rollback {}: source changed outside the transaction; preserved external edit",
                    change.file
                ));
                    continue;
                }
                if let Err(e) = write(&root, &change.file, change.before.as_deref(), &mut created) {
                    errors.push(format!("rollback {}: {e}", change.file));
                }
            }
            // Track successful mkdir calls, not a preflight existence snapshot:
            // directories supplied by another writer never belong to us. rmdir
            // preserves any external files/subdirectories added in the meantime.
            created.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
            for directory in created {
                let relative = directory
                    .strip_prefix(&root)
                    .expect("created inside project")
                    .to_string_lossy()
                    .replace('\\', "/");
                if let Err(e) = checked(&root, &relative) {
                    errors.push(format!(
                        "rollback directory {relative}: {e}; preserved external change"
                    ));
                    continue;
                }
                match fs::remove_dir(&directory) {
                    Ok(()) => {}
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty
                        ) => {}
                    Err(e) => {
                        errors.push(format!("rollback directory {}: {e}", directory.display()))
                    }
                }
            }
            return Err(errors.join("\n"));
        }
    };
    Ok((changes.into_iter().map(|c| c.file.clone()).collect(), value))
}
