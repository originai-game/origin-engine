use super::*;

/// A pack's checked declarations install outside assets, conflict atomically,
/// and are usable by the ordinary cook and native sheet loader.
#[test]
fn vfx_pack_installs_checked_pixel_effects_and_cooks() {
    use og_anim::cooked::BundleAnim;
    let dir = TempDir::new("og-pixel-pack");
    let write = |file: &str, text: &str| {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("src/main.ts", "");
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'effects',id:'effects',entry:'src/main.ts'});",
    );
    write(
        "pack/extension.json",
        r#"{"kind":"vfx","name":"tiny","version":"1.0.0","description":"Tiny effect"}"#,
    );
    let declaration = "import {file} from '@origingame/engine/author';export default file.vfx2d({recipe:{w:8,h:12,frames:3,layers:[{type:'burst'}]}});";
    write("pack/content/hit.ts", declaration);
    let add = || {
        let req = serde_json::json!({
            "ops": [{ "op": "installPack", "kind": "vfx", "pack": dir.join("pack"), "anyEngine": true }]
        });
        og().args(["apply", "--input", &req.to_string(), "--json", "--project"])
            .arg(&dir)
            .output()
            .unwrap()
    };
    write("content/vfx/tiny/keep.ts", "owned");
    let out = add();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(!dir.join("assets/vfx/tiny").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("content/vfx/tiny/keep.ts")).unwrap(),
        "owned"
    );
    std::fs::remove_dir_all(dir.join("content/vfx/tiny")).unwrap();
    std::fs::remove_dir(dir.join("content/vfx")).unwrap();
    write("content/vfx", "owned parent");
    let out = add();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        !dir.join("assets/vfx/tiny").exists(),
        "half-installed metadata survived"
    );
    std::fs::remove_file(dir.join("content/vfx")).unwrap();
    write("pack/content/legacy/obsolete.ts", declaration);
    write("src/keep.ts", "export const keep = true;\n");
    let out = add();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("content/vfx/tiny/hit.ts")).unwrap(),
        declaration
    );
    assert!(!dir.join("assets/vfx/tiny/content").exists());
    let out = og().arg("cook").arg(&dir).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let b = og_cook::runtime::Bundle::open(&dir.join("cooked")).unwrap();
    let sheet = b.load_flipbook("base/vfx/tiny/hit").unwrap();
    assert_eq!(sheet.size, [24, 12]);
    assert_eq!(sheet.texture, "base/vfx/tiny/hit#sheet");
    assert!(b.read(&sheet.texture).is_ok());
    assert!(b.read("base/vfx/tiny/legacy/obsolete").is_ok());
    drop(b);

    // Force replaces the entire owned set, pruning old declarations and
    // their cooked entries rather than merging versions of the same pack.
    std::fs::remove_file(dir.join("pack/content/legacy/obsolete.ts")).unwrap();
    let force_req = serde_json::json!({
        "ops": [{ "op": "installPack", "kind": "vfx", "pack": dir.join("pack"), "force": true }]
    });
    let out = og()
        .args([
            "apply",
            "--input",
            &force_req.to_string(),
            "--json",
            "--project",
        ])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["cooked"], true);
    assert!(!dir.join("content/vfx/tiny/legacy").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("content/vfx/tiny/hit.ts")).unwrap(),
        declaration,
        "the unchanged incoming declaration must not be deleted"
    );
    let bundle = og_cook::runtime::Bundle::open(&dir.join("cooked")).unwrap();
    assert!(bundle.read("base/vfx/tiny/legacy/obsolete").is_err());
    assert!(bundle.read("base/vfx/tiny/hit").is_ok());
    drop(bundle);

    let out = og()
        .args(["rm", "tiny", "--json", "--project"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(!dir.join("assets/vfx/tiny").exists());
    assert!(!dir.join("content/vfx/tiny").exists());
    let out = add();
    assert!(out.status.success(), "{}", text(&out));
    assert!(dir.join("content/vfx/tiny/hit.ts").is_file());
    assert_eq!(
        std::fs::read_to_string(dir.join("src/keep.ts")).unwrap(),
        "export const keep = true;\n"
    );
}

/// A checkout's downloadable pack installs by name, and `effects` installs one effect with what
/// it references instead of the whole pack; a later selection adds to the first, and `--ops`
/// takes its operations as one JSON array.
///
/// Ways it could fail: the name looked for in the release only (a development build has
/// none), the whole pack's hundreds of files installed for one muzzle flash, a referenced
/// emitter, texture or sound left behind so the effect cooks to nothing, the second selection
/// refused or dropping the first, an effect the game deleted returning with a later selection,
/// or the array taken as a single operation.
#[test]
fn a_named_vfx_pack_installs_only_the_effects_asked_for() {
    let dir = TempDir::new("og-vfx-selection");
    let write = |file: &str, text: &str| {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("src/main.ts", "");
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'effects',id:'effects',entry:'src/main.ts'});",
    );
    let install = |effect: &str| {
        let ops = serde_json::json!([{
            "op": "installPack", "kind": "vfx", "pack": "cinematic-realism", "effects": [effect]
        }]);
        og().args([
            "apply",
            "--ops",
            &ops.to_string(),
            "--cook=false",
            "--json",
            "--project",
        ])
        .arg(&dir)
        .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
        .output()
        .unwrap()
    };
    let installed = || {
        let mut files = Vec::new();
        for root in [
            "assets/vfx/cinematic-realism",
            "content/vfx/cinematic-realism",
        ] {
            let mut stack = vec![dir.join(root)];
            while let Some(d) = stack.pop() {
                for entry in std::fs::read_dir(d).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        stack.push(path);
                    } else {
                        let rel = path.strip_prefix(&*dir).unwrap();
                        files.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        files.sort();
        files
    };
    let listed = || {
        let assets: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("assets/vfx/cinematic-realism/assets.json")).unwrap(),
        )
        .unwrap();
        let paths = |key: &str| -> Vec<String> {
            assets[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["path"].as_str().unwrap().to_owned())
                .collect()
        };
        (paths("files"), paths("effects"))
    };

    let out = install("muzle");
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("no effect `muzle`") && text(&out).contains("muzzle"));
    assert!(!dir.join("assets/vfx").exists());

    let out = install("muzzle");
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        installed(),
        [
            "assets/vfx/cinematic-realism/assets.json",
            "assets/vfx/cinematic-realism/extension.json",
            "assets/vfx/cinematic-realism/textures/dust.png",
            "content/vfx/cinematic-realism/audio/shot.ts",
            "content/vfx/cinematic-realism/emitters/gunsmoke.ts",
            "content/vfx/cinematic-realism/emitters/muzzle-petals.ts",
            "content/vfx/cinematic-realism/emitters/muzzle.ts",
            "content/vfx/cinematic-realism/muzzle.ts",
            "content/vfx/cinematic-realism/textures/dust.ts",
        ]
    );
    let (files, effects) = listed();
    assert_eq!(effects, ["content/muzzle.ts"]);
    assert!(files.iter().all(|f| {
        dir.join("assets/vfx/cinematic-realism").join(f).is_file()
            || dir
                .join("content/vfx/cinematic-realism")
                .join(f.trim_start_matches("content/"))
                .is_file()
    }));

    let out = install("impact");
    assert!(out.status.success(), "{}", text(&out));
    let (_, effects) = listed();
    assert_eq!(effects, ["content/impact.ts", "content/muzzle.ts"]);
    let files = installed();
    assert!(files.contains(&"content/vfx/cinematic-realism/muzzle.ts".to_owned()));
    assert!(files.contains(&"content/vfx/cinematic-realism/impact.ts".to_owned()));
    assert!(files.len() < 40, "{} files for two effects", files.len());

    // An effect the game removed stays removed when another is installed.
    std::fs::remove_file(dir.join("content/vfx/cinematic-realism/muzzle.ts")).unwrap();
    let out = install("dust");
    assert!(out.status.success(), "{}", text(&out));
    let (_, effects) = listed();
    assert_eq!(effects, ["content/dust.ts", "content/impact.ts"]);
    assert!(!dir.join("content/vfx/cinematic-realism/muzzle.ts").exists());
}

