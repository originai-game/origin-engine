//! Origin Engine authoring layer (`og-author`): project configuration, source
//! index, checked TypeScript content schemas (`source_schemas`), records,
//! transactions, disposable BLAKE3 action cache, and isolated QuickJS/Oxc
//! virtual asset generators.

pub mod cache;
pub mod file_types;
pub mod generator;
pub mod provided;
pub mod schemas;
pub mod source_content;
pub mod source_index;
pub mod source_metadata;
pub mod source_path;
pub mod source_project;
pub mod source_records;
pub mod source_schemas;
pub mod source_server;
pub mod source_transaction;
pub mod source_types;

pub use schemas::engine_schemas;

#[cfg(test)]
#[path = "../../../tests/temp.rs"]
pub(crate) mod test_dir;

/// A cooked or metadata file's Subresource Integrity digest, `sha384-<base64>`.
pub fn integrity(bytes: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA384, bytes);
    format!("sha384-{}", og_core::base64::encode(digest.as_ref()))
}
