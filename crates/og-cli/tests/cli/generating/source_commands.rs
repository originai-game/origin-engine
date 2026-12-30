use super::*;
use serde_json::{Value, json};

#[test]
fn find_and_apply_runnable_hud_control() {
    let root = TempDir::new("og-apply-ui");
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(
        root.join("project.ts"),
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'counter',id:'counter',entry:'src/main.ts'});",
    )
    .unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    let run = |args: &[&str]| {
        let out = og()
            .args(args)
            .arg("--json")
            .current_dir(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .env("OG_API_INDEX", repo().join(og_idl::API_INDEX_PATH))
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", text(&out));
        terminal_json(&out)
    };
    let list = run(&["api", "find", "selectable", "list"]);
    assert_eq!(list["entries"][0]["name"], "Listbox");
    // A field, or a kind, of a content file is told by the files it is written in.
    for (word, place) in [
        ("ring", "file:vfx/ring"),
        ("seed", "file:vfx/emitter"),
        ("fill", "file:vfx/flipbook"),
    ] {
        let found = run(&["api", "find", word]);
        let places = found["writtenIn"].as_array().unwrap();
        assert!(places.iter().any(|p| p == place), "{word}: {places:?}");
    }
    // A field is found by its name said in words, among others too, and shown by what is found.
    for (words, field) in [
        ("contact shadow", "og.RenderSettings/contactShadows"),
        ("motion blur", "og.PostEffects/motionBlur"),
        ("clear coat car paint", "StandardMaterialDesc/clearcoat"),
        ("clear coat car paint", "StandardMaterialDesc/carPaint"),
        ("how to turn off motion blur", "og.PostEffects/motionBlur"),
    ] {
        let found = run(&["api", "find", words]);
        let first = &found["entries"].as_array().unwrap()[..6];
        assert!(
            first.iter().any(|e| e["name"] == field),
            "{words}: {first:?}"
        );
        let shown = run(&["api", "show", field]);
        let text = shown["entries"][0]["text"].as_str().unwrap();
        assert!(text.contains(field.rsplit('/').next().unwrap()), "{text}");
    }
    // An entry of that very name still leads.
    let named = run(&["api", "find", "follow", "camera"]);
    assert_eq!(named["entries"][0]["name"], "og.FollowCamera");
    let list = run(&["api", "show", "Listbox"]);
    let body = list["entries"][0]["text"].as_str().unwrap();
    assert!(body.contains("Listbox.Item") && body.contains("`onValueChange?`"));
    // A type tabled in another entry, and a control's props, are found by name.
    for (name, holder, field) in [
        ("ScreenRule", "defineScreenStack", "lock?"),
        ("SliderProps", "Slider", "onValueChange?"),
        ("PlaytestDesc", "PlaytestDesc", "commands"),
        (
            "ScatterField",
            "file:scatter",
            "metres to its nearest river",
        ),
    ] {
        let shown = run(&["api", "show", name]);
        let entries = shown["entries"].as_array().unwrap();
        assert!(
            entries
                .iter()
                .any(|e| e["name"] == holder
                    && e["text"].as_str().is_some_and(|t| t.contains(field))),
            "og api show {name}: {shown}"
        );
    }
    // Asked how a HUD should look, the answer is where its design starts.
    for words in ["hud art direction", "game ui look"] {
        let found = run(&["api", "find", words]);
        assert_eq!(found["entries"][0]["name"], "Skin", "{found}");
    }
    let found = run(&["api", "find", "generate", "hud", "controls"]);
    assert!(
        found["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["name"] == "apply-ui"
                && row["summary"].as_str().unwrap().contains("og apply")),
        "{found}"
    );
    let shown = run(&["api", "show", "apply-ui"]);
    let input = shown["entries"][0]["text"]
        .as_str()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("og apply --input '")?.strip_suffix('\''))
        .unwrap();
    assert_eq!(run(&["apply", "--input", input])["cooked"], true);
    let catalogue = run(&["ui", "--list"]);
    assert_eq!(catalogue["items"][0]["name"], "HudCounter");
    assert_eq!(catalogue["items"][0]["fixtures"], json!(["zero", "ten"]));
}