/// Font installation owns two roots atomically, with declarations outside
/// binary assets and no rewrite of the distributed source or its references.
#[test]
fn font_pack_installs_typed_content_and_cooks() {
    use og_i18n::BundleFontPacks;
    let dir = TempDir::new("og-font-pack");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/main.ts"), "export default 0;\n").unwrap();
    std::fs::write(dir.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(dir.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'fonts',id:'fonts',entry:'src/main.ts'});").unwrap();
    let source = repo().join("templates/fonts/latin");
    let add = || {
        let req = serde_json::json!({
            "ops": [{ "op": "installPack", "kind": "font", "pack": &source }]
        });
        og().args(["apply", "--input", &req.to_string(), "--json", "--project"])
            .arg(&dir)
            .output()
            .unwrap()
    };
    std::fs::create_dir_all(dir.join("content/fonts/latin")).unwrap();
    std::fs::write(dir.join("content/fonts/latin/keep.ts"), "owned").unwrap();
    let out = add();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(!dir.join("assets/fonts/latin").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("content/fonts/latin/keep.ts")).unwrap(),
        "owned"
    );
    std::fs::remove_dir_all(dir.join("content/fonts/latin")).unwrap();
    let out = add();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        std::fs::read(dir.join("content/fonts/latin/index.ts")).unwrap(),
        std::fs::read(source.join("content/fonts/latin/index.ts")).unwrap()
    );
    assert!(dir.join("assets/fonts/latin/NotoSans-Latin.ttf").is_file());
    assert!(!dir.join("assets/fonts/latin/content").exists());
    let out = og().arg("cook").arg(&dir).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&dir.join("cooked")).unwrap();
    let bytes = bundle.read("base/fonts/latin/index").unwrap();
    let pack = bundle.font_pack("base/fonts/latin/index", &bytes).unwrap();
    assert_eq!(pack.faces, ["base/fonts/latin/NotoSans-Latin"]);
    assert!(pack.covers('é'));
}

