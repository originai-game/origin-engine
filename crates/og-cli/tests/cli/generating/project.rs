use super::*;

#[test]
fn typed_project_cook_refreshes_helpers_and_rejects_module_root_collisions() {
    let root = TempDir::new("og-typed-cook");
    for file in [
        "og-project.json",
        "project.ts",
        "src/main.ts",
        "lib/timing.ts",
        "lib/depth.ts",
        "content/fields/depth.ts",
        "modules/island/content/fields/slope.ts",
        "content/scenes/harbor.ts",
        "content/scenes/inland.ts",
    ] {
        let at = root.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::copy(repo().join("tests/fixtures/ts-startup").join(file), at).unwrap();
    }
    let metadata = std::fs::read(root.join("og-project.json")).unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };
    for samples in [[3.0, 11.0, -2.0, 17.0], [19.0, -7.0, 5.0, 23.0]] {
        std::fs::write(
            root.join("lib/depth.ts"),
            format!("export const samples = {samples:?};"),
        )
        .unwrap();
        let result = cook();
        assert!(result.status.success(), "{}", text(&result));
        let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        assert_eq!(
            bundle.load_field("base/fields/depth").unwrap().values,
            samples
        );
        assert_eq!(
            bundle.load_field("island/fields/slope").unwrap().values,
            [5.0, 19.0]
        );
        assert!(bundle.read("base/scenes/harbor").is_ok());
        assert!(
            bundle.read("scenes/harbor.ogt").is_err(),
            "no second output or lookup alias"
        );
        assert_eq!(
            std::fs::read(root.join("og-project.json")).unwrap(),
            metadata
        );
        // A no-change cook must retain the same observable data.
        assert!(cook().status.success());
        assert_eq!(
            og_cook::runtime::Bundle::open(&root.join("cooked"))
                .unwrap()
                .load_field("base/fields/depth")
                .unwrap()
                .values,
            samples
        );
    }
    let project_path = root.join("project.ts");
    let project = std::fs::read_to_string(&project_path).unwrap();
    // Reject the declarations before lookup, even when neither spelling exists.
    for (first, second) in [
        ("modules/absent", "MODULES/ABSENT"),
        ("MODULES/ABSENT", "modules/absent"),
    ] {
        std::fs::write(
            &project_path,
            project.replace(
                "root: \"modules/island\" }",
                &format!("root: \"{first}\" }}, {{ id: \"other\", root: \"{second}\" }}"),
            ),
        )
        .unwrap();
        let collision = cook();
        assert!(
            !collision.status.success(),
            "catalogue silently preferred a source"
        );
        assert!(
            text(&collision).contains("module roots collide after case folding"),
            "{}",
            text(&collision)
        );
    }
}

#[test]
fn checked_project_startup_is_fresh_and_metadata_is_read_only() {
    use serde_json::json;
    let root = TempDir::new("og-project-startup");
    let write = |file: &str, text: &str| {
        let at = root.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    };
    let metadata = "{\n  \"engine\": \"0.1.3\"\n}\n";
    write("og-project.json", metadata);
    write("project.ogt", "THIS MUST NOT BE PARSED");
    write("src/main.ts", "throw new Error('GAME_EXECUTED');");
    write("lib/timing.ts", "export const timing = {tick:30, seed:83};");
    write(
        "content/scenes/harbor.ts",
        "import {file} from '@origingame/engine/author';export default file.scene({entities:[]});",
    );
    write(
        "content/scenes/inland.ts",
        "import {file} from '@origingame/engine/author';export default file.scene({entities:[]});",
    );
    write(
        "content/looks/harbor.ts",
        "import {file} from '@origingame/engine/author';export default file.look({});",
    );
    write(
        "content/dialogue/arrival.ts",
        "import {file} from '@origingame/engine/author';export default file.dialogue({name:'arrival',start:'Start',nodes:[{id:'Start',steps:[{kind:'line',id:'welcome',text:{key:'arrival.welcome'}}]}]});",
    );
    let source = "import {defineProject,ref} from '@origingame/engine/author';\nimport {timing} from './lib/timing.ts';\nexport default defineProject({name:'港口',look:ref('base/looks/harbor'),id:'startup',entry:'src/main.ts',...timing,saveVersion:4,scene:'harbor',scenes:{harbor:ref('base/scenes/harbor'),inland:ref('base/scenes/inland')},create:{form:'2.5d'},publish:{out:'export',fit:'letterbox',aspect:'4:3',dprCap:1.5,loading:{color:'#10202b'}},flow:{source:ref('base/dialogue/arrival'),screen:'game'}});\n";
    write("project.ts", source);
    let snapshot = || {
        og().args(["inspect", "project", "--project", "src", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let first = snapshot();
    assert!(first.status.success(), "{}", text(&first));
    let value = terminal_json(&first);
    assert_eq!(value["input"]["name"], "港口");
    assert_eq!(value["engine"], "0.1.3");
    assert_eq!(value["input"]["id"], "startup");
    assert_eq!(
        value["startup"],
        json!({
            "name":"港口","tick":30,"seed":83,"saveVersion":4,"scene":"harbor",
            "scenes":{"harbor":"base/scenes/harbor","inland":"base/scenes/inland"},
            "profile":"3d","loading":{"color":"#10202b"},"look":"base/looks/harbor",
            "flow":{"dialogue":"base/dialogue/arrival","screen":"game"}
        })
    );
    assert_eq!(
        value["publish"],
        json!({"fit":"letterbox","aspect":"4:3","dprCap":1.5,"loading":{"color":"#10202b"}})
    );
    let dependencies = value["dependencies"].as_array().unwrap();
    for file in ["og-project.json", "project.ts", "lib/timing.ts"] {
        assert!(dependencies.contains(&json!(file)), "{value}");
    }
    assert!(value.get("name").is_none());
    assert!(value.get("id").is_none());
    assert!(value["input"].get("engine").is_none());
    assert_eq!(
        value["input"]["look"],
        json!({"$ogRef":"base/looks/harbor"})
    );
    assert_eq!(
        std::fs::read_to_string(root.join("og-project.json")).unwrap(),
        metadata
    );
    write("lib/timing.ts", "export const timing = {tick:24, seed:0};");
    let changed = snapshot();
    assert!(changed.status.success(), "{}", text(&changed));
    let changed = terminal_json(&changed);
    assert_eq!(changed["startup"]["tick"], 24);
    assert_eq!(changed["startup"]["seed"], 0);
    write(
        "content/scenes/harbor.ts",
        "import {file} from '@origingame/engine/author';export default file.prefab({entity:{name:'harbor'}});",
    );
    let wrong_kind = snapshot();
    assert!(!wrong_kind.status.success());
    assert!(
        text(&wrong_kind).contains("expected scene, got prefab"),
        "{}",
        text(&wrong_kind)
    );
    std::fs::remove_file(root.join("content/scenes/harbor.ts")).unwrap();
    let missing = snapshot();
    assert!(!missing.status.success());
    assert!(
        text(&missing).contains("no scanned scene output"),
        "{}",
        text(&missing)
    );
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'startup',id:'startup',entry:'src/main.ts'});",
    );
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    let minimal = snapshot();
    assert!(minimal.status.success(), "{}", text(&minimal));
    let minimal = terminal_json(&minimal);
    assert_eq!(minimal["startup"], json!({"profile":"3d"}));
    write(
        "project.ts",
        &source.replace("entry:'src/main.ts'", "entry:'src/main.ts',engine:'0.9.0'"),
    );
    let duplicate = snapshot();
    assert!(!duplicate.status.success());
    assert!(text(&duplicate).contains("engine"), "{}", text(&duplicate));
    write("og-project.json", "{invalid");
    let malformed = snapshot();
    assert!(!malformed.status.success());
    assert!(
        text(&malformed).contains("project_metadata_invalid"),
        "{}",
        text(&malformed)
    );
}

