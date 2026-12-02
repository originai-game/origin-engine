//! The committed test assets (`crates/og-tests/assets`, pinned in
//! `og-assets.json`): read from disk natively, compiled in for the browser.

use std::path::PathBuf;

/// The directory of the committed test assets (`crates/og-tests/assets`),
/// or `OG_TEST_ASSETS` (the sandbox capture runs the binary elsewhere).
pub fn assets_dir() -> PathBuf {
    match std::env::var_os("OG_TEST_ASSETS") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"),
    }
}

/// The bytes of the test asset `rel` (a path under [`assets_dir`]). In the
/// browser (og-tests-web) there is no file system: the assets the scenes
/// read are compiled in.
#[cfg(not(target_arch = "wasm32"))]
pub fn asset(rel: &str) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    let path = assets_dir().join(rel);
    std::fs::read(&path)
        .map(Into::into)
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(target_arch = "wasm32")]
pub fn asset(rel: &str) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    let bytes: &'static [u8] = include!(concat!(env!("OUT_DIR"), "/scene_assets.rs"));
    Ok(bytes.into())
}
