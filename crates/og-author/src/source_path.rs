//! Canonical source identities shared by author discovery and persistence.
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

// Reject aliases rather than normalizing them: caller identities and results
// must name one stable project path, independently of the host OS.
pub fn relative(file: &str) -> io::Result<&Path> {
    let path = Path::new(file);
    if file.is_empty()
        || file.contains(['\\', ':', '\0'])
        || file
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == ".." || s.ends_with(['.', ' ']))
        || !path.components().all(|c| matches!(c, Component::Normal(_)))
        || file
            .split('/')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case(".og"))
    {
        return Err(io::Error::other(
            "expected a canonical project-relative source path outside .og",
        ));
    }
    Ok(path)
}

pub fn checked(root: &Path, file: &str) -> io::Result<PathBuf> {
    let mut path = root.to_path_buf();
    for component in relative(file)?.components() {
        path.push(component);
        if fs::symlink_metadata(&path)?.file_type().is_symlink() {
            return Err(io::Error::other(
                "symlink sources and parent directories are not writable",
            ));
        }
    }
    Ok(path)
}

/// Validates a project-relative editable path, rejecting hidden segments,
/// control characters, generated/install roots, and symlinks while allowing
/// uncreated tail components for new files and directories.
pub fn editable(root: &Path, file: &str) -> io::Result<PathBuf> {
    if file.is_empty()
        || file.contains(['\\', ':', '\0'])
        || file.chars().any(char::is_control)
        || file
            .split('/')
            .any(|s| s.is_empty() || s.starts_with('.') || s.ends_with(['.', ' ']))
    {
        return Err(io::Error::other(
            "use a canonical project-relative path with no hidden segments or traversal",
        ));
    }
    let mut path = root.to_path_buf();
    for part in file.split('/') {
        if matches!(
            part.to_ascii_lowercase().as_str(),
            "node_modules" | "cooked" | "og-out" | "dist" | "target"
        ) {
            return Err(io::Error::other(
                "cannot edit an install or generated output",
            ));
        }
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(io::Error::other(format!(
                    "{}: refusing a symlink",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(path)
}
