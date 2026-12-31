use super::*;

/// The creator and its actual checked built-in locale declarations ship next
/// to the selected engine; the caller's working directory owns neither.
fn installed_distribution(dir: &Path) -> PathBuf {
    let engine = dir.join("dist/engine");
    let ui = repo().join("packages/engine/src/ui");
    for file in og_cook::cook::source_project::files(&ui).unwrap() {
        let target = engine.join("src/ui").join(file.strip_prefix(&ui).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(file, target).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(repo().join("packages/create"), dir.join("dist/create")).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(repo().join("packages/create"), dir.join("dist/create"))
        .unwrap();
    engine
}

#[test]
fn create_scaffolds_from_an_installed_distribution_and_new_is_rejected() {
    let dir = TempDir::new("og-create-installed");
    let engine = installed_distribution(&dir);
    let command = "create";
    let out = og()
        .current_dir(&dir)
        .env("OG_ENGINE_PACKAGE", &engine)
        .args([
            command,
            command,
            "--name",
            "Installed Game",
            "--view",
            "side-2d",
            "--lang",
            "en,zh",
            "--no-prompt",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let snapshot = og()
        .args([
            "inspect",
            "project",
            "--project",
            dir.join(command).to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    let manifest: serde_json::Value = serde_json::from_str(
        String::from_utf8_lossy(&snapshot.stdout)
            .lines()
            .last()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["input"]["name"], "Installed Game");
    assert_eq!(manifest["input"]["create"]["view"], "side-2d");
    assert!(!dir.join(command).join("project.ogt").exists());
    assert!(dir.join(command).join("src/main.ts").is_file());
    assert!(
        dir.join(command)
            .join("content/fonts/chinese-simplified/index.ts")
            .is_file()
    );
    let checked = og().arg("check").arg(dir.join(command)).output().unwrap();
    assert!(checked.status.success(), "{}", text(&checked));
    // A new game puts nothing of the engine's on its screen: it opens in its world.
    let run = |args: &[&str]| {
        let out = og()
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .env("OG_RENDERER", "none")
            .args([
                "run",
                dir.join(command).to_str().unwrap(),
                "--headless",
                "--json",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        out
    };
    let shots = dir.join("shots");
    run(&[
        "--out",
        shots.to_str().unwrap(),
        "--commands",
        "wait:0.5;dump_ui:ui.json;wait:0.1;quit",
    ]);
    let ui: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(shots.join("ui.json")).unwrap()).unwrap();
    assert_eq!(ui["elements"], serde_json::json!([]), "{ui}");
    // A local --ticks budget counts executed steps, not the restored
    // world's clock. The restore at 1s returns to tick 0 before step 61;
    // after 120 steps the world is at tick 60, not tick 120.
    std::fs::write(
        dir.join(command).join("src/main.ts"),
        "import { og } from \"@origingame/engine\";\nexport default og.game({ start(world) { world.saveCheckpoint(\"start\"); }, commands: { again(world) { world.restoreCheckpoint(\"start\"); } } });\n",
    )
    .unwrap();
    let bounded = run(&["--ticks", "120", "--commands", "wait:1;again;wait:2;quit"]);
    let stdout = String::from_utf8_lossy(&bounded.stdout);
    let summary: serde_json::Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(summary["tick"], 60, "{}", text(&bounded));
    assert_eq!(summary["quit"], false, "{}", text(&bounded));
    let refused = og()
        .current_dir(&dir)
        .env("OG_ENGINE_PACKAGE", &engine)
        .args([command, command, "--no-prompt"])
        .output()
        .unwrap();
    assert!(!refused.status.success(), "{}", text(&refused));
    assert!(
        text(&refused).contains("is not empty"),
        "{}",
        text(&refused)
    );
    let retired = og()
        .current_dir(&dir)
        .env("OG_ENGINE_PACKAGE", &engine)
        .args(["new", "retired", "--no-prompt"])
        .output()
        .unwrap();
    assert_eq!(retired.status.code(), Some(2), "{}", text(&retired));
    assert!(
        text(&retired).contains("unknown command `new"),
        "{}",
        text(&retired)
    );
    assert!(!dir.join("retired").exists());
}

/// The creation a tool runs: no terminal and no --no-prompt, the chosen
/// look and premise, --force over a nonempty directory.
/// An unknown look is refused, naming the ones
/// there are, and writes nothing.
#[test]
fn create_without_a_terminal_writes_the_chosen_look() {
    let dir = TempDir::new("og-create-look");
    let engine = installed_distribution(&dir);
    let create = |args: &[&str]| {
        og().current_dir(&dir)
            .env("OG_ENGINE_PACKAGE", &engine)
            .stdin(std::process::Stdio::null())
            .arg("create")
            .args(args)
            .output()
            .unwrap()
    };
    std::fs::create_dir_all(dir.join("Game Dir")).unwrap();
    std::fs::write(dir.join("Game Dir/notes.txt"), "kept").unwrap();
    let out = create(&[
        "Game Dir",
        "--id",
        "night-run",
        "--look",
        "cinematic",
        "--premise",
        "a cozy fishing village",
        "--force",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let game = dir.join("Game Dir");
    let snapshot = og()
        .args([
            "inspect",
            "project",
            "--project",
            game.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    let manifest: serde_json::Value = serde_json::from_str(
        String::from_utf8_lossy(&snapshot.stdout)
            .lines()
            .last()
            .unwrap(),
    )
    .unwrap();
    let package: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo().join("packages/engine/package.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["engine"], package["version"]);
    assert_eq!(manifest["input"]["id"], "night-run");
    assert_eq!(manifest["startup"]["look"], "base/looks/night-run");
    assert_eq!(manifest["input"]["create"]["look"], "cinematic");
    assert!(game.join("content/looks/night-run.ts").is_file());
    assert_eq!(
        std::fs::read_to_string(game.join("notes.txt")).unwrap(),
        "kept"
    );

    let refused = create(&["other", "--look", "pixel", "--no-prompt"]);
    assert_eq!(refused.status.code(), Some(1), "{}", text(&refused));
    let t = text(&refused);
    assert!(
        t.contains("no look preset 'pixel'") && t.contains("cinematic"),
        "{t}"
    );
    assert!(!dir.join("other/og-project.json").exists(), "{t}");
}
