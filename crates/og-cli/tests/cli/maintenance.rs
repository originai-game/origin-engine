use super::*;

/// Checkout commands read source docs despite a staged package copy; games
/// read their installed package even when they live under an engine checkout.
#[test]
fn api_reference_uses_checkout_sources_or_the_games_installed_package() {
    let root = scratch_root();
    let engine = root.join("packages/engine");
    let game = root.join("game");
    let installed = game.join("node_modules/@origingame/engine");
    let source = root.join(og_idl::WIKI_DIR);
    let staged = engine.join("knowledge/wiki");
    let override_dir = root.join("override");
    for (dir, name) in [
        (&source, "source"),
        (&staged, "staged"),
        (&installed.join("knowledge/wiki"), "installed"),
        (&override_dir, "override"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(
            dir.join("index.md"),
            format!("<a id=\"file-{name}\"></a>\n### `file:{name}`\n\nTerrain documentation from {name}.\n"),
        )
        .unwrap();
    }
    for package in [&engine, &installed] {
        std::fs::create_dir_all(package.join("src/node")).unwrap();
        std::fs::write(package.join("src/node/run.ts"), "").unwrap();
    }
    std::fs::write(
        game.join("og-project.json"),
        r#"{"name":"wiki","engine":"0.9.0"}"#,
    )
    .unwrap();
    for (cwd, package, explicit, expected) in [
        (root.as_path(), Some(&engine), None, "source"),
        (game.as_path(), None, None, "installed"),
        (
            root.as_path(),
            Some(&engine),
            Some(&override_dir),
            "override",
        ),
    ] {
        for args in [
            vec!["api", "find", "terrain", "--json"],
            vec!["api", "list", "--json"],
            vec!["api", "show", &format!("file:{expected}"), "--json"],
        ] {
            let mut cmd = og();
            cmd.args(&args)
                .current_dir(cwd)
                .env_remove("OG_ENGINE_PACKAGE")
                .env_remove("OG_WIKI_DIR");
            if let Some(package) = package {
                cmd.env("OG_ENGINE_PACKAGE", package);
            }
            if let Some(dir) = explicit {
                cmd.env("OG_WIKI_DIR", dir);
            }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "{args:?}: {}", text(&out));
            let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
            let rows = if args[1] == "list" {
                "files"
            } else {
                "entries"
            };
            assert_eq!(value[rows][0]["name"], format!("file:{expected}"));
        }
    }
}