#[test]
fn project_types_refresh_without_merging_module_roles() {
    let root = TempDir::new("og-project-types");
    let write = |file: &str, text: &str| {
        let at = root.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    };
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        &format!(
            "import {{defineProject}} from '@origingame/engine/author'; export default defineProject({});",
            serde_json::json!({"name":"Fixture","id":"types","entry":"src/main.ts",
        "schemas":["src/schema/base.ts","modules/north/src/schema/local.ts"],
        "modules":[{"id":"north","root":"modules/north","dependsOn":["base"]}]})
        ),
    );
    write("src/main.ts", "throw new Error('GAME_EXECUTED');");
    write(
        "src/schema/base.ts",
        "import {defineComponent,u32} from '@origingame/engine/schema'; export const Base=defineComponent('game.Base',{hp:u32(83)});",
    );
    let local = "import {defineComponent,f32} from '@origingame/engine/schema'; export const Local=defineComponent('north.Local',{power:f32(7)});";
    write("modules/north/src/schema/local.ts", local);
    // Unified check also validates captured content; only game execution is
    // forbidden here. Each content module still gets isolated record types.
    let base = "import {file} from '@origingame/engine/author'; export default file.scene({entities:[{name:'base',components:{'game.Base':{hp:11}}}]});";
    write("content/main.ts", base);
    let north = "import {file} from '@origingame/engine/author'; export default file.scene({entities:[{name:'north',components:{'game.Base':{hp:3},'north.Local':{power:13}}}]});";
    write("modules/north/content/main.ts", north);
    // A deliberately broad user include must not combine both generated
    // augmentations. Each generated module config isolates its declarations.
    write(
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","module":"ESNext","moduleResolution":"Bundler","strict":true,"noEmit":true,"allowImportingTsExtensions":true},"include":["**/*.ts",".og/types/**/*.d.ts"]}"#,
    );
    let check = || {
        og().args(["check", "--json"])
            .current_dir(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };
    let positive = check();
    assert!(positive.status.success(), "{}", text(&positive));
    write(
        "tools/archive.ts",
        "const separateTool: number = 'not game code';",
    );
    write(
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","module":"ESNext","moduleResolution":"Bundler","strict":true,"noEmit":true,"allowImportingTsExtensions":true},"include":["src/**/*.ts",".og/types/**/*.d.ts"]}"#,
    );
    let scoped = check();
    assert!(scoped.status.success(), "{}", text(&scoped));
    write(
        "content/main.ts",
        &base.replace("'game.Base':{hp:11}", "'north.Local':{power:11}"),
    );
    let leaked = check();
    assert!(!leaked.status.success(), "base acquired north's records");
    let report = String::from_utf8_lossy(&leaked.stdout)
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|event| event["event"] == "check")
        .unwrap_or_else(|| panic!("no check report: {}", text(&leaked)));
    assert!(
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["message"].as_str().unwrap().contains("north.Local")),
        "{}",
        text(&leaked)
    );
    write("content/main.ts", base);
    write(
        "modules/north/src/schema/local.ts",
        &local.replace("power:", "strength:"),
    );
    let stale = check();
    assert!(
        !stale.status.success(),
        "a schema edit left stale author types"
    );
    assert!(text(&stale).contains("power"), "{}", text(&stale));
    write(
        "modules/north/content/main.ts",
        &north.replace("power:", "strength:"),
    );
    let refreshed = check();
    assert!(refreshed.status.success(), "{}", text(&refreshed));
}
