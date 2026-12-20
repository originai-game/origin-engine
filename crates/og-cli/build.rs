//! Ship the reusable subset of the showcase manifests, never their binaries.
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, path::Path};

fn reusable(path: &str) -> bool {
    let Some((stem, ext)) = path
        .strip_prefix("assets/")
        .and_then(|p| p.rsplit_once('.'))
    else {
        return false;
    };
    stem.split('/').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    }) && matches!(
        ext.to_ascii_lowercase().as_str(),
        "glb"
            | "png"
            | "gif"
            | "jpg"
            | "webp"
            | "mp3"
            | "wav"
            | "ogg"
            | "hdr"
            | "exr"
            | "ttf"
            | "otf"
    )
}

fn main() {
    let root = Path::new("../../showcase");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut dirs: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    let mut files = Vec::new();
    let mut seen = BTreeSet::new();
    for dir in dirs {
        let manifest = dir.join("og-assets.json");
        if !manifest.is_file() {
            continue;
        }
        let game = dir.file_name().unwrap().to_str().unwrap();
        let data: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        for pin in data["files"].as_array().unwrap() {
            let path = pin["path"].as_str().unwrap();
            if pin["visibility"] != "public"
                || !matches!(
                    pin["licence"].as_str(),
                    Some("CC0-1.0" | "Quaternius, CC0 1.0 Universal")
                )
                || pin["source"].as_str().is_none_or(|s| s.trim().is_empty())
                || !reusable(path)
            {
                continue;
            }
            let sha = pin["sha256"].as_str().unwrap();
            let size = pin["size"].as_u64().unwrap();
            assert!(
                size > 0
                    && sha.len() == 64
                    && sha
                        .bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                "invalid pin: {game}/{path}"
            );
            if size <= 32 * 1024 * 1024 && seen.insert(sha.to_owned()) {
                files.push(json!({"path": format!("showcase/{game}/{path}"), "sha256": sha, "size": size, "licence": pin["licence"], "source": pin["source"]}));
            }
        }
    }
    assert!(!files.is_empty(), "missing showcase asset manifests");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("library.json"),
        serde_json::to_vec(&files).unwrap(),
    )
    .unwrap();
}