/// `og upgrade` against a fixture engine package and its
/// changelog.json: a patch is done (exit 0), crossing 0.3.0 rewrites
/// `og.load.skin` and lists the `ThemeColor` line to edit by hand (exit 3),
/// and a downgrade writes nothing (exit 1).
#[test]
fn upgrade_rewrites_the_pin_applies_codemods_and_lists_hand_edits() {
    let dir = scratch_root();
    std::fs::remove_dir_all(dir.join("crates")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let source = "import {defineProject} from '@origingame/engine/author'; export default defineProject({id:'upgrade',entry:'src/main.ts'});\n";
    std::fs::write(dir.join("project.ts"), source).unwrap();
    let manifest = |engine: &str| {
        format!(
            "{}\n",
            serde_json::to_string_pretty(
                &serde_json::json!({"name":"u","engine":engine,"look":{"$ogRef":"base/looks/main"}})
            )
            .unwrap()
        )
    };
    let write = |engine: &str| {
        std::fs::write(dir.join("og-project.json"), manifest(engine)).unwrap();
        std::fs::write(
            dir.join("package.json"),
            format!("{{\n  \"dependencies\": {{ \"@origingame/engine\": \"^{engine}\" }}\n}}\n"),
        )
        .unwrap();
    };
    let package = dir.join("upgrade-engine");
    std::fs::create_dir_all(package.join("src/node")).unwrap();
    std::fs::write(package.join("package.json"), r#"{"version":"0.6.1"}"#).unwrap();
    std::fs::write(
        package.join("src/node/doctor.ts"),
        "console.log(JSON.stringify({version:'0.6.1'}));",
    )
    .unwrap();
    let entry = |version: &str, breaking: serde_json::Value| {
        serde_json::json!({
            "version": version, "kind": "minor", "simulation": "changed", "breaking": breaking, "added": [], "fixed": []
        })
    };
    let log = serde_json::json!({
        "unreleased": {"simulation":"unchanged","breaking":[],"added":[],"fixed":[]},
        "versions": [entry("0.6.1", serde_json::json!([])), entry("0.5.0", serde_json::json!([])), entry("0.3.0", serde_json::json!([
            {"member":"og.load.skin","change":"renamed","fix":"use style","find":["og.load.skin"],"codemod":{"from":"og.load.skin","to":"og.load.style"}},
            {"member":"ThemeColor","change":"renamed","fix":"use the style color","find":["ThemeColor"]}
        ]))]
    });
    std::fs::write(package.join("changelog.json"), log.to_string()).unwrap();
    let upgrade = |args: &[&str]| {
        og().arg("upgrade")
            .args(args)
            .current_dir(&dir)
            .env("OG_ENGINE_PACKAGE", &package)
            .output()
            .unwrap()
    };
    let report = |out: &Output| -> serde_json::Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(out)))
    };

    write("0.6.0");
    std::fs::write(dir.join("src/main.ts"), "og.load.style(\"a\");\n").unwrap();
    let out = upgrade(&["--to", "0.6.1", "--json"]);
    let r = report(&out);
    assert_eq!(out.status.code(), Some(0), "{r}");
    assert_eq!(
        (r["status"].as_str(), r["kind"].as_str()),
        (Some("done"), Some("patch")),
        "{r}"
    );
    let pinned = std::fs::read_to_string(dir.join("og-project.json")).unwrap();
    assert_eq!(pinned, manifest("0.6.1"));
    assert_eq!(
        std::fs::read_to_string(dir.join("project.ts")).unwrap(),
        source
    );
    // og-project.json is the one pin: a package.json is left as it is.
    let pkg = std::fs::read_to_string(dir.join("package.json")).unwrap();
    assert!(pkg.contains("\"@origingame/engine\": \"^0.6.0\""), "{pkg}");
    // doctor's pin: an older patch of the installed minor is compatible, an
    // older minor is not.
    let pin = |engine: &str| {
        std::fs::write(dir.join("og-project.json"), manifest(engine)).unwrap();
        let out = og()
            .args(["doctor", "--json"])
            .current_dir(&dir)
            .env("OG_ENGINE_PACKAGE", &package)
            .output()
            .unwrap();
        report(&out)["pin"].clone()
    };
    let installed = pin("0.5.0")["installed"].as_str().unwrap().to_string();
    let minor = installed.rsplit_once('.').unwrap().0;
    let first_patch = format!("{minor}.0");
    assert_eq!(
        pin(&first_patch),
        serde_json::json!({ "pinned": first_patch, "installed": installed, "compatible": true })
    );
    assert_eq!(pin("0.5.0")["compatible"], false);
    assert_eq!(pin("0.99.0")["compatible"], false);
    // A patch may carry breaks: against an engine at 0.9.3 whose 0.9.2
    // breaks, a pin of 0.9.1 crosses it and is not compatible, a pin of
    // 0.9.2 (the pin itself is not crossed) is.
    let fake = dir.join("fake-engine");
    std::fs::create_dir_all(fake.join("src/node")).unwrap();
    std::fs::write(fake.join("package.json"), r#"{ "version": "0.9.3" }"#).unwrap();
    std::fs::write(
        fake.join("src/node/doctor.ts"),
        "console.log(JSON.stringify({ version: \"0.9.3\" }));\n",
    )
    .unwrap();
    let entry = |v: &str, breaking: serde_json::Value| serde_json::json!({ "version": v, "kind": "patch", "simulation": "unchanged", "breaking": breaking, "added": [], "fixed": ["x"] });
    let cut = serde_json::json!([{ "member": "og.x", "change": "c", "fix": "f" }]);
    let log = serde_json::json!({
        "unreleased": { "simulation": "unchanged", "breaking": [], "added": [], "fixed": [] },
        "versions": [entry("0.9.3", serde_json::json!([])), entry("0.9.2", cut), entry("0.9.1", serde_json::json!([])), entry("0.9.0", serde_json::json!([]))],
    });
    std::fs::write(fake.join("changelog.json"), log.to_string()).unwrap();
    let doctor = |engine: &str, json: bool| {
        std::fs::write(dir.join("og-project.json"), manifest(engine)).unwrap();
        og().arg("doctor")
            .args(json.then_some("--json"))
            .current_dir(&dir)
            .env("OG_ENGINE_PACKAGE", &fake)
            .output()
            .unwrap()
    };
    let compatible = |engine: &str| report(&doctor(engine, true))["pin"]["compatible"].clone();
    assert_eq!(compatible("0.9.1"), false);
    assert_eq!(compatible("0.9.0"), false);
    assert_eq!(compatible("0.9.2"), true);
    let line = text(&doctor("0.9.1", false));
    assert!(
        line.contains("not compatible (0.9.2 carries breaking changes)")
            && line.contains("og upgrade --to 0.9.3"),
        "{line}"
    );
    std::fs::remove_dir_all(&fake).unwrap();
    std::fs::write(dir.join("og-project.json"), manifest("0.6.1")).unwrap();

    write("0.2.0");
    let main = "const s = og.load.skin(\"ui/a.ogt\");\nconst c: ThemeColor = \"accent\";\n";
    std::fs::write(dir.join("src/main.ts"), main).unwrap();
    // A dry run reports the same and writes nothing.
    let out = upgrade(&["--to", "0.6.1", "--json", "--dry-run"]);
    assert_eq!(out.status.code(), Some(3), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("src/main.ts")).unwrap(),
        main
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("og-project.json")).unwrap(),
        manifest("0.2.0")
    );
    let out = upgrade(&["--to", "0.6.1", "--json"]);
    let r = report(&out);
    assert_eq!(out.status.code(), Some(3), "{r}");
    assert_eq!(
        (r["status"].as_str(), r["kind"].as_str()),
        (Some("manual"), Some("minor")),
        "{r}"
    );
    assert_eq!(r["simulation"], "changed", "{r}");
    assert_eq!(r["versions"][0], "0.3.0", "{r}");
    let src = std::fs::read_to_string(dir.join("src/main.ts")).unwrap();
    assert!(
        src.starts_with("const s = og.load.style(\"ui/a.ogt\");"),
        "{src}"
    );
    let hand = r["manual"].as_array().unwrap();
    assert!(
        hand.iter()
            .any(|m| m["member"] == "ThemeColor" && m["file"] == "src/main.ts" && m["line"] == 2),
        "{r}"
    );
    assert!(
        hand.iter().all(|m| m["line"] != 1),
        "the rewritten line is not a hand edit: {r}"
    );

    let out = upgrade(&["--to", "0.5.0"]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(text(&out).contains("never downgrades"), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(dir.join("og-project.json")).unwrap(),
        manifest("0.6.1")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
