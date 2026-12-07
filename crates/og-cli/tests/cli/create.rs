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
            "--look",
            "pixel",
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
    // One public creation path exercises the starter UI flow, including
    // repeated Start Game restores and the first pause after the rewind. A
    // pad sees no Pause button in play: Start pausing it shows play began,
    // and Back from the settings opened over the pause returns to it.
    let run = og()
                .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
                .env("OG_RENDERER", "none")
                .args(["run", dir.join(command).to_str().unwrap(), "--headless", "--json", "--commands",
                    "0.1:expect:ui:text:=Start Game;0.2:gamepad:a;0.25:gamepad:-;0.8:intent:GameCommand:{\"action\":\"show\",\"value\":\"title\"};1.0:intent:GameCommand:{\"action\":\"start\",\"value\":\"\"};1.6:gamepad:start;1.65:gamepad:-;1.9:expect:ui:text:=Paused;2.0:gamepad:a;2.05:gamepad:-;2.4:gamepad:start;2.45:gamepad:-;2.7:gamepad:down;2.75:gamepad:-;2.9:gamepad:a;2.95:gamepad:-;3.2:expect:ui:text:=Settings;3.3:gamepad:b;3.35:gamepad:-;3.6:expect:ui:text:=Paused;3.7:quit"])
                .output()
                .unwrap();
    assert!(run.status.success(), "{}", text(&run));
    assert!(text(&run).contains("\"passed\":4"), "{}", text(&run));
    // A local --ticks budget counts executed steps, not the restored
    // world's clock. Start Game at 1s restores tick 0 in step 61;
    // after 120 steps the world is at tick 59, not tick 120.
    let bounded = og()
        .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
        .env("OG_RENDERER", "none")
        .args([
            "run",
            dir.join(command).to_str().unwrap(),
            "--headless",
            "--json",
            "--ticks",
            "120",
            "--commands",
            "1:intent:GameCommand:{\"action\":\"start\",\"value\":\"\"};3:quit",
        ])
        .output()
        .unwrap();
    assert!(bounded.status.success(), "{}", text(&bounded));
    let stdout = String::from_utf8_lossy(&bounded.stdout);
    let summary: serde_json::Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(summary["tick"], 59, "{}", text(&bounded));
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
        "neon-run",
        "--look",
        "neon",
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
    assert_eq!(manifest["input"]["id"], "neon-run");
    assert_eq!(manifest["startup"]["look"], "base/looks/neon-run");
    assert_eq!(manifest["input"]["create"]["look"], "neon");
    // At creation, a look pairs its default Style Kit (`@styles/<uiStyle>`) and seed colours in project.ts.
    assert_eq!(manifest["startup"]["ui"]["pack"], "@styles/scifi-holo");
    assert_eq!(manifest["startup"]["ui"]["seeds"]["primary"], "#36f1ff");
    assert!(game.join("content/looks/neon-run.ts").is_file());
    assert_eq!(
        std::fs::read_to_string(game.join("notes.txt")).unwrap(),
        "kept"
    );

    let refused = create(&["other", "--look", "no-such-look", "--no-prompt"]);
    assert_eq!(refused.status.code(), Some(1), "{}", text(&refused));
    let t = text(&refused);
    assert!(
        t.contains("no look preset 'no-such-look'") && t.contains("neon"),
        "{t}"
    );
    assert!(!dir.join("other/og-project.json").exists(), "{t}");
}
