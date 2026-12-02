//! The committed test assets (`crates/og-tests/assets`, pinned in
//! `og-assets.json`): read from disk natively, compiled in for the browser;
//! and a scratch project cooked as a game's is ([`cook`], native only).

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

/// Cooks a scratch project `name` (in the temp directory, made afresh):
/// its skeleton (`og-project.json` pinning this engine, `project.ts`, an
/// empty entry) and `files` (paths under its root with their bytes), as a
/// game's project cooks. Returns its root, the bundle in `cooked/`.
#[cfg(not(target_arch = "wasm32"))]
pub fn cook(
    name: &str,
    files: impl IntoIterator<Item = (String, Vec<u8>)>,
) -> Result<PathBuf, String> {
    let root = std::env::temp_dir().join(format!("og-tests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let skeleton = [
        (
            "og-project.json".to_string(),
            concat!(r#"{"engine":""#, env!("CARGO_PKG_VERSION"), r#""}"#).into(),
        ),
        (
            "project.ts".to_string(),
            format!("import {{defineProject}} from '@origingame/engine/author';export default defineProject({{name:'{name}',id:'{name}',entry:'src/main.ts'}});").into_bytes(),
        ),
        ("src/main.ts".to_string(), b"export default {};".to_vec()),
    ];
    for (file, bytes) in skeleton.into_iter().chain(files) {
        let path = root.join(&file);
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| format!("{file}: {e}"))?;
    }
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default())
        .map_err(|e| format!("cook: {e}"))?;
    if !report.ok() {
        return Err(format!("cook: {:?}", report.errors()));
    }
    Ok(root)
}
