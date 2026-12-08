//! Project-locked, crash-recoverable persistence for author sources and raw files.
//!
//! One transactional engine powers both overlay-validated text commits ([`commit`])
//! and disk-validated file/directory plans ([`apply`]), sharing a single cross-process
//! lock (`.og/source-edit.lock`) and write-ahead recovery journal
//! (`.og/source-transaction.json`).
//!
//! Each replacement writes a synced temporary file in the target's parent directory
//! and renames it into place (replacement semantics on Unix and Windows; never an
//! unlink-before-rename window). Original-byte backups live flat under
//! `.og/source-transaction-<txn_id>/` so target directories stay clean for `rmdir`
//! and downstream compilers (`tsrs`/`cook`).
//!
//! A synced intent and original-byte backups allow the next lock holder to roll
//! back an interrupted save. Recovery only replaces/removes files still containing
//! this transaction's bytes, never a third party's new bytes. Failed recovery leaves
//! the journal/backups and blocks further saves. Successful recovery also rejects
//! the incoming save so callers re-read and re-validate before retrying.

use super::generator::source::{Diagnostic, Location};
use super::source_path::{checked, editable, relative};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// A project-root-relative, canonical slash path, its original byte identity,
/// and the complete candidate source text. Only existing regular files change.
#[derive(Clone, Debug)]
pub struct FileEdit {
    pub file: String,
    pub digest: String,
    pub text: String,
}

/// Changed files only, sorted by project-relative path. Digests use exactly the
/// BLAKE3 byte identity returned by `generator::source::Source::digest`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedFile {
    pub file: String,
    pub digest: String,
}

/// One planned file creation, modification, deletion, or read-set guard.
#[derive(Clone, Debug)]
pub struct Change {
    pub file: String,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}

/// An ordered set of planned file changes and owned directories to prune on apply.
#[derive(Default, Debug)]
pub struct Plan {
    changes: BTreeMap<String, Change>,
    directories: BTreeSet<String>,
}

impl Plan {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn planned_files(&self) -> Vec<String> {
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

/// Structured failure from [`apply`], separating transaction/IO/recovery
/// diagnostics from the caller's `finish` error without mutable side channels.
#[derive(Debug)]
pub enum ApplyError<E> {
    Transaction(Vec<Diagnostic>),
    Finish(E),
    Rollback {
        finish: E,
        rollback: Vec<Diagnostic>,
    },
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transaction(diags) => {
                for (i, d) in diags.iter().enumerate() {
                    if i > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{d}")?;
                }
                Ok(())
            }
            Self::Finish(err) => write!(f, "{err}"),
            Self::Rollback { finish, rollback } => {
                write!(f, "{finish}")?;
                for d in rollback {
                    write!(f, "\n{d}")?;
                }
                Ok(())
            }
        }
    }
}

pub fn editable_path(root: &Path, file: &str) -> Result<PathBuf, String> {
    editable(root, file).map_err(|e| e.to_string())
}

pub fn read(root: &Path, file: &str) -> Result<Option<Vec<u8>>, String> {
    let path = editable_path(root, file)?;
    match fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{file}: {e}")),
    }
}

