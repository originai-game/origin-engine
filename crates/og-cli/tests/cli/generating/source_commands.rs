use super::*;

/// The author loop persists defining literals, refuses computed values and
/// invalid schemas without writing, and keeps source locations out of publish.
#[test]
fn source_commands_generate_and_edit_checked_declarations() {
    use serde_json::json;
    let root = TempDir::new("og-source-commands");
    let caller = TempDir::new("og-source-caller");
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'source',id:'source',entry:'src/main.ts',schemas:['src/schema/records.ts']});",
    );
    write("src/main.ts", "export default {};\n");
    write(
        "src/schema/records.ts",
        "import * as s from '@origingame/engine/schema';export const Stats=s.defineComponent('Stats',{weight:s.f32()});",
    );
    let call = |args: &[&str]| og().args(args).current_dir(&root).output().unwrap();
    let outside = |args: &[&str]| {
        og().args(args)
            .args(["--project", root.to_str().unwrap()])
            .current_dir(&caller)
            .output()
            .unwrap()
    };
    // Registering look/style content never selects a default, including when
    // a default already exists or --force replaces an existing declaration.
    for (kind, factory, pointer, data) in [
        ("look", "look", "/look", json!({})),
        (
            "style",
            "theme",
            "/ui/pack",
            json!({"shape":"round","type":"bubble"}),
        ),
    ] {
        let before = std::fs::read(root.join("project.ts")).unwrap();
        let out = call(&["add", kind, "spare", "--value", &data.to_string(), "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(std::fs::read(root.join("project.ts")).unwrap(), before);
        let id = format!("base/{kind}s/spare");
        assert_eq!(terminal_json(&out)["ids"], json!([id]));
        let out = call(&[
            "add",
            kind,
            "selected",
            "--value",
            &data.to_string(),
            "--activate",
            "--json",
        ]);
        assert!(out.status.success(), "{}", text(&out));
        let selected = std::fs::read(root.join("project.ts")).unwrap();
        let out = call(&[
            "add",
            kind,
            "spare",
            "--value",
            &data.to_string(),
            "--force",
            "--json",
        ]);
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(std::fs::read(root.join("project.ts")).unwrap(), selected);
        let out = call(&[
            "add",
            kind,
            "replacement",
            "--value",
            &data.to_string(),
            "--activate",
            "--json",
        ]);
        assert!(out.status.success(), "{}", text(&out));
        let project = std::fs::read_to_string(root.join("project.ts")).unwrap();
        assert_eq!(
            og_cook::cook::generator::source::Source::new("project.ts", &project)
                .field(pointer)
                .unwrap()
                .value,
            Some(json!({"$ogRef":format!("base/{kind}s/replacement")}))
        );
        let file = format!("content/{kind}s/spare.ts");
        let source = std::fs::read_to_string(root.join(&file)).unwrap();
        assert_eq!(
            og_cook::cook::generator::source::Source::new(&file, &source)
                .content_kind()
                .unwrap(),
            factory
        );
    }
    // A look that extends a built-in one does not touch project.ts.
    let selected = std::fs::read(root.join("project.ts")).unwrap();
    let out = call(&["add", "look", "dungeon", "--extends", "cartoon", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(std::fs::read(root.join("project.ts")).unwrap(), selected);
    for (id, kind, data) in [
        (
            "base/pieces/marker",
            "prefab",
            json!({"entity":{"name":"marker","components":{"Stats":{"weight":2}},"children":[{"name":"leaf","components":{"Stats":{"weight":4}}}]}}),
        ),
        (
            "base/room",
            "scene",
            json!({"entities":[{"name":"placed","prefab":{"$ogRef":"base/pieces/marker"}}]}),
        ),
    ] {
        let out = call(&[
            "add",
            "content",
            id,
            kind,
            "--value",
            &data.to_string(),
            "--json",
        ]);
        assert!(out.status.success(), "{}", text(&out));
        let again = call(&[
            "add",
            "content",
            id,
            kind,
            "--value",
            &data.to_string(),
            "--json",
        ]);
        assert!(!again.status.success(), "overwrote declaration");
    }
    let out = call(&[
        "inspect",
        "prefab",
        "base/pieces/marker",
        "--project",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let inspected = terminal_json(&out);
    assert_eq!(inspected["tree"]["components"]["Stats"]["weight"], 2);
    assert_eq!(
        inspected["tree"]["children"][0]["components"]["Stats"]["weight"],
        4
    );
    assert_eq!(
        inspected["tree"]["origins"][0]["source"],
        "base/pieces/marker"
    );
    assert_eq!(
        inspected["tree"]["sites"]["Stats.weight"]["file"],
        "content/pieces/marker.ts"
    );
    write(
        "content/preview.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.scene({entities:[{name:'preview',prefab:ref('base/pieces/marker'),edits:[{kind:'override',path:'leaf',components:{Stats:{weight:6}}},{kind:'override',path:'gone',components:{Stats:{weight:9}}}]}]});",
    );
    let out = call(&[
        "inspect",
        "prefab",
        "base/pieces/marker",
        "--scene",
        "base/preview",
        "--instance",
        "preview",
        "--project",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let inspected = terminal_json(&out);
    let child = &inspected["tree"]["children"][0];
    assert_eq!(child["components"]["Stats"]["weight"], 6);
    assert_eq!(child["origins"][0]["source"], "base/preview override");
    assert_eq!(child["sites"]["Stats.weight"]["file"], "content/preview.ts");
    assert_eq!(child["link"]["prefab"], "base/pieces/marker");
    assert_eq!(inspected["orphans"][0]["node"], "gone");
    std::fs::remove_file(root.join("content/preview.ts")).unwrap();
    // External --from resolves at the caller; the destination stays project-relative.
    std::fs::write(caller.join("source.ts"), "export default {};\n").unwrap();
    let out = outside(&[
        "add",
        "source",
        "src/levels/second.ts",
        "--from",
        "source.ts",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["add", "test", "tests/nested/start.og.ts", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(root.join("src/levels/second.ts").is_file());
    assert!(root.join("tests/nested/start.og.ts").is_file());
    // A syntactically valid source must pass the existing TypeScript gate,
    // including when --force would otherwise replace a working source.
    write(
        "rejected.txt",
        "export const count: number = 'not a number';\n",
    );
    let out = call(&[
        "add",
        "source",
        "src/rejected.ts",
        "--from",
        "rejected.txt",
        "--json",
    ]);
    assert!(
        !out.status.success(),
        "accepted an ill-typed source: {}",
        text(&out)
    );
    assert!(!root.join("src/rejected.ts").exists());
    let second = std::fs::read(root.join("src/levels/second.ts")).unwrap();
    let out = call(&[
        "add",
        "source",
        "src/levels/second.ts",
        "--from",
        "rejected.txt",
        "--force",
        "--json",
    ]);
    assert!(
        !out.status.success(),
        "accepted an ill-typed replacement: {}",
        text(&out)
    );
    assert_eq!(
        std::fs::read(root.join("src/levels/second.ts")).unwrap(),
        second
    );
    let out = call(&["add", "server", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(terminal_json(&out)["wired"], json!(["project.ts/server"]));
    assert!(!root.join("server/db.ts").exists());
    write(
        "rpc.txt",
        "import { server } from '@origingame/engine/server-client';\nimport type { World } from '@origingame/engine';\nexport const player = (world: World) => server.query(world, 'player.get', {});\n",
    );
    let out = call(&[
        "add",
        "source",
        "src/player.ts",
        "--from",
        "rpc.txt",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let project = std::fs::read(root.join("project.ts")).unwrap();
    let main = std::fs::read(root.join("server/main.ts")).unwrap();
    let out = call(&["add", "server", "--db", "--json"]);
    assert!(!out.status.success(), "overwrote an existing server");
    assert!(!root.join("server/db.ts").exists());
    assert_eq!(std::fs::read(root.join("project.ts")).unwrap(), project);
    let out = call(&[
        "add",
        "source",
        "server/main.ts",
        "--from",
        "rejected.txt",
        "--force",
        "--json",
    ]);
    assert!(!out.status.success(), "accepted an ill-typed server source");
    assert_eq!(std::fs::read(root.join("server/main.ts")).unwrap(), main);
    let out = call(&[
        "add",
        "source",
        "server/helpers/extra.ts",
        "--from",
        "src/main.ts",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["rm", "server/helpers/extra.ts", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["rm", "server/contract.ts", "--json"]);
    assert!(
        !out.status.success(),
        "removed a referenced server contract"
    );
    assert_eq!(terminal_json(&out)["code"], "in_use");
    let out = call(&["add", "server", "--db", "--force", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let snapshot = call(&["inspect", "project", "--json"]);
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    assert_eq!(
        terminal_json(&snapshot)["input"]["server"],
        json!({
            "entry":"server/main.ts", "contract":"server/contract.ts", "db":"server/db.ts"
        })
    );
    assert!(root.join("server/db.ts").is_file());
    let out = call(&["rm", "src/player.ts", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["set", "project", "/server", "--unset", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["rm", "server/", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!root.join("server").exists());
    // Custom stages consume project ui.layout, not a nonexistent layout prop.
    // The literal screen registry (`src/screens.tsx`) is the screen routing contract.
    write(
        "src/ui.tsx",
        "import type { World } from '@origingame/engine';\nexport function showScreen(_w: World, _view: string) {}\n",
    );
    write(
        "src/screens.tsx",
        "import type { UiChild } from '@origingame/engine/ui';\nexport default {} as Record<string, () => UiChild>;\n",
    );
    for (kind, name, layout) in [
        ("hud", "custom-overlay", "@layouts/corners"),
        ("screen", "custom-journal", "@layouts/corners"),
    ] {
        let out = call(&["add", kind, name, "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let snapshot = call(&["inspect", "project", "--json"]);
        assert!(snapshot.status.success(), "{}", text(&snapshot));
        assert_eq!(terminal_json(&snapshot)["input"]["ui"]["layout"], layout);
    }
    let hud = std::fs::read_to_string(root.join("src/ui/hud/custom-overlay.tsx")).unwrap();
    assert!(hud.contains("<HudStage />") && hud.contains("layer: 'hud'"));
    let screen = std::fs::read_to_string(root.join("src/ui/screens/custom-journal.tsx")).unwrap();
    assert!(screen.contains("<ScreenStage screen=\"custom-journal\" />"));
    let snapshot = call(&["inspect", "project", "--json"]);
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    assert_eq!(
        terminal_json(&snapshot)["input"]["screens"]["custom-journal"],
        "0:show:custom-journal"
    );
    let out = call(&["set", "project", "/ui/layout", "--unset", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["add", "screen", "custom-codex", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let snapshot = call(&["inspect", "project", "--json"]);
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    assert_eq!(
        terminal_json(&snapshot)["input"]["ui"]["layout"],
        "@layouts/standard"
    );
    // Ejecting/wiring a built-in screen with onBack wires showScreen(world, 'playing').
    let out = call(&[
        "add",
        "screen",
        "settings-copy",
        "--builtin",
        "SettingsPanel",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let routes = std::fs::read_to_string(root.join("src/screens.tsx")).unwrap();
    assert!(
        routes.contains("showScreen as")
            && routes.contains("'playing')")
            && routes.contains("onBack="),
        "expected showScreen + onBack wiring in screens.tsx, got:\n{routes}"
    );
    // Restore no explicit selection for the layout authoring checks below.
    let out = call(&["set", "project", "/ui/layout", "--unset", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let out = call(&["add", "layout", "@layouts/editorial", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let event = terminal_json(&out);
    assert_eq!(event["kind"], "layout");
    assert_eq!(event["wired"], json!(["project.ts/ui/layout"]));
    assert_eq!(event["cooked"], true);
    let snapshot = call(&["inspect", "project", "--json"]);
    assert!(snapshot.status.success(), "{}", text(&snapshot));
    assert_eq!(
        terminal_json(&snapshot)["input"]["ui"]["layout"],
        json!({"$ogRef":"base/layouts/editorial"})
    );
    assert!(root.join("content/layouts/editorial.ts").is_file());
    let project = std::fs::read(root.join("project.ts")).unwrap();
    let out = call(&[
        "add",
        "layout",
        "@layouts/corners",
        "--into",
        "src/ui/composition.tsx",
        "--json",
    ]);
    assert!(
        !out.status.success(),
        "accepted --into for a spatial layout"
    );
    assert!(text(&out).contains("--into"), "{}", text(&out));
    assert!(!root.join("content/layouts/corners.ts").exists());
    assert_eq!(std::fs::read(root.join("project.ts")).unwrap(), project);
    std::fs::write(
        caller.join("input.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="#c84020"/></svg>"##,
    ).unwrap();
    let out = outside(&["add", "asset", "input.svg", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let event = terminal_json(&out);
    assert_eq!(event["ids"], json!(["base/imports/input"]));
    let out = call(&[
        "mv",
        "assets/imports/input.svg",
        "assets/imports/renamed.svg",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(
        std::fs::read_to_string(root.join("content/imports/input.ts"))
            .unwrap()
            .contains("assets/imports/renamed.svg")
    );
    let out = call(&["rm", "assets/imports/renamed.svg", "--json"]);
    assert!(!out.status.success(), "removed a declared raw asset");
    let refusal = terminal_json(&out);
    assert_eq!(refusal["code"], "in_use");
    assert_eq!(refusal["referencedBy"], json!(["content/imports/input.ts"]));
    let out = call(&[
        "rm",
        "base/imports/input",
        "assets/imports/renamed.svg",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!root.join("content/imports/input.ts").exists());
    assert!(!root.join("assets/imports/renamed.svg").exists());
    let out = call(&[
        "set",
        "base/room",
        "placed",
        "Stats",
        "weight",
        "7",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let event = terminal_json(&out);
    assert_eq!(event["kind"], "set");
    assert_eq!(event["files"], json!(["content/pieces/marker.ts"]));
    assert_eq!(event["cooked"], true);
    let source = std::fs::read(root.join("content/pieces/marker.ts")).unwrap();
    let invalid = call(&[
        "set",
        "base/room",
        "placed",
        "Stats",
        "weight",
        "\"heavy\"",
        "--json",
    ]);
    assert!(!invalid.status.success(), "{}", text(&invalid));
    assert_eq!(
        std::fs::read(root.join("content/pieces/marker.ts")).unwrap(),
        source
    );
    // Batch edits share one validation/rollback boundary, including project.ts.
    let project_source = std::fs::read(root.join("project.ts")).unwrap();
    std::fs::write(
        caller.join("batch.json"),
        json!([
            {"id":"project","path":"/seed","value":42},
            {"id":"base/pieces/marker","path":"/entity/components/Stats/weight","value":"heavy"}
        ])
        .to_string(),
    )
    .unwrap();
    let out = outside(&["set", "--batch", "batch.json", "--json"]);
    assert!(!out.status.success(), "{}", text(&out));
    assert_eq!(
        std::fs::read(root.join("project.ts")).unwrap(),
        project_source
    );
    assert_eq!(
        std::fs::read(root.join("content/pieces/marker.ts")).unwrap(),
        source
    );
    std::fs::write(
        caller.join("batch.json"),
        json!([
            {"id":"project","path":"/seed","value":42},
            {"id":"base/pieces/marker","path":"/entity/components/Stats/weight","value":8}
        ])
        .to_string(),
    )
    .unwrap();
    let out = outside(&["set", "--batch", "batch.json", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let event = terminal_json(&out);
    assert_eq!(
        event["files"],
        json!(["content/pieces/marker.ts", "project.ts"])
    );
    let out = call(&["set", "project", "/seed", "--unset", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let project_text = std::fs::read_to_string(root.join("project.ts")).unwrap();
    assert_eq!(
        og_cook::cook::generator::source::Source::new("project.ts", &project_text)
            .field("/seed")
            .unwrap()
            .value,
        None
    );
    let out = call(&["mv", "base/pieces/marker", "base/pieces/moved", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!root.join("content/pieces/marker.ts").exists());
    assert!(
        std::fs::read_to_string(root.join("content/room.ts"))
            .unwrap()
            .contains("base/pieces/moved")
    );
    let out = call(&["rm", "base/pieces/moved", "--json"]);
    assert!(!out.status.success(), "{}", text(&out));
    let refusal = terminal_json(&out);
    assert_eq!(refusal["code"], "in_use");
    assert_eq!(refusal["referencedBy"], json!(["content/room.ts"]));
    // A computed loader alone keeps matching content live, independent of the
    // spelling of its imported binding. Escaped loaders can address any ID.
    let room_source = std::fs::read_to_string(root.join("content/room.ts")).unwrap();
    write(
        "content/room.ts",
        "import {file} from '@origingame/engine/author'; export default file.scene({entities:[]});",
    );
    for (imports, use_loader, prefix) in [
        (
            "import {og as engine} from '@origingame/engine';",
            "engine.load.prefab(world, `base/pieces/${selection}`);",
            "base/pieces/",
        ),
        (
            "import * as engine from '@origingame/engine';",
            "engine.og.load.prefab(world, `base/pieces/${selection}`);",
            "base/pieces/",
        ),
        // Unreflected loader methods cannot establish a safe path-argument
        // position; keep the namespace live rather than silently ignoring it.
        (
            "import {og as engine} from '@origingame/engine';",
            "engine.load.model(world, `base/models/${selection}`);",
            "",
        ),
        (
            "import {og as engine} from '@origingame/engine';",
            "const load = engine.load.prefab; load(world, selection);",
            "",
        ),
        (
            "import {og as engine} from '@origingame/engine';",
            "const {prefab} = engine.load; prefab(world, selection);",
            "",
        ),
        (
            "import * as engine from '@origingame/engine';",
            "const api = engine.og; api.load.prefab(world, selection);",
            "",
        ),
        (
            "import {og as engine} from '@origingame/engine';",
            "const api = engine; api.load.prefab(world, selection);",
            "",
        ),
    ] {
        let code = format!(
            "{imports}\ndeclare const world: any; declare const selection: string;\n{use_loader}\n"
        );
        let refs =
            og_cook::cook::ts_refs::parse(std::path::Path::new("src/loads.ts"), &code).unwrap();
        assert_eq!(
            refs.computed
                .iter()
                .map(|c| c.prefix.as_str())
                .collect::<Vec<_>>(),
            vec![prefix],
            "{code}"
        );
        write("src/loads.ts", &code);
        let out = call(&["rm", "base/pieces/moved", "--json"]);
        assert!(!out.status.success(), "{code}: {}", text(&out));
        let refusal = terminal_json(&out);
        assert_eq!(refusal["code"], "in_use", "{code}");
        assert_eq!(refusal["referencedBy"], json!(["src/loads.ts"]), "{code}");
        assert!(root.join("content/pieces/moved.ts").exists());
    }
    write("content/room.ts", &room_source);
    for code in [
        "import {og as engine} from '@origingame/engine'; function local(engine: any) { engine.load.prefab(world, `base/pieces/${selection}`); }",
        "import * as engine from '@origingame/engine'; function local(engine: any) { engine.og.load.prefab(world, `base/pieces/${selection}`); }",
        "const og = {load: {prefab: (...args: any[]) => {}}}; og.load.prefab(world, `base/pieces/${selection}`);",
        "import type {og as engine} from '@origingame/engine'; engine.load.prefab(world, `base/pieces/${selection}`);",
        "import {og as engine} from './other'; engine.load.prefab(world, `base/pieces/${selection}`);",
        "import {og as engine} from '@origingame/engine'; engine.world.create();",
    ] {
        let refs =
            og_cook::cook::ts_refs::parse(std::path::Path::new("src/loads.ts"), code).unwrap();
        assert!(refs.computed.is_empty(), "{code}");
        write("src/loads.ts", code);
        let out = call(&["rm", "base/pieces/moved", "--json"]);
        assert!(!out.status.success(), "{}", text(&out));
        assert_eq!(
            terminal_json(&out)["referencedBy"],
            json!(["content/room.ts"]),
            "{code}"
        );
    }
    std::fs::remove_file(root.join("src/loads.ts")).unwrap();
    let moved_source = std::fs::read_to_string(root.join("content/pieces/moved.ts")).unwrap();
    let out = call(&["rm", "base/pieces/moved", "--force", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let removal = terminal_json(&out);
    assert_eq!(removal["ok"], true);
    assert_eq!(removal["cooked"], false);
    assert_eq!(removal["validated"], false);
    assert!(!removal["diagnostics"].as_array().unwrap().is_empty());
    assert!(!root.join("content/pieces/moved.ts").exists());
    assert!(
        og_cook::cook::assets::Index::read(&root)
            .unwrap()
            .assets
            .is_empty()
    );
    // Restore the identity used by the provenance checks below.
    write("content/pieces/moved.ts", &moved_source);
    let out = call(&["mv", "base/pieces/moved", "base/pieces/marker", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    write(
        "content/computed.ts",
        "import {file} from '@origingame/engine/author';\nexport default file.scene({entities:[{name:'computed',components:{Stats:{weight:2+3}}}]});\n",
    );
    let source = std::fs::read(root.join("content/computed.ts")).unwrap();
    let out = call(&[
        "set",
        "base/computed",
        "computed",
        "Stats",
        "weight",
        "9",
        "--json",
    ]);
    assert!(!out.status.success(), "{}", text(&out));
    let diagnostic = terminal_json(&out);
    assert_eq!(diagnostic["code"], "computed-source");
    assert_eq!(diagnostic["file"], "content/computed.ts");
    assert_eq!(diagnostic["line"], 2);
    assert_eq!(
        std::fs::read(root.join("content/computed.ts")).unwrap(),
        source
    );
    for publish in [false, true] {
        let report = og_cook::cook_project(
            &root,
            &og_cook::CookOptions {
                publish,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let bytes = bundle.read("base/room").unwrap();
        let blob = bundle
            .blob::<og_cook::format::Scene>("base/room", &bytes)
            .unwrap();
        if publish {
            assert!(blob.raw("sources").is_err());
        }
    }
}
