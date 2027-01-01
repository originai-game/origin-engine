use super::*;

#[cfg(unix)]
#[test]
fn offline_art_is_discoverable_but_not_required() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("offline-art");
    let doctor = || {
        let out = og()
            .args(["doctor", "--json"])
            .env("PATH", dir.as_path())
            .output()
            .unwrap();
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let help = text(&og().arg("--help").output().unwrap());
    let missing = doctor();
    let tools = ["og-materials", "og-projection", "og-paint", "og-rig2d"];
    for name in tools {
        assert!(help.contains(&format!("{name} --help")));
        let bin = dir.join(name);
        std::fs::write(&bin, "#!/bin/sh\n[ \"$1\" = --help ]\n").unwrap();
        std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let present = doctor();
    assert_eq!(missing["problems"], present["problems"]);
    for (report, status) in [(&missing, "optional"), (&present, "ok")] {
        let checks = report["checks"].as_array().unwrap();
        for name in tools {
            let check = checks.iter().find(|c| c["name"] == name).unwrap();
            assert_eq!(check["status"], status);
            if status == "optional" {
                assert!(check["fix"].as_str().unwrap().contains("--offline-art"));
            }
        }
    }
}

/// Checkout commands read source docs despite a staged package copy; games
/// read their installed package even when they live under an engine checkout.
#[test]
fn api_reference_uses_checkout_sources_or_the_games_installed_package() {
    let root = scratch_root();
    let engine = root.join("packages/engine");
    let game = root.join("game");
    let installed = game.join("node_modules/@origingame/engine");
    let source = root.join(og_idl::API_INDEX_PATH);
    let staged = engine.join(og_idl::PACKAGE_API_INDEX_PATH);
    let override_file = root.join("override/api.tsv");
    for (path, name) in [
        (&source, "source"),
        (&staged, "staged"),
        (&installed.join(og_idl::PACKAGE_API_INDEX_PATH), "installed"),
        (&override_file, "override"),
    ] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let entry = og_idl::search::Entry {
            name: format!("file:{name}"),
            kind: "file".into(),
            module: "reference".into(),
            summary: format!("Terrain documentation from {name}."),
            body: format!("### `file:{name}`\n\nTerrain documentation from {name}."),
        };
        let index = og_idl::search::SearchIndex::build(&[entry]).to_text();
        std::fs::write(path, index).unwrap();
    }
    for package in [&engine, &installed] {
        std::fs::create_dir_all(package.join("src/node")).unwrap();
        std::fs::write(package.join("src/node/run.ts"), "").unwrap();
    }
    std::fs::write(game.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    for (cwd, package, explicit, expected) in [
        (root.as_path(), Some(&engine), None, "source"),
        (game.as_path(), None, None, "installed"),
        (
            root.as_path(),
            Some(&engine),
            Some(&override_file),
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
                .env_remove("OG_API_INDEX");
            if let Some(package) = package {
                cmd.env("OG_ENGINE_PACKAGE", package);
            }
            if let Some(file) = explicit {
                cmd.env("OG_API_INDEX", file);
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
    // The release's real catalogues travel through the same list, search
    // and show path as detailed API entries, including kind disambiguation.
    for kind in [
        "module",
        "file",
        "example",
        "component",
        "control",
        "behavior",
        "ui",
        "system",
        "genre",
        "look",
        "animation",
        "font",
        "commands",
        "creation",
    ] {
        let run = |args: &[&str]| {
            let out = og()
                .args(args)
                .current_dir(repo())
                .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
                .env_remove("OG_API_INDEX")
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {}", text(&out));
            serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
        };
        let listed = run(&["api", "list", "--kind", kind, "--json"]);
        let rows: Vec<_> = listed
            .as_object()
            .unwrap()
            .values()
            .filter_map(|value| value.as_array())
            .flatten()
            .collect();
        assert!(!rows.is_empty(), "empty {kind} catalogue");
        assert!(rows.iter().all(|row| row["kind"] == kind));
        // The commands' vocabulary, not a guide listed among them.
        let row = rows
            .iter()
            .find(|row| kind != "commands" || row["name"] == kind)
            .unwrap();
        let name = row["name"].as_str().unwrap();
        let found = run(&[
            "api", "find", name, "--kind", kind, "--limit", "100", "--json",
        ]);
        assert!(
            found["entries"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == name && row["kind"] == kind),
            "{kind}: {name}"
        );
        let shown = run(&["api", "show", name, "--kind", kind, "--json"]);
        assert_eq!(shown["entries"][0]["kind"], kind);
        if matches!(kind, "commands" | "creation") {
            let default = run(&["api", "show", name, "--json"]);
            assert_eq!(default["entries"][0]["kind"], kind);
            let metadata = &default["entries"][0]["metadata"];
            if kind == "commands" {
                assert!(
                    metadata["actions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|action| action["name"] == "help")
                );
            } else {
                assert!(metadata["compat"]["formViews"].is_object());
            }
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
    let source = "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'upgrade',id:'upgrade',entry:'src/main.ts'});\n";
    std::fs::write(dir.join("project.ts"), source).unwrap();
    let manifest = |engine: &str| {
        format!(
            "{}\n",
            serde_json::to_string_pretty(&serde_json::json!({"engine":engine})).unwrap()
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
        let stdout = String::from_utf8_lossy(&out.stdout);
        serde_json::from_str(stdout.lines().last().expect("terminal result"))
            .unwrap_or_else(|e| panic!("{e}: {}", text(out)))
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
    let build = format!("0.6.1+{}", "a".repeat(40));
    let other = format!("0.6.1+{}", "b".repeat(40));
    std::fs::write(
        package.join("package.json"),
        serde_json::json!({"version":build}).to_string(),
    )
    .unwrap();
    write(&other);
    assert!(upgrade(&["--to", &build]).status.success());
    assert!(!upgrade(&["--to", &other]).status.success());
    assert_eq!(
        std::fs::read_to_string(dir.join("og-project.json")).unwrap(),
        manifest(&build)
    );
    std::fs::write(package.join("package.json"), r#"{"version":"0.6.1"}"#).unwrap();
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
    // Environment/pin diagnosis must work even while content configuration is
    // broken, and must not cook or emit the former asset/layout findings.
    let saved_project = std::fs::read_to_string(dir.join("project.ts")).unwrap();
    std::fs::write(dir.join("project.ts"), "this is not valid project TS").unwrap();
    std::fs::write(dir.join("og-project.json"), manifest("0.9.2")).unwrap();
    let out = og()
        .args(["doctor", "--project"])
        .arg(&dir)
        .arg("--json")
        .current_dir(repo())
        .env("OG_ENGINE_PACKAGE", &fake)
        .output()
        .unwrap();
    let diagnosed = report(&out);
    assert_eq!(diagnosed["pin"]["compatible"], true, "{diagnosed}");
    assert!(diagnosed.get("findings").is_none(), "{diagnosed}");
    assert!(!dir.join("og-out/cook-report.json").exists());
    std::fs::write(dir.join("project.ts"), saved_project).unwrap();
    std::fs::remove_dir_all(&fake).unwrap();
    std::fs::write(dir.join("og-project.json"), manifest("0.6.1")).unwrap();

    write("0.2.0");
    let main = "const s = og.load.skin(\"base/ui/a\");\nconst c: ThemeColor = \"accent\";\n";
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
        src.starts_with("const s = og.load.style(\"base/ui/a\");"),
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

/// Every `og api show <name>` example in the project template's AGENTS.md
/// (guidance the platform mounts into every game) shows the entry it names,
/// by its exact name: a case-folded neighbour is not the example's entry.
#[test]
fn template_api_show_examples_name_real_entries() {
    let template =
        std::fs::read_to_string(repo().join("packages/create/template/AGENTS.md")).unwrap();
    let names: Vec<&str> = template
        .split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|span| span.strip_prefix("og api show "))
        .filter(|name| !name.starts_with('<') && !name.contains(' '))
        .collect();
    assert!(
        !names.is_empty(),
        "the template shows no `og api show` example"
    );
    for name in names {
        let out = og()
            .args(["api", "show", name, "--json"])
            .current_dir(repo())
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .env_remove("OG_API_INDEX")
            .output()
            .unwrap();
        assert!(out.status.success(), "og api show {name}: {}", text(&out));
        let value: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(
            value["entries"][0]["name"], name,
            "`og api show {name}` in the template shows another entry"
        );
    }
}

/// A long page is short unless `--all` asks for it, and names what it leaves
/// out: no field of the whole entry goes unnamed, and each can be asked for.
#[test]
fn a_short_api_page_names_every_field_it_leaves_out() {
    let show = |args: &[&str]| {
        let out = og()
            .args(["api", "show"])
            .args(args)
            .current_dir(repo())
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .env_remove("OG_API_INDEX")
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", text(&out));
        String::from_utf8(out.stdout).unwrap()
    };
    let field = |line: &str| {
        // `| `name` | ...` of a table, `  name?: type` of an outline.
        let name = (line
            .strip_prefix("| `")
            .and_then(|l| l.split(['`', '?']).next()))
        .or_else(|| {
            line.strip_prefix("  ")
                .and_then(|l| l.split([':', '?']).next())
        })?;
        let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric());
        plain.then(|| name.to_owned())
    };
    for name in [
        "file:look",
        "file:terrain",
        "file:model",
        "file:project",
        "og.RenderSettings",
        "Hud",
    ] {
        let whole = show(&[name, "--all"]);
        let short = show(&[name]);
        assert!(short.len() < 8000 && short.len() < whole.len(), "{name}");
        let said: std::collections::HashSet<_> =
            short.split(|c: char| !c.is_ascii_alphanumeric()).collect();
        // An example's own lines are code, not fields.
        let code = whole.split("```ts").skip(1);
        let code: String = code.filter_map(|c| c.split("```").next()).collect();
        let fields: Vec<_> = (whole.lines())
            .filter(|line| !code.contains(line))
            .filter_map(field)
            .collect();
        assert!(fields.len() > 20, "{name}: {}", fields.len());
        for field in &fields {
            assert!(said.contains(field.as_str()), "{name} hides {field}");
        }
        let last = fields.last().unwrap();
        assert!(show(&[&format!("{name}/{last}")]).contains(last.as_str()));
    }
    let project = show(&["file:project"]);
    assert!(
        project
            .lines()
            .take(60)
            .any(|l| l.contains("scenes:") && l.contains("ref("))
    );
    assert!(show(&["creation"]).len() < 8000);
    assert!(show(&["creation/genre"]).contains("open-world"));
    assert!(show(&["commands/screenshot"]).contains("pass="));
}