/// Installed material declarations and captured WGSL form one usable pack;
/// conflicts in any source root refuse the whole install without overwrites.
#[test]
fn material_pack_installs_checked_sources_and_cooks() {
    let dir = TempDir::new("og-material-pack");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/main.ts"), "export default 0;\n").unwrap();
    std::fs::write(dir.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(dir.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'materials',id:'materials',entry:'src/main.ts'});").unwrap();
    let add = || {
        let req = serde_json::json!({
            "ops": [{
                "op": "installPack",
                "kind": "materials",
                "pack": repo().join("packages/engine/extensions/materials")
            }]
        });
        og().args(["apply", "--input", &req.to_string(), "--json", "--project"])
            .arg(&dir)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };
    std::fs::create_dir_all(dir.join("sources/materials/materials")).unwrap();
    std::fs::write(dir.join("sources/materials/materials/keep.wgsl"), "owned").unwrap();
    let out = add();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(!dir.join("assets/materials/materials").exists());
    assert!(!dir.join("content/materials/materials").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("sources/materials/materials/keep.wgsl")).unwrap(),
        "owned"
    );
    std::fs::remove_dir_all(dir.join("sources/materials/materials")).unwrap();
    // A failure after staging metadata/content must roll those roots back.
    std::fs::remove_dir(dir.join("sources/materials")).unwrap();
    std::fs::write(dir.join("sources/materials"), "owned parent").unwrap();
    let out = add();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(!dir.join("assets/materials/materials").exists());
    assert!(!dir.join("content/materials/materials").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("sources/materials")).unwrap(),
        "owned parent"
    );
    std::fs::remove_file(dir.join("sources/materials")).unwrap();
    let out = add();
    assert!(out.status.success(), "{}", text(&out));
    let installed = std::fs::read(dir.join("sources/materials/materials/foil.wgsl")).unwrap();
    let out = add();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("exists"), "{}", text(&out));
    assert_eq!(
        std::fs::read(dir.join("sources/materials/materials/foil.wgsl")).unwrap(),
        installed
    );
    for command in ["check", "cook"] {
        let out = og()
            .arg(command)
            .arg(&dir)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
    }
    let bundle = og_cook::runtime::Bundle::open(&dir.join("cooked")).unwrap();
    for name in ["burn", "foil", "holo", "rarity"] {
        let source = format!("sources/materials/materials/{name}.wgsl");
        assert_eq!(
            std::fs::read(dir.join(&source)).unwrap(),
            std::fs::read(repo().join(format!(
                "packages/engine/extensions/materials/sources/{name}.wgsl"
            )))
            .unwrap()
        );
        let id = format!("base/materials/materials/{name}");
        let material = bundle.ui_material(&id, &bundle.read(&id).unwrap()).unwrap();
        assert_eq!(
            material.code,
            std::fs::read_to_string(dir.join(source)).unwrap()
        );
        assert_eq!(material.params.len(), 4);
    }
}

