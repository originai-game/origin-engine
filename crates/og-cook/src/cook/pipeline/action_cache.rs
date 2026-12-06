//! Shared action cache keyed explicitly by [`ActionKey`] (`Content`, `InputSet`, `Never`).
//! Eliminates `Action::Project` so cross-project and unrelated edits reuse cached blobs.

use super::{ActionKey, CookError, CookOptions, Planned, cache, format};
use og_blob::Blob;
use std::path::Path;

pub(crate) fn run(
    directory: Option<&Path>,
    p: &Planned,
    _options: &CookOptions,
    _project_key: Option<&str>,
    cook: impl FnOnce() -> Result<(Vec<u8>, Vec<String>), CookError>,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let key_opt = p.work.as_ref().map(|j| j.action());
    let texture = key_opt.as_ref().is_some_and(ActionKey::is_texture);
    let action = key_opt
        .as_ref()
        .and_then(|k| entry(directory, k, p.ty, p.stamp));
    if let Some((bytes, mut notes)) = action.as_ref().and_then(|a| hit(a, p.ty, p.stamp)) {
        notes.push(format!(
            "{}: shared {} cache hit",
            p.id,
            if texture { "texture" } else { "cook" }
        ));
        return Ok((bytes, notes));
    }
    let result = cook()?;
    if let Some((store, key)) = action {
        let _ = store.put_action(&key, &result.0, &result.1);
    }
    Ok(result)
}

/// Looks up a previously cached output for an explicit [`ActionKey`] before cooking
/// (e.g., reading a model's derived LOD texture IDs during planning).
pub(crate) fn lookup(
    directory: Option<&Path>,
    action_key: &ActionKey,
    ty: &'static str,
    stamp: u64,
) -> Option<Vec<u8>> {
    let action = entry(directory, action_key, ty, stamp)?;
    hit(&action, ty, stamp).map(|(bytes, _)| bytes)
}

fn entry(
    directory: Option<&Path>,
    key: &ActionKey,
    ty: &'static str,
    stamp: u64,
) -> Option<(cache::Store, String)> {
    let dir = directory?;
    let digest = match key {
        ActionKey::Never => return None,
        ActionKey::Content { blake3, .. } => *blake3,
        ActionKey::InputSet { entries, .. } => {
            let mut sorted = entries.clone();
            sorted.sort_unstable();
            let mut h = blake3::Hasher::new();
            h.update(&(sorted.len() as u64).to_le_bytes());
            for (role_hash, content_hash) in &sorted {
                h.update(&role_hash.to_le_bytes());
                h.update(content_hash);
            }
            *h.finalize().as_bytes()
        }
    };
    let layout = format!("{:?}", format::expected_header(ty));
    Some((
        cache::Store::new(dir.to_owned()),
        cache::key(
            &[],
            "output-3",
            &[
                &digest,
                ty.as_bytes(),
                layout.as_bytes(),
                &stamp.to_le_bytes(),
            ],
        ),
    ))
}

/// A stored result whose blob is still of the expected type, schema, and stamp.
fn hit(
    (store, key): &(cache::Store, String),
    ty: &'static str,
    stamp: u64,
) -> Option<(Vec<u8>, Vec<String>)> {
    store.action(key).filter(|(bytes, _)| {
        Blob::parse(bytes, "cached output").is_ok_and(|blob| {
            let h = blob.header();
            format::expected_header(ty) == Some(h.type_hash) && h.cook_stamp == stamp
        })
    })
}
