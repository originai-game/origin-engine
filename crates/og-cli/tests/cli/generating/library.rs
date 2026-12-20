use super::*;
use std::fs;

#[test]
fn library_only_installs_listed_and_verified_bytes_without_a_project() {
    let root = TempDir::new("og-library");
    let cache = root.join("cache");
    let mirror = root.join("mirror");
    let run = |args: &[&str]| {
        og().current_dir(&root)
            .arg("library")
            .args(args)
            .arg("--json")
            .env("ORIGIN_ENGINE_CACHE", &cache)
            .env("OG_ASSETS_MODE", "offline")
            .env("OG_ASSETS_MIRROR", &mirror)
            .output()
            .unwrap()
    };
    let all = terminal_json(&run(&["list"]));
    let files = all["files"].as_array().unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for f in files {
        assert!(seen.insert(f["sha256"].as_str().unwrap()));
        assert!(!f["source"].as_str().unwrap().trim().is_empty());
        assert!(matches!(
            f["licence"].as_str(),
            Some("CC0-1.0" | "Quaternius, CC0 1.0 Universal")
        ));
        assert!((1..=32 * 1024 * 1024).contains(&f["size"].as_u64().unwrap()));
    }
    let file = files.iter().min_by_key(|f| f["size"].as_u64()).unwrap();
    let sha = file["sha256"].as_str().unwrap();
    assert_eq!(
        terminal_json(&run(&["list", sha]))["files"],
        serde_json::json!([file])
    );
    let rel = Path::new("sha256").join(&sha[..2]).join(sha);
    let source = mirror.join(&rel);
    let target = cache.join("blobs").join(&rel);
    let get = || run(&["get", sha]);
    assert!(!run(&["get", "../not-listed"]).status.success());
    assert!(!get().status.success());
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    let bytes = fs::read(repo().join(file["path"].as_str().unwrap())).unwrap();
    let mut damaged = bytes.clone();
    damaged[0] ^= 1;
    fs::write(&source, &damaged).unwrap();
    assert!(!get().status.success());
    assert!(!target.exists());
    fs::write(&source, &bytes).unwrap();
    let result = terminal_json(&get());
    assert_eq!(result["cachePath"], target.to_str().unwrap());
    assert_eq!(&result["file"], file);
    assert_eq!(fs::read(&target).unwrap(), bytes);
    fs::remove_file(source).unwrap();
    assert!(get().status.success());
    fs::write(&target, damaged).unwrap();
    assert!(!get().status.success());
}