/// Serves `root`'s files over HTTP on a free local port (GET only, one
/// request per connection); returns `http://127.0.0.1:<port>`.
fn serve(root: PathBuf) -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            let _ = reader.read_line(&mut line);
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                    break;
                }
            }
            let path = line
                .split(' ')
                .nth(1)
                .unwrap_or("/")
                .trim_start_matches('/');
            let file = root.join(path);
            let (status, body) = match std::fs::read(&file) {
                Ok(body) if !path.contains("..") => ("200 OK", body),
                _ => ("404 Not Found", Vec::new()),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    url
}

/// `og apply` (`installPack` kind `vfx`), for a pack that is neither a directory nor bundled
/// nor installed, downloads it from this engine's release: a downloads tree
/// written by scripts/release-dist.ts's own code (the fixture
/// tests/fixtures/vfx-release, signed with a test key) served over HTTP.
/// The good pack installs as a local directory would (no preview/); a
/// tampered archive, a tampered SHA256SUMS, a signature by another key, an
/// archive entry with `..`, one that is a symlink, and a pack the release
/// does not list are each refused, naming what failed, and leave nothing in
/// the game or the temporary directory.
///
/// Ways it could fail: an archive installed without its signed sha256, a
/// SHA256SUMS trusted without its signature or with any key, an entry
/// written outside the pack, a link followed, or a half-installed pack or a
/// download left behind after a refusal.
#[test]
fn vfx_add_downloads_a_signed_pack_and_refuses_anything_else() {
    let dir = scratch_root();
    let project = dir.join("game");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("src/main.ts"), "export default 0;\n").unwrap();
    std::fs::write(project.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(project.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'test',id:'test',entry:'src/main.ts'});").unwrap();
    let tmp = dir.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let channels = dir.join("channels");
    let url = serve(channels.clone());
    let version = env!("CARGO_PKG_VERSION");
    let fixture = repo().join("tests/fixtures/vfx-release");
    // One release per case, built and signed by the fixture's channel.ts; returns its key.
    let channel = |case: &str, evil: &[&str]| -> String {
        let out = Command::new("bun")
            .arg(fixture.join("channel.ts"))
            .arg(channels.join(case))
            .arg(version)
            .args(evil)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        stdout
            .lines()
            .find_map(|l| l.strip_prefix("pubkey "))
            .unwrap()
            .to_string()
    };
    let install = |case: &str, kind: &str, pack: &str, key: Option<&str>, force: bool| {
        let req = serde_json::json!({
            "ops": [{ "op": "installPack", "kind": kind, "pack": pack, "force": force }]
        });
        let mut c = og();
        c.args(["apply", "--input", &req.to_string(), "--project"])
            .arg(&project)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .env("ORIGIN_ENGINE_DOWNLOADS", format!("{url}/{case}"))
            .env("TMPDIR", &tmp)
            .env_remove("ORIGIN_ENGINE_PUBKEY");
        if let Some(key) = key {
            c.env("ORIGIN_ENGINE_PUBKEY", key);
        }
        let out = c.output().unwrap();
        (out.status.code(), text(&out))
    };
    let nothing_left = |case: &str, out: &str| {
        let vfx = project.join("assets/vfx");
        let left: Vec<_> = std::fs::read_dir(&vfx)
            .map(|d| d.map(|e| e.unwrap().file_name()).collect())
            .unwrap_or_default();
        assert!(
            left.is_empty(),
            "{case}: {left:?} left in assets/vfx\n{out}"
        );
        let downloads: Vec<_> = std::fs::read_dir(&tmp)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("og-vfx-") || n.starts_with("og-anim-"))
            .collect();
        assert!(
            downloads.is_empty(),
            "{case}: {downloads:?} left in TMPDIR\n{out}"
        );
        assert!(
            !tmp.join("glint.ogt").exists(),
            "{case}: an entry escaped\n{out}"
        );
    };

    let key = channel("good", &[]);
    for force in [false, true] {
        let (code, out) = install("good", "anim", "stride", Some(&key), force);
        assert_eq!(code, Some(0), "{out}");
        assert!(project.join("assets/anim/stride/extension.json").is_file());
        assert!(project.join("content/anim/stride/rig.ts").is_file());
        assert!(!project.join("assets/anim/stride/content").exists());
    }
    let out = og()
        .args(["rm", "stride", "--project"])
        .arg(&project)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(!project.join("content/anim/stride").exists());
    assert!(!project.join("assets/anim/stride").exists());
    let add = |case: &str, pack: &str, key: Option<&str>| install(case, "vfx", pack, key, false);
    let (code, out) = add("good", "spark-pack", Some(&key));
    assert_eq!(code, Some(0), "{out}");
    let installed = project.join("assets/vfx/spark-pack");
    for f in ["extension.json", "spark.png"] {
        assert_eq!(
            std::fs::read(installed.join(f)).unwrap(),
            std::fs::read(fixture.join("spark-pack").join(f)).unwrap(),
            "{f}"
        );
    }
    for f in ["burst.ts", "glint.ts", "sparks.ts"] {
        assert_eq!(
            std::fs::read(project.join("content/vfx/spark-pack").join(f)).unwrap(),
            std::fs::read(fixture.join("spark-pack/content").join(f)).unwrap(),
            "{f}"
        );
    }
    assert!(!installed.join("preview").exists(), "{out}");
    std::fs::remove_dir_all(project.join("assets/vfx")).unwrap();
    std::fs::remove_dir_all(project.join("content/vfx")).unwrap();
    nothing_left("good", &out);

    // A pack the release does not offer.
    let (code, out) = add("good", "no-such-pack", Some(&key));
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("has no downloadable vfx pack `no-such-pack` (it has spark-pack)"),
        "{out}"
    );
    nothing_left("unlisted", &out);

    // The engine's own key (no test key): the test release is not signed by it.
    let (code, out) = add("good", "spark-pack", None);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("not the engine's F6CC11AC12997D89"), "{out}");
    nothing_left("another key", &out);

    let release = |case: &str| channels.join(case).join(version);
    let key = channel("archive", &[]);
    let archive = release("archive").join("vfx/spark-pack.tar.gz");
    let mut bytes = std::fs::read(&archive).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 1;
    std::fs::write(&archive, bytes).unwrap();
    let (code, out) = add("archive", "spark-pack", Some(&key));
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("the signed SHA256SUMS says"), "{out}");
    nothing_left("tampered archive", &out);

    let key = channel("sums", &[]);
    let sums = release("sums").join("SHA256SUMS");
    let text_sums = std::fs::read_to_string(&sums).unwrap();
    let line = text_sums
        .lines()
        .find(|l| l.ends_with("vfx/spark-pack.tar.gz"))
        .unwrap();
    std::fs::write(
        &sums,
        text_sums.replace(line, &format!("{}  vfx/spark-pack.tar.gz", "0".repeat(64))),
    )
    .unwrap();
    let (code, out) = add("sums", "spark-pack", Some(&key));
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("SHA256SUMS.minisig does not verify"), "{out}");
    nothing_left("tampered SHA256SUMS", &out);

    for (case, want) in [
        ("traversal", "the unsafe path \"spark-pack/../glint.ogt\""),
        ("symlink", "spark-pack/content/glint.ts is a symlink"),
    ] {
        let key = channel(case, &["--evil", case]);
        let (code, out) = add(case, "spark-pack", Some(&key));
        assert_eq!(code, Some(1), "{case}: {out}");
        assert!(out.contains(want), "{case}: {out}");
        assert!(out.contains("nothing written"), "{case}: {out}");
        nothing_left(case, &out);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// UI declarations fail check only when they cannot do what they state;
/// custom presentation is allowed, and errors use the ordinary check report.
#[test]
fn check_reports_ui_correctness_errors_without_refusing_custom_styles() {
    let dir = TempDir::new("og-ui-check");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(dir.join("project.ts"), "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'ui-check',id:'ui-check',entry:'src/main.tsx'});").unwrap();
    for (case, jsx, error) in [
        (
            "own state",
            r#"<View data-on={true} class="data-on:opacity-0" />"#,
            None,
        ),
        (
            "custom literal style",
            "<View style={{backgroundColor:'#c84020',width:'50%'}} />",
            None,
        ),
        (
            "standard tailwind lengths",
            r#"<View class="min-h-touch top-xs w-full w-2/5 w-52 size-44 w-[240px] max-w-[320px] top-[3px] p-3 gap-2 -translate-x-1/2" style={{height:200}} />"#,
            None,
        ),
        (
            "ignored style property",
            "<View style={{accentColor:'#c84020'}} />",
            Some((9111, "accentColor")),
        ),
        (
            "ancestor-only state",
            r#"<View data-on={true}><View class="data-on:opacity-0" /></View>"#,
            Some((9110, "data-on")),
        ),
    ] {
        std::fs::write(
            dir.join("src/main.tsx"),
            format!(
                "import {{View}} from '@origingame/engine/ui';\nexport const Screen=()=>{jsx};\n"
            ),
        )
        .unwrap();
        let out = og()
            .arg("check")
            .arg(&dir)
            .arg("--json")
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap();
        assert_eq!(
            out.status.success(),
            error.is_none(),
            "{case}: {}",
            text(&out)
        );
        let events: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert!(
            events.iter().all(|event| event.get("warnings").is_none()),
            "{case}: {events:?}"
        );
        let report = events
            .iter()
            .find(|event| event["event"] == "check")
            .unwrap_or_else(|| panic!("{case}: no check report: {}", text(&out)));
        assert_eq!(report["ok"], error.is_none(), "{case}: {report}");
        let diagnostics = report["diagnostics"].as_array().unwrap();
        if let Some((code, message)) = error {
            assert_eq!(diagnostics.len(), 1, "{case}: {report}");
            assert_eq!(diagnostics[0]["code"], code, "{case}: {report}");
            assert_eq!(diagnostics[0]["file"], "src/main.tsx", "{case}: {report}");
            assert!(
                diagnostics[0]["message"]
                    .as_str()
                    .unwrap()
                    .contains(message),
                "{case}: {report}"
            );
        } else {
            assert!(diagnostics.is_empty(), "{case}: {report}");
        }
    }
}