/// End-to-end transactional authoring via `og apply`, `og set`, `og mv`, `og rm`,
/// semantic `file.table` row addressing, dry-run, rollback, structured
/// `computed-source` diagnostics, and `og check` `OG9122` table integrity, `OG9123` name checks and
/// `OG9124` unreadable content, and `OG9125` WGSL that does not compile.
#[test]
fn apply_and_source_commands_handle_tables_scenes_assets_and_rollback() {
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
        "import * as s from '@origingame/engine/schema';\nexport const Stats=s.defineComponent('Stats',{weight:s.f32()});\nexport const Enemy=s.defineComponent('Enemy',{hp:s.i32(),loot:s.TableRow()});\nexport const Loot=s.defineComponent('Loot',{gold:s.i32()});\n",
    );

    let call = |args: &[&str]| {
        og().args(args)
            .current_dir(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };
    let outside = |args: &[&str]| {
        og().args(args)
            .args(["--project", root.to_str().unwrap()])
            .current_dir(&caller)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };

    // 1. `og apply --dry-run` plans writes without mutating disk.
    let initial_ops = json!({
        "ops": [
            {
                "op": "write",
                "path": "content/pieces/marker.ts",
                "content": "import {file} from '@origingame/engine/author';\nexport default file.prefab({entity:{name:'marker',components:{Stats:{weight:2}},children:[{name:'leaf',components:{Stats:{weight:4}}}]}});\n"
            },
            {
                "op": "write",
                "path": "content/room.ts",
                "content": "import {file,ref} from '@origingame/engine/author';\nexport default file.scene({entities:[{name:'placed',prefab:ref('base/pieces/marker')}]});\n"
            },
            {
                "op": "write",
                "path": "content/tables/loot.ts",
                "content": "import {file} from '@origingame/engine/author';\nexport default file.table({record:'Loot',rows:[{id:'pouch',values:{gold:15}}]});\n"
            },
            {
                "op": "write",
                "path": "content/tables/enemies.ts",
                "content": "import {file,ref} from '@origingame/engine/author';\nexport default file.table({record:'Enemy',rows:[{id:'goblin',values:{hp:40,loot:{table:ref('base/tables/loot'),row:'pouch'}}},{id:'orc',values:{hp:90,loot:{table:ref('base/tables/loot'),row:'pouch'}}}]});\n"
            }
        ]
    });
    let dry = call(&[
        "apply",
        "--input",
        &initial_ops.to_string(),
        "--dry-run",
        "--json",
    ]);
    assert!(dry.status.success(), "{}", text(&dry));
    let dry_val = terminal_json(&dry);
    assert_eq!(dry_val["dryRun"], true);
    assert_eq!(dry_val["cooked"], false);
    assert!(!root.join("content/tables/enemies.ts").exists());

    // 2. Commit the same multi-file batch atomically and verify cooked outputs.
    let applied = call(&["apply", "--input", &initial_ops.to_string(), "--json"]);
    assert!(applied.status.success(), "{}", text(&applied));
    let app_val = terminal_json(&applied);
    assert_eq!(app_val["ok"], true);
    assert_eq!(app_val["cooked"], true);
    assert!(root.join("content/tables/enemies.ts").is_file());

    // Duplicate write without force fails atomically.
    let dup = call(&["apply", "--input", &initial_ops.to_string(), "--json"]);
    assert!(!dup.status.success(), "overwrote existing declaration");

    // 3. `og apply` patchTable by literal row id + `og set <table> <row> <field> <json>`.
    let patch_table = json!({
        "ops": [{
            "op": "patchTable",
            "table": "base/tables/enemies",
            "row": "goblin",
            "field": "hp",
            "value": 55
        }]
    });
    let out = call(&["apply", "--input", &patch_table.to_string(), "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let enemies_src = std::fs::read_to_string(root.join("content/tables/enemies.ts")).unwrap();
    assert!(
        enemies_src.contains("hp: 55") || enemies_src.contains("hp:55"),
        "{enemies_src}"
    );

    let out = call(&["set", "base/tables/enemies", "orc", "hp", "120", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let enemies_src = std::fs::read_to_string(root.join("content/tables/enemies.ts")).unwrap();
    assert!(
        enemies_src.contains("hp: 120") || enemies_src.contains("hp:120"),
        "{enemies_src}"
    );

    // 4. `og set` scene entity component field + `inspect prefab` provenance.
    let out = call(&[
        "set",
        "base/room",
        "placed/leaf",
        "Stats",
        "weight",
        "9",
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let inspected = call(&["inspect", "prefab", "base/pieces/marker", "--json"]);
    assert!(inspected.status.success(), "{}", text(&inspected));
    let pref = terminal_json(&inspected);
    assert_eq!(
        pref["tree"]["children"][0]["components"]["Stats"]["weight"],
        9
    );

    // 5. `og apply` importAsset from outside caller cwd returns cooked dimensions.
    let svg = "<svg xmlns='http://www.w3.org/2000/svg' width='12' height='8'><rect width='12' height='8' fill='#3366cc'/></svg>";
    std::fs::write(caller.join("badge.svg"), svg).unwrap();
    let import_req = json!({
        "ops": [{
            "op": "importAsset",
            "paths": ["badge.svg"],
            "to": "base/icons"
        }]
    });
    let out = outside(&["apply", "--input", &import_req.to_string(), "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let imported = terminal_json(&out);
    assert_eq!(imported["assets"][0]["id"], "base/icons/badge");
    assert_eq!(imported["assets"][0]["kind"], "texture");
    assert_eq!(imported["assets"][0]["dimensions"], json!([12, 8]));

    // 6. Rollback on invalid TypeScript/check error preserves existing file bytes.
    let before_enemies = std::fs::read_to_string(root.join("content/tables/enemies.ts")).unwrap();
    let bad_write = json!({
        "ops": [{
            "op": "write",
            "path": "content/tables/enemies.ts",
            "content": "import {file} from '@origingame/engine/author';\nexport default file.table({record:'NoSuchRecord',rows:[{id:'x',values:{}}]});\n",
            "force": true
        }]
    });
    let out = call(&["apply", "--input", &bad_write.to_string(), "--json"]);
    assert!(
        !out.status.success(),
        "invalid record should be rolled back"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("content/tables/enemies.ts")).unwrap(),
        before_enemies
    );

    // 7. Structured `computed-source` diagnostic preserved in both single and batch modes.
    write(
        "content/computed.ts",
        "import {file} from '@origingame/engine/author';\nconst base = 10;\nexport default file.table({record:'Loot',rows:[{id:'bag',values:{gold: base + 5}}]});\n",
    );
    let single_comp = call(&["set", "base/computed", "bag", "gold", "20", "--json"]);
    assert!(!single_comp.status.success());
    let sc = terminal_json(&single_comp);
    assert_eq!(sc["ok"], false);
    assert_eq!(sc["code"], "computed-source", "{sc}");
    assert_eq!(sc["file"], "content/computed.ts");
    assert!(sc["line"].as_u64().unwrap() >= 1);

    let batch_file = caller.join("batch.json");
    std::fs::write(
        &batch_file,
        json!([{"id": "base/computed", "path": "/rows/0/values/gold", "value": 20}]).to_string(),
    )
    .unwrap();
    let batch_comp = outside(&["set", "--batch", "batch.json", "--json"]);
    assert!(!batch_comp.status.success());
    let bc = terminal_json(&batch_comp);
    assert_eq!(bc["ok"], false);
    assert_eq!(bc["code"], "computed-source", "{bc}");
    assert_eq!(bc["file"], "content/computed.ts");

    // 8. `og mv` rewrites static references & `og rm` refuses in-use content unless --force.
    let out = call(&["mv", "base/pieces/marker", "base/pieces/totem", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let room = std::fs::read_to_string(root.join("content/room.ts")).unwrap();
    assert!(room.contains("base/pieces/totem"), "{room}");

    let refused_rm = call(&["rm", "base/pieces/totem", "--json"]);
    assert!(!refused_rm.status.success());
    let rm_val = terminal_json(&refused_rm);
    assert_eq!(rm_val["code"], "in_use", "{rm_val}");

    // 9. `og check --json` reports `OG9122` on duplicate row IDs and dangling TableRow references.
    write(
        "content/tables/broken.ts",
        "import {file,ref} from '@origingame/engine/author';\nexport default file.table({record:'Enemy',rows:[{id:'dup',values:{hp:10,loot:{table:ref('base/tables/loot'),row:'no-such-row'}}},{id:'dup',values:{hp:20,loot:{table:ref('base/tables/loot'),row:'pouch'}}}]});\n",
    );
    // The engine's own records are rows too, and declared nowhere.
    write(
        "content/tables/spots.ts",
        "import {file} from '@origingame/engine/author';\nexport default file.table({record:'og.Spot',rows:[{id:'gate',values:{kind:'spawn',position:[1,0,2]}}]});\n",
    );
    let checked = call(&["check", "--json"]);
    assert!(!checked.status.success(), "{}", text(&checked));
    let report = terminal_json(&checked);
    let diags = report["diagnostics"].as_array().unwrap();
    assert!(
        !diags.iter().any(|d| d["file"] == "content/tables/spots.ts"),
        "{report}"
    );
    let table_diags: Vec<&Value> = diags
        .iter()
        .filter(|d| d["code"] == 9122 || d["code"] == "OG9122")
        .collect();
    assert!(
        table_diags.len() >= 2,
        "expected duplicate row id + dangling TableRow OG9122 diagnostics, got: {report}"
    );

    // 10. ... and `OG9123` on a loader given an id no content declares.
    write(
        "src/main.ts",
        "import {og,type World} from '@origingame/engine';\nexport const load=(world: World)=>[og.load.scene(world,'base/room#part'),\nog.load.scene(world,'base/lobby')];\n",
    );
    let report = terminal_json(&call(&["check", "--json"]));
    let lost: Vec<_> = (report["diagnostics"].as_array().unwrap().iter())
        .filter(|d| d["code"] == 9123)
        .collect();
    assert_eq!(lost.len(), 1, "{report}");
    assert_eq!(lost[0]["line"], 3);

    // 11. ... and `OG9124`, not a story's cut, on a declaration whose file is not there.
    write(
        "content/gone.ts",
        "import {file} from '@origingame/engine/author';\nexport default file.import({kind:'model',\nsource:'assets/gone.glb'});\n",
    );
    let report = terminal_json(&call(&["check", "--json"]));
    let told: Vec<_> = (report["diagnostics"].as_array().unwrap().iter())
        .filter(|d| d["message"].as_str().unwrap().contains("assets/gone.glb"))
        .map(|d| (&d["code"], &d["file"]))
        .collect();
    assert_eq!(
        told,
        [(&json!(9124), &json!("content/gone.ts"))],
        "{report}"
    );
    std::fs::remove_file(root.join("content/gone.ts")).unwrap();

    // 12. ... and `OG9125` on WGSL that does not compile, at its line in the file it is written in.
    write(
        "lib/pot.ts",
        "export const pot = `fn shape(p: vec3f) -> f32 {\n  let q = repeat_round(p.xz, 6.0);\n  return sd_sphere(p, 1.0);\n}`;\n",
    );
    write(
        "content/pot.ts",
        "import {file} from '@origingame/engine/author';\nimport {pot} from '../lib/pot.ts';\nexport default file.model({kind:'geometry',desc:{items:[{name:'clay',input:{kind:'material',desc:{}}},{name:'pot',input:{kind:'part',desc:{material:'clay',geometry:{kind:'sdfGeometry',desc:{code:pot,min:[-1,-1,-1],max:[1,1,1]}}}}}]}});\n",
    );
    write(
        "content/glow.ts",
        "import {file} from '@origingame/engine/author';\nexport default file.shader({code:`fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> {\n  return e * lenght(h.local);\n}`});\n",
    );
    let report = terminal_json(&call(&["check", "--json"]));
    let told: Vec<_> = (report["diagnostics"].as_array().unwrap().iter())
        .filter(|d| d["code"] == 9125)
        .map(|d| (d["file"].as_str().unwrap(), d["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        told,
        [("content/glow.ts", 3), ("lib/pot.ts", 2)],
        "{report}"
    );
}
