//! Model and motion files that are not glTF, each written as a glTF binary
//! in memory before anything else reads it: the cook, `og inspect model` and
//! the model tools then know one format, and playing a clip never depends on
//! where it came from.

use std::path::Path;

/// The extensions [`to_glb`] reads.
pub const EXTENSIONS: &[&str] = &["fbx"];

/// A file written as a glTF binary.
pub struct Converted {
    pub glb: Vec<u8>,
    /// Files read beside the source that the glb does not name (the sources
    /// of packed images): (path relative to the source's folder, bytes),
    /// part of its hash and consumed with it.
    pub read: Vec<(String, Vec<u8>)>,
    /// What the import dropped or changed.
    pub notes: Vec<String>,
}

pub(crate) type Read<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// `bytes` as a glTF binary when `path` is one of [`EXTENSIONS`]. `read`
/// answers a file it names, by its path relative to `path`'s folder.
pub fn to_glb(bytes: &[u8], path: &Path, read: &Read<'_>) -> Result<Option<Converted>, String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "fbx" => super::fbx::to_glb(bytes, path, read).map(Some),
        _ => Ok(None),
    }
}