pub fn put(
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

pub fn text(plan: &Plan, root: &Path, file: &str) -> Result<String, String> {
    let bytes = match plan.get(file) {
        Some(c) => c.after.clone(),
        None => read(root, file)?,
    }
    .ok_or_else(|| format!("{file}: missing source"))?;
    String::from_utf8(bytes).map_err(|e| format!("{file}: {e}"))
}

/// Snapshot only this explicitly owned tree, without following symlinks or
/// accepting generated/hidden paths. Later additions are not in the read set
/// and survive: directory cleanup uses `rmdir`, never a recursive delete.
pub fn remove_tree(plan: &mut Plan, root: &Path, directory: &str) -> Result<Vec<String>, String> {
    let path = editable_path(root, directory)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => return Err(format!("{directory}: owned root must be a real directory")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{directory}: {e}")),
    }
    let mut directories = vec![directory.to_owned()];
    let mut files = Vec::new();
    while let Some(directory) = directories.pop() {
        let path = editable_path(root, &directory)?;
        plan.directories.insert(directory.clone());
        for entry in fs::read_dir(&path).map_err(|e| format!("{directory}: {e}"))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let name = name.to_str().ok_or("owned source paths must be UTF-8")?;
            let file = format!("{directory}/{name}");
            let path = editable_path(root, &file)?;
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

const JOURNAL: &str = "source-transaction.json";
const PENDING: &str = "source-transaction.pending";
const BACKUP_PREFIX: &str = "source-transaction-";
const TEMP_PREFIX: &str = ".og-source-edit-";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    txn_id: String,
    files: Vec<FileOp>,
    #[serde(default)]
    created_dirs: Vec<String>,
    #[serde(default)]
    removed_dirs: Vec<DirRecord>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileOp {
    file: String,
    old_digest: Option<String>,
    new_digest: Option<String>,
    backup: Option<String>,
    #[serde(default)]
    mode: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DirRecord {
    dir: String,
    #[serde(default)]
    mode: Option<u32>,
}

fn diagnostic(code: &'static str, file: &str, message: impl ToString) -> Diagnostic {
    Diagnostic {
        code,
        file: file.into(),
        path: String::new(),
        location: Location {
            start: 0,
            end: 0,
            line: 1,
            column: 1,
        },
        message: message.to_string(),
    }
}

fn io_error(file: &str, error: impl ToString) -> Vec<Diagnostic> {
    vec![diagnostic("source-io", file, error)]
}

fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn safe_path(root: &Path, file: &str) -> io::Result<PathBuf> {
    let mut path = root.to_path_buf();
    for component in relative(file)?.components() {
        path.push(component);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(io::Error::other(
                    "symlink sources and parent directories are not writable",
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(path)
}

fn read_existing(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.file_type().is_symlink() => {
            Err(io::Error::other("refusing to read or replace a symlink"))
        }
        Ok(m) if !m.is_file() => Err(io::Error::other("source is not a regular file")),
        Ok(_) => fs::read(path).map(Some),
        Err(e) => Err(e),
    }
}

fn canonical_identity(root: &Path, target: &Path) -> io::Result<PathBuf> {
    let mut existing = target.to_path_buf();
    let mut tail = Vec::new();
    loop {
        match existing.canonicalize() {
            Ok(mut canon) => {
                for part in tail.into_iter().rev() {
                    canon.push(part);
                }
                #[cfg(windows)]
                let canon = PathBuf::from(canon.as_os_str().to_string_lossy().to_lowercase());
                return Ok(canon);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound && existing != root => {
                let Some(name) = existing.file_name() else {
                    return Err(e);
                };
                tail.push(name.to_os_string());
                if !existing.pop() {
                    return Err(e);
                }
            }
            Err(e) => return Err(e),
        }
    }
}

fn permissions_mode(meta: &fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

fn mode_to_permissions(mode: Option<u32>) -> Option<fs::Permissions> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        mode.map(fs::Permissions::from_mode)
    }
    #[cfg(not(unix))]
    {
        let _ = mode;
        None
    }
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8], permissions: Option<fs::Permissions>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    file.sync_all()
}

fn lock(root: &Path) -> io::Result<File> {
    let dir = root.join(".og");
    match fs::create_dir(&dir) {
        Ok(()) => sync_directory(root)?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    if !fs::symlink_metadata(&dir)?.is_dir() {
        return Err(io::Error::other(".og must be a directory, not a symlink"));
    }
    let path = dir.join("source-edit.lock");
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
        return Err(io::Error::other("source-edit.lock must be a regular file"));
    }
    // Persistent inode: deleting the lock file would let another process lock a
    // different inode. Separate opens serialize threads as well as processes.
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

fn valid_txn_id(txn_id: &str) -> bool {
    !txn_id.is_empty()
        && txn_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_backup_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b'_')
}

fn backup_dir_path(root: &Path, txn_id: &str) -> io::Result<PathBuf> {
    if !valid_txn_id(txn_id) {
        return Err(io::Error::other("invalid transaction id in journal"));
    }
    let path = root.join(".og").join(format!("{BACKUP_PREFIX}{txn_id}"));
    if let Ok(meta) = fs::symlink_metadata(&path)
        && (meta.file_type().is_symlink() || !meta.is_dir())
    {
        return Err(io::Error::other(
            "transaction backup path is not a regular directory",
        ));
    }
    Ok(path)
}

fn temp_file_path(parent: &Path, txn_id: &str, idx: usize, suffix: &str) -> PathBuf {
    parent.join(format!("{TEMP_PREFIX}{txn_id}-{idx}.{suffix}"))
}

fn journal(root: &Path, intent: &Intent) -> io::Result<()> {
    let dir = root.join(".og");
    let pending = dir.join(PENDING);
    match fs::remove_file(&pending) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    write_new(&pending, &serde_json::to_vec(intent)?, None)?;
    fs::rename(&pending, dir.join(JOURNAL))?;
    sync_directory(&dir)
}

fn cleanup(root: &Path, intent: &Intent) {
    for (idx, op) in intent.files.iter().enumerate() {
        if let Ok(target) = safe_path(root, &op.file)
            && let Some(parent) = target.parent()
        {
            let _ = fs::remove_file(temp_file_path(parent, &intent.txn_id, idx, "tmp"));
            let _ = fs::remove_file(temp_file_path(parent, &intent.txn_id, idx, "restore"));
        }
    }
    if let Ok(dir) = backup_dir_path(root, &intent.txn_id) {
        for op in &intent.files {
            if let Some(backup) = &op.backup
                && valid_backup_name(backup)
            {
                let _ = fs::remove_file(dir.join(backup));
            }
        }
        let _ = fs::remove_dir(&dir);
    }
}

fn clear_journal(root: &Path) -> io::Result<()> {
    match fs::remove_file(root.join(".og").join(JOURNAL)) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    sync_directory(&root.join(".og"))
}

fn rollback(root: &Path, intent: &Intent) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    if !valid_txn_id(&intent.txn_id) {
        return vec![diagnostic(
            "source-recovery-failed",
            "",
            "invalid transaction id in journal",
        )];
    }

    // 1. Restore removed directories shallowest-first (removed_dirs is deepest-first).
    for record in intent.removed_dirs.iter().rev() {
        let restore_dir = || -> io::Result<()> {
            let path = safe_path(root, &record.dir)?;
            match fs::create_dir(&path) {
                Ok(()) => {
                    if let Some(perms) = mode_to_permissions(record.mode) {
                        fs::set_permissions(&path, perms)?;
                    }
                    if let Some(parent) = path.parent() {
                        sync_directory(parent)?;
                    }
                    Ok(())
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let meta = fs::symlink_metadata(&path)?;
                    if meta.is_dir() && !meta.file_type().is_symlink() {
                        Ok(())
                    } else {
                        Err(io::Error::other(
                            "removed directory path is no longer a directory",
                        ))
                    }
                }
                Err(e) => Err(e),
            }
        };
        if let Err(error) = restore_dir() {
            errors.push(diagnostic("source-recovery-failed", &record.dir, error));
        }
    }

    // 2. Restore files in reverse order, never overwriting third-party edits.
    for (idx, op) in intent.files.iter().enumerate().rev() {
        let restore = || -> io::Result<()> {
            let target = safe_path(root, &op.file)?;
            let parent = target
                .parent()
                .ok_or_else(|| io::Error::other("source has no parent"))?;
            let current = read_existing(&target)?;
            let current_digest = current.as_deref().map(digest);
            if current_digest == op.old_digest {
                if parent.is_dir() {
                    sync_directory(parent)?;
                }
                return Ok(());
            }
            if current_digest != op.new_digest {
                return Err(io::Error::other(
                    "source changed outside the transaction; preserved external edit",
                ));
            }
            match &op.old_digest {
                None => {
                    match fs::remove_file(&target) {
                        Ok(()) => {}
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                        Err(e) => return Err(e),
                    }
                    sync_directory(parent)?;
                    #[cfg(test)]
                    checkpoint("restored", &target)?;
                    Ok(())
                }
                Some(expected_old) => {
                    let backup_name = op
                        .backup
                        .as_deref()
                        .filter(|n| valid_backup_name(n))
                        .ok_or_else(|| io::Error::other("missing original-byte backup"))?;
                    let backup = backup_dir_path(root, &intent.txn_id)?.join(backup_name);
                    let backup_meta = fs::symlink_metadata(&backup)?;
                    if backup_meta.file_type().is_symlink() || !backup_meta.is_file() {
                        return Err(io::Error::other("original-byte backup is invalid"));
                    }
                    let original = fs::read(&backup)?;
                    if digest(&original) != *expected_old {
                        return Err(io::Error::other("original-byte backup digest mismatch"));
                    }
                    // Ensure parent exists if a directory was removed before crash.
                    let mut dir = root.to_path_buf();
                    for part in parent.strip_prefix(root).map_err(io::Error::other)? {
                        dir.push(part);
                        match fs::create_dir(&dir) {
                            Ok(()) => {}
                            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                                let m = fs::symlink_metadata(&dir)?;
                                if !m.is_dir() || m.file_type().is_symlink() {
                                    return Err(io::Error::other(
                                        "source parent is not a real directory",
                                    ));
                                }
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    // Never consume the backup: a crash before the rollback rename's
                    // directory sync must still leave the original bytes recoverable.
                    let restore_tmp = temp_file_path(parent, &intent.txn_id, idx, "restore");
                    match fs::remove_file(&restore_tmp) {
                        Ok(()) => {}
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                        Err(e) => return Err(e),
                    }
                    let perms =
                        mode_to_permissions(op.mode).or_else(|| Some(backup_meta.permissions()));
                    write_new(&restore_tmp, &original, perms)?;
                    if read_existing(&target)?.as_deref().map(digest) != op.new_digest {
                        let _ = fs::remove_file(&restore_tmp);
                        return Err(io::Error::other(
                            "source changed during rollback; preserved external edit",
                        ));
                    }
                    fs::rename(&restore_tmp, &target)?;
                    sync_directory(parent)?;
                    #[cfg(test)]
                    checkpoint("restored", &target)?;
                    Ok(())
                }
            }
        };
        if let Err(error) = restore() {
            errors.push(diagnostic("source-recovery-failed", &op.file, error));
        }
    }

    // 3. Remove empty created directories deepest-first (created_dirs is shallowest-first).
    for dir in intent.created_dirs.iter().rev() {
        let remove_created = || -> io::Result<()> {
            let path = safe_path(root, dir)?;
            match fs::remove_dir(&path) {
                Ok(()) => {
                    if let Some(parent) = path.parent()
                        && parent.is_dir()
                    {
                        let _ = sync_directory(parent);
                    }
                    Ok(())
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                    ) =>
                {
                    Ok(())
                }
                Err(e) => Err(e),
            }
        };
        if let Err(error) = remove_created() {
            errors.push(diagnostic("source-recovery-failed", dir, error));
        }
    }

    if errors.is_empty() {
        if let Err(error) = clear_journal(root) {
            let _ = journal(root, intent);
            errors.push(diagnostic("source-recovery-failed", "", error));
        } else {
            cleanup(root, intent);
        }
    }
    errors
}

fn recover(root: &Path) -> Result<(), Vec<Diagnostic>> {
    let path = root.join(".og").join(JOURNAL);
    let bytes = match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Ok(m) if m.is_file() => fs::read(&path).map_err(|e| io_error("", e))?,
        Ok(_) => return Err(io_error("", "transaction journal is not a regular file")),
        Err(e) => return Err(io_error("", e)),
    };
    let intent: Intent = serde_json::from_slice(&bytes).map_err(|e| io_error("", e))?;
    let errors = rollback(root, &intent);
    if errors.is_empty() {
        Err(vec![diagnostic(
            "recovered-transaction",
            "",
            "interrupted save rolled back; re-read and validate sources before retrying",
        )])
    } else {
        Err(errors)
    }
}

struct PreparedEntry {
    file: String,
    target: PathBuf,
    before: Option<Vec<u8>>,
    before_digest: Option<String>,
    after: Option<Vec<u8>>,
    after_digest: Option<String>,
    mode: Option<u32>,
}

fn execute_transaction<T, E>(
    root: &Path,
    entries: &[PreparedEntry],
    directories: &BTreeSet<String>,
    finish: impl FnOnce(&Path) -> Result<T, E>,
) -> Result<(Vec<SavedFile>, T), ApplyError<E>> {
    let mut changed: Vec<&PreparedEntry> = entries.iter().filter(|e| e.before != e.after).collect();
    changed.sort_by(|a, b| a.file.cmp(&b.file));

    if changed.is_empty() && directories.is_empty() {
        return finish(root)
            .map(|val| (Vec::new(), val))
            .map_err(ApplyError::Finish);
    }

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (txn_id, backup_dir) = loop {
        let id = format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let dir = root.join(".og").join(format!("{BACKUP_PREFIX}{id}"));
        match fs::create_dir(&dir) {
            Ok(()) => break (id, dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(ApplyError::Transaction(io_error("", e))),
        }
    };

    // Determine directories that do not currently exist (shallowest-first) so
    // crash recovery knows which newly created parent folders belong to this txn.
    let mut created_dirs = Vec::new();
    let mut seen_created = BTreeSet::new();
    for entry in &changed {
        if entry.after.is_none() {
            continue;
        }
        let Some(parent) = entry.target.parent() else {
            continue;
        };
        let Ok(rel_parent) = parent.strip_prefix(root) else {
            continue;
        };
        let mut cur = root.to_path_buf();
        let mut rel_str = String::new();
        for part in rel_parent {
            let part_str = part.to_string_lossy();
            if !rel_str.is_empty() {
                rel_str.push('/');
            }
            rel_str.push_str(&part_str);
            cur.push(part);
            if matches!(
                fs::symlink_metadata(&cur),
                Err(e) if e.kind() == io::ErrorKind::NotFound
            ) && seen_created.insert(rel_str.clone())
            {
                created_dirs.push(rel_str.clone());
            }
        }
    }

    // Determine owned directories to remove (deepest-first), capturing modes.
    let mut dir_list: Vec<&String> = directories.iter().collect();
    dir_list.sort_by_key(|p| std::cmp::Reverse(p.split('/').count()));
    let mut removed_dirs = Vec::new();
    for dir in dir_list {
        let path = match editable(root, dir) {
            Ok(p) => p,
            Err(e) => {
                let _ = fs::remove_dir(&backup_dir);
                return Err(ApplyError::Transaction(io_error(dir, e)));
            }
        };
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => removed_dirs.push(DirRecord {
                dir: dir.clone(),
                mode: permissions_mode(&meta),
            }),
            Ok(_) => {
                let _ = fs::remove_dir(&backup_dir);
                return Err(ApplyError::Transaction(io_error(
                    dir,
                    "owned directory changed during transaction",
                )));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => {
                let _ = fs::remove_dir(&backup_dir);
                return Err(ApplyError::Transaction(io_error(dir, e)));
            }
        }
    }

    let mut intent = Intent {
        txn_id: txn_id.clone(),
        files: Vec::with_capacity(changed.len()),
        created_dirs,
        removed_dirs,
    };

    // Write durable original-byte backups into `.og/source-transaction-<txn_id>/`.
    let prepare = (|| -> Result<(), Vec<Diagnostic>> {
        for (idx, entry) in changed.iter().enumerate() {
            let backup_name = if let Some(original) = &entry.before {
                let name = format!("{idx}.old");
                write_new(
                    &backup_dir.join(&name),
                    original,
                    mode_to_permissions(entry.mode),
                )
                .map_err(|e| io_error(&entry.file, e))?;
                Some(name)
            } else {
                None
            };
            intent.files.push(FileOp {
                file: entry.file.clone(),
                old_digest: entry.before_digest.clone(),
                new_digest: entry.after_digest.clone(),
                backup: backup_name,
                mode: entry.mode,
            });
        }
        sync_directory(&backup_dir).map_err(|e| io_error("", e))?;
        sync_directory(&root.join(".og")).map_err(|e| io_error("", e))?;
        // Re-check whole read set before writing journal.
        for entry in entries {
            let current = read_existing(&entry.target).map_err(|e| io_error(&entry.file, e))?;
            if current.as_deref().map(digest) != entry.before_digest {
                return Err(vec![diagnostic(
                    "source-conflict",
                    &entry.file,
                    "source changed during validation/staging; save rejected",
                )]);
            }
        }
        Ok(())
    })();

    if let Err(errors) = prepare {
        cleanup(root, &intent);
        return Err(ApplyError::Transaction(errors));
    }

    // No project mutation until BOTH durable backups and the journal exist.
    if let Err(error) = journal(root, &intent) {
        let mut errors = io_error("", error);
        if root.join(".og").join(JOURNAL).exists() {
            errors.extend(rollback(root, &intent));
        } else {
            cleanup(root, &intent);
        }
        return Err(ApplyError::Transaction(errors));
    }

    let mutate = (|| -> Result<(), Vec<Diagnostic>> {
        #[cfg(test)]
        checkpoint("journal", root).map_err(|e| io_error("", e))?;
        // Re-check whole read set once more after journal IO.
        for entry in entries {
            let current = read_existing(&entry.target).map_err(|e| io_error(&entry.file, e))?;
            if current.as_deref().map(digest) != entry.before_digest {
                return Err(vec![diagnostic(
                    "source-conflict",
                    &entry.file,
                    "source changed before commit",
                )]);
            }
        }
        // Create missing parent directories (shallowest-first).
        let mut actually_created = Vec::new();
        for dir in &intent.created_dirs {
            let path = safe_path(root, dir).map_err(|e| io_error(dir, e))?;
            match fs::create_dir(&path) {
                Ok(()) => {
                    actually_created.push(dir.clone());
                    if let Some(parent) = path.parent() {
                        sync_directory(parent).map_err(|e| io_error(dir, e))?;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let meta = fs::symlink_metadata(&path).map_err(|e| io_error(dir, e))?;
                    if !meta.is_dir() || meta.file_type().is_symlink() {
                        return Err(io_error(dir, "source parent must be a real directory"));
                    }
                }
                Err(e) => return Err(io_error(dir, e)),
            }
        }
        if actually_created.len() != intent.created_dirs.len() {
            intent.created_dirs = actually_created;
            let _ = journal(root, &intent);
        }

        // Apply each file create/modify/delete atomically.
        for (idx, (entry, op)) in changed.iter().zip(&intent.files).enumerate() {
            #[cfg(test)]
            checkpoint("replace", &entry.target).map_err(|e| io_error(&entry.file, e))?;
            let current = read_existing(&entry.target).map_err(|e| io_error(&entry.file, e))?;
            if current.as_deref().map(digest) != op.old_digest {
                return Err(vec![diagnostic(
                    "source-conflict",
                    &entry.file,
                    "source changed during commit",
                )]);
            }
            let parent = entry
                .target
                .parent()
                .ok_or_else(|| io_error(&entry.file, "source has no parent"))?;
            if let Some(bytes) = &entry.after {
                let tmp = temp_file_path(parent, &intent.txn_id, idx, "tmp");
                let _ = fs::remove_file(&tmp);
                write_new(&tmp, bytes, mode_to_permissions(op.mode))
                    .and_then(|()| fs::rename(&tmp, &entry.target))
                    .and_then(|()| sync_directory(parent))
                    .map_err(|e| {
                        let _ = fs::remove_file(&tmp);
                        io_error(&entry.file, e)
                    })?;
            } else {
                match fs::remove_file(&entry.target) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(io_error(&entry.file, e)),
                }
                sync_directory(parent).map_err(|e| io_error(&entry.file, e))?;
            }
            #[cfg(test)]
            checkpoint("replaced", &entry.target).map_err(|e| io_error(&entry.file, e))?;
        }

        // Prune empty removed directories deepest-first.
        for record in &intent.removed_dirs {
            let path = safe_path(root, &record.dir).map_err(|e| io_error(&record.dir, e))?;
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {}
                Ok(_) => {
                    return Err(io_error(
                        &record.dir,
                        "owned directory changed during transaction",
                    ));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(io_error(&record.dir, e)),
            }
            match fs::remove_dir(&path) {
                Ok(()) => {
                    if let Some(parent) = path.parent() {
                        sync_directory(parent).map_err(|e| io_error(&record.dir, e))?;
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                    ) => {}
                Err(e) => return Err(io_error(&record.dir, e)),
            }
        }
        Ok(())
    })();

    if let Err(mut errors) = mutate {
        if !root.join(".og").join(JOURNAL).exists()
            && let Err(error) = journal(root, &intent)
        {
            errors.push(diagnostic("source-recovery-failed", "", error));
        }
        errors.extend(rollback(root, &intent));
        return Err(ApplyError::Transaction(errors));
    }

    match finish(root) {
        Ok(value) => {
            if let Err(error) = clear_journal(root) {
                let mut errors = io_error("", error);
                if !root.join(".og").join(JOURNAL).exists()
                    && let Err(jerr) = journal(root, &intent)
                {
                    errors.push(diagnostic("source-recovery-failed", "", jerr));
                }
                errors.extend(rollback(root, &intent));
                return Err(ApplyError::Transaction(errors));
            }
            let saved = intent
                .files
                .iter()
                .map(|op| SavedFile {
                    file: op.file.clone(),
                    digest: op.new_digest.clone().unwrap_or_default(),
                })
                .collect();
            cleanup(root, &intent);
            Ok((saved, value))
        }
        Err(finish_err) => {
            let rb_errors = rollback(root, &intent);
            if rb_errors.is_empty() {
                Err(ApplyError::Finish(finish_err))
            } else {
                Err(ApplyError::Rollback {
                    finish: finish_err,
                    rollback: rb_errors,
                })
            }
        }
    }
}

/// Apply a planned set of creations, modifications, deletions, and directory
/// prunings under the cross-process project lock and crash-recovery journal.
/// If `finish` returns `Err(e)`, all mutations are rolled back conditionally
/// (never overwriting external edits).
pub fn apply<T, E>(
    root: &Path,
    plan: &Plan,
    finish: impl FnOnce(&Path) -> Result<T, E>,
) -> Result<(Vec<String>, T), ApplyError<E>> {
    let root = root
        .canonicalize()
        .map_err(|e| ApplyError::Transaction(io_error("", e)))?;
    let _lock = lock(&root).map_err(|e| ApplyError::Transaction(io_error("", e)))?;
    recover(&root).map_err(ApplyError::Transaction)?;

    let mut identities = BTreeSet::new();
    let mut entries = Vec::with_capacity(plan.len());
    for change in plan.values() {
        let target = editable(&root, &change.file)
            .map_err(|e| ApplyError::Transaction(io_error(&change.file, e)))?;
        let identity = canonical_identity(&root, &target)
            .map_err(|e| ApplyError::Transaction(io_error(&change.file, e)))?;
        if !identities.insert(identity) {
            return Err(ApplyError::Transaction(vec![diagnostic(
                "duplicate-source",
                &change.file,
                "a transaction may edit a source only once",
            )]));
        }
        let current = read_existing(&target)
            .map_err(|e| ApplyError::Transaction(io_error(&change.file, e)))?;
        if current != change.before {
            return Err(ApplyError::Transaction(vec![diagnostic(
                "source-conflict",
                &change.file,
                "source changed while preparing the operation",
            )]));
        }
        let mode = match fs::metadata(&target) {
            Ok(meta) => {
                if change.before != change.after && meta.permissions().readonly() {
                    return Err(ApplyError::Transaction(io_error(
                        &change.file,
                        "read-only source",
                    )));
                }
                permissions_mode(&meta)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(ApplyError::Transaction(io_error(&change.file, e))),
        };
        entries.push(PreparedEntry {
            file: change.file.clone(),
            target,
            before_digest: change.before.as_deref().map(digest),
            after_digest: change.after.as_deref().map(digest),
            before: change.before.clone(),
            after: change.after.clone(),
            mode,
        });
    }

    let (saved, val) = execute_transaction(&root, &entries, &plan.directories, finish)?;
    Ok((saved.into_iter().map(|s| s.file).collect(), val))
}

/// Validate and save a batch under one cross-process project lock. All inputs
/// and validator candidates are path-sorted; unchanged files are not rewritten.
/// Rejections carry no saved files. IO failures attempt conditional rollback;
/// `source-recovery-failed` means retained journal/backups need recovery on the
/// next call (and possibly manual resolution of external edits or IO failures).
///
/// `validate` must not write files or recursively call `commit` for this project.
/// It sees all proposed files, including no-ops, and must check them as an overlay
/// over the remaining project. All source digests are checked again afterwards,
/// after staging and immediately before the first source replacement.
pub fn commit(
    root: &Path,
    edits: &[FileEdit],
    validate: impl FnOnce(&[FileEdit]) -> Result<(), Vec<Diagnostic>>,
) -> Result<Vec<SavedFile>, Vec<Diagnostic>> {
    let root = root.canonicalize().map_err(|e| io_error("", e))?;
    let _lock = lock(&root).map_err(|e| io_error("", e))?;
    recover(&root)?;

    let mut edits = edits.to_vec();
    edits.sort_by(|a, b| a.file.cmp(&b.file));
    let mut identities = BTreeSet::new();
    let mut entries = Vec::with_capacity(edits.len());
    for edit in &edits {
        let target = checked(&root, &edit.file).map_err(|e| io_error(&edit.file, e))?;
        let identity = target.canonicalize().map_err(|e| io_error(&edit.file, e))?;
        #[cfg(windows)]
        let identity = PathBuf::from(identity.as_os_str().to_string_lossy().to_lowercase());
        if !identities.insert(identity) {
            return Err(vec![diagnostic(
                "duplicate-source",
                &edit.file,
                "a transaction may edit a source only once",
            )]);
        }
        let bytes = read_existing(&target)
            .map_err(|e| io_error(&edit.file, e))?
            .ok_or_else(|| io_error(&edit.file, "source does not exist"))?;
        if digest(&bytes) != edit.digest {
            return Err(vec![diagnostic(
                "source-conflict",
                &edit.file,
                "source bytes changed; re-read and evaluate before saving",
            )]);
        }
        let meta = fs::metadata(&target).map_err(|e| io_error(&edit.file, e))?;
        let after_bytes = edit.text.as_bytes().to_vec();
        if after_bytes != bytes && meta.permissions().readonly() {
            return Err(io_error(&edit.file, "source is read-only"));
        }
        entries.push(PreparedEntry {
            file: edit.file.clone(),
            target,
            before_digest: Some(edit.digest.clone()),
            after_digest: Some(digest(&after_bytes)),
            before: Some(bytes),
            after: Some(after_bytes),
            mode: permissions_mode(&meta),
        });
    }

    if let Err(errors) = validate(&edits) {
        return Err(if errors.is_empty() {
            vec![diagnostic(
                "source-validation",
                "",
                "candidate source validation rejected the save",
            )]
        } else {
            errors
        });
    }

    let empty_dirs = BTreeSet::new();
    match execute_transaction(&root, &entries, &empty_dirs, |_| Ok::<(), ()>(())) {
        Ok((saved, ())) => Ok(saved),
        Err(ApplyError::Transaction(errors)) => Err(errors),
        Err(ApplyError::Finish(()) | ApplyError::Rollback { .. }) => unreachable!(),
    }
}

#[cfg(test)]
type Checkpoint = Box<dyn FnMut(&str, &Path) -> io::Result<()>>;
#[cfg(test)]
thread_local! {
    static CHECKPOINT: std::cell::RefCell<Option<Checkpoint>> = const { std::cell::RefCell::new(None) };
}
#[cfg(test)]
fn checkpoint(phase: &str, path: &Path) -> io::Result<()> {
    CHECKPOINT.with_borrow_mut(|hook| match hook {
        Some(hook) => hook(phase, path),
        None => Ok(()),
    })
}

#[cfg(test)]
#[path = "source_transaction_tests.rs"]
mod tests;
