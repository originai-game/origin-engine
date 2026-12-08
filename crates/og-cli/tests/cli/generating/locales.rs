use super::*;

/// String synchronization and UI copies author typed literals through the public tools,
/// preserving source bytes outside edits and refusing computed/colliding data.
#[test]
fn typed_locale_tools_sync_and_copy_without_overwriting_sources() {
    let root = TempDir::new("og-locale-tools");
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'locales',id:'locales',entry:'src/main.ts',modules:[{id:'north',root:'modules/north',dependsOn:['base']}]});",
    );
    write("src/main.ts", "export default {};\n");
    let declaration = "import {file} from '@origingame/engine/author';\n// keep this comment and spacing\nexport default file.strings({locale:'en',base:true,entries:{keep:'Untouched'}});\n";
    write("modules/north/content/labels.ts", declaration);
    write(
        "content/story/hello.ts",
        "import {file,input} from '@origingame/engine/author';export default file.dialogue({yarn:input.text('sources/story/hello.yarn')});",
    );
    write(
        "sources/story/hello.yarn",
        "#og-profile:yarn-spinner-3.2.2\n#og-name:hello\ntitle: Start\n---\nHello, 北! #line:hello\n===\n",
    );
    let run = |args: &[&str]| {
        og().args(args)
            .current_dir(&root)
            .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
            .output()
            .unwrap()
    };
    let out = run(&[
        "apply",
        "--input",
        r#"{"ops":[{"op":"syncStrings","sync":true}]}"#,
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let synced = terminal_json(&out);
    assert_eq!(synced["ok"], true, "{}", text(&out));
    assert_eq!(synced["kind"], "apply", "{}", text(&out));
    let saved = std::fs::read_to_string(root.join("modules/north/content/labels.ts")).unwrap();
    assert!(saved.contains("// keep this comment and spacing"));
    assert!(saved.contains("keep:'Untouched'"));
    let out = run(&["inspect", "i18n", "--tables", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let data = terminal_json(&out);
    assert_eq!(data["tables"][0]["id"], "north/labels");
    assert_eq!(data["tables"][0]["entries"]["hello"], "Hello, 北!");
    assert!(!root.join("content/strings/en.ts").exists());
    // Translation checks include TSX in other modules, import aliases and
    // each call's arguments, not a union that hides an incomplete call.
    write(
        "modules/north/src/labels.tsx",
        "import {t as tx} from '@origingame/engine/ui';import {og,og as game,type World} from '@origingame/engine';declare const world:World;type Engine=typeof og;export const label=<>{tx('greeting',{who:'North'})}{tx('greeting')}{tx('missing')}{og.i18n.t(world,'engine-missing')}{game.i18n.t(world,'alias-missing')}</>;function local(tx:(k:string)=>string,og:Engine,game:Engine){return tx('not-a-translation')+og.i18n.t(world,'not-a-translation-og')+game.i18n.t(world,'not-a-translation-alias');}",
    );
    write(
        "content/extra.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'en',entries:{greeting:'Hello {who}'}});",
    );
    let check_report = |out: &Output| -> serde_json::Value {
        let report = terminal_json(out);
        assert_eq!(report["event"], "check", "{}", text(out));
        report
    };
    let out = run(&["check", "--json"]);
    assert!(!out.status.success(), "{}", text(&out));
    let data = check_report(&out);
    let translations: Vec<_> = data["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["code"] == 9117)
        .collect();
    assert_eq!(translations.len(), 4, "{data}");
    for message in [
        "missing translation `missing`",
        "missing translation `engine-missing`",
        "missing translation `alias-missing`",
        "`greeting` requires argument {who}, absent at a known use",
    ] {
        assert!(
            translations
                .iter()
                .any(|diagnostic| diagnostic["message"].as_str().unwrap().contains(message)),
            "{data}"
        );
    }
    assert!(
        data["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|diagnostic| !diagnostic["message"]
                .as_str()
                .unwrap()
                .contains("not-a-translation")),
        "{data}"
    );
    write(
        "modules/north/src/labels.tsx",
        "import * as ui from '@origingame/engine/ui';export const label=<>{ui.t('greeting',{who:'North'})}</>;",
    );
    let out = run(&["check", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(check_report(&out)["diagnostics"], serde_json::json!([]));
    std::fs::remove_file(root.join("modules/north/src/labels.tsx")).unwrap();
    std::fs::remove_file(root.join("content/extra.ts")).unwrap();
    // The root extractor retains every use: a quest objective supplying who
    // must not hide its sibling, the Yarn line, or scalar/list table cells.
    let project_source = std::fs::read_to_string(root.join("project.ts")).unwrap();
    write(
        "project.ts",
        &project_source.replace(
            "entry:'src/main.ts',",
            "entry:'src/main.ts',schemas:['src/schema/labels.ts'],",
        ),
    );
    write(
        "src/schema/labels.ts",
        "import * as s from '@origingame/engine/schema';export const Labels=s.defineComponent('Labels',{label:s.str(64),labels:s.list(s.str(64),4)});",
    );
    write(
        "modules/north/content/labels.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'en',base:true,entries:{keep:'Untouched',hello:'Hello {who}'}});",
    );
    write(
        "content/story/quest.ts",
        "import {file} from '@origingame/engine/author';export default file.quest({id:'greeting',title:'keep',stages:[{id:'start',objectives:[{id:'supplied',text:{key:'hello',args:{who:{kind:'literal',value:'North'}}}},{id:'missing',text:{key:'hello'}}]}]});",
    );
    write(
        "content/labels.ts",
        "import {file} from '@origingame/engine/author';export default file.table({record:'Labels',rows:[{id:'one',values:{label:{text:{key:'hello',base:'Hello'}},labels:[{text:{key:'hello',base:'Hello'}}]}}]});",
    );
    let extracted = og_cook::cook::strings_extract::extract(&root).unwrap();
    assert!(extracted.errors.is_empty(), "{:?}", extracted.errors);
    assert!(extracted.keys["hello"].args.iter().any(|arg| arg == "who"));
    assert_eq!(
        extracted
            .uses
            .iter()
            .filter(|usage| usage.key == "hello")
            .count(),
        5
    );
    assert_eq!(
        extracted.tables[0]
            .unpassed
            .iter()
            .filter(|(key, arg)| key == "hello" && arg == "who")
            .count(),
        4
    );
    assert!(!extracted.complete());
    let out = run(&["inspect", "i18n", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let data = terminal_json(&out);
    assert_eq!(data["complete"], false);
    assert_eq!(
        data["tables"][0]["unpassed"],
        serde_json::json!([{"key":"hello","arg":"who"}])
    );
    assert_eq!(
        data["uses"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|usage| usage["key"] == "hello")
            .count(),
        5
    );
    write(
        "modules/north/content/labels.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'en',base:true,entries:{keep:'Untouched',hello:'Hello'}});",
    );
    assert!(
        og_cook::cook::strings_extract::extract(&root)
            .unwrap()
            .complete()
    );
    for file in [
        "content/story/quest.ts",
        "content/labels.ts",
        "src/schema/labels.ts",
    ] {
        std::fs::remove_file(root.join(file)).unwrap();
    }
    write("project.ts", &project_source);
    write("modules/north/content/labels.ts", &saved);
    write(
        "sources/story/hello.yarn",
        "#og-profile:yarn-spinner-3.2.2\n#og-name:hello\ntitle: Start\n---\nMore #line:more\n===\n",
    );
    write(
        "modules/north/lib/messages.ts",
        "export const entries={keep:'Shared'};",
    );
    let computed = "import {file} from '@origingame/engine/author';import {entries} from '../lib/messages.ts';export default file.strings({locale:'en',base:true,entries});";
    write("modules/north/content/labels.ts", computed);
    let out = run(&[
        "apply",
        "--input",
        r#"{"ops":[{"op":"syncStrings","sync":true}]}"#,
        "--json",
    ]);
    assert!(
        !out.status.success() && text(&out).contains("computed-source"),
        "{}",
        text(&out)
    );
    assert_eq!(
        std::fs::read_to_string(root.join("modules/north/content/labels.ts")).unwrap(),
        computed
    );
    write(
        "modules/north/lib/messages.ts",
        "throw new Error('index must not execute content');export const entries={keep:'Shared'};",
    );
    let out = run(&["inspect", "i18n", "--tables", "--index", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let data = terminal_json(&out);
    assert_eq!(
        data["tables"],
        serde_json::json!([{"id":"north/labels","path":"modules/north/content/labels.ts"}])
    );
    write("modules/north/content/labels.ts", declaration);
    let write_ui_req = serde_json::json!({
        "ops": [
            {
                "op": "write",
                "path": "src/ui/system/settings.tsx",
                "content": "import { Button } from '@origingame/engine/ui/controls/button.tsx';\nimport { t } from '@origingame/engine/ui';\nexport function Settings() { return <Button>{t('game.screen.settings.title')}</Button>; }\n"
            },
            {
                "op": "write",
                "path": "content/ui/system/settings.en.strings.ts",
                "content": "import { file } from '@origingame/engine/author';\nexport default file.strings({ locale: 'en', entries: { 'game.screen.settings.title': 'Settings' } });\n"
            },
            {
                "op": "write",
                "path": "content/ui/system/settings.zh-CN.strings.ts",
                "content": "import { file } from '@origingame/engine/author';\nexport default file.strings({ locale: 'zh-CN', entries: { 'game.screen.settings.title': '设置' } });\n"
            }
        ]
    });
    let out = run(&["apply", "--input", &write_ui_req.to_string(), "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(root.join("src/ui/system/settings.tsx").is_file());
    let copied = std::fs::read_to_string(root.join("src/ui/system/settings.tsx")).unwrap();
    assert!(copied.contains("@origingame/engine/ui/controls/button.tsx"));
    assert!(
        root.join("content/ui/system/settings.en.strings.ts")
            .is_file()
    );
    assert!(
        root.join("content/ui/system/settings.zh-CN.strings.ts")
            .is_file()
    );
    let out = run(&["inspect", "i18n", "--tables", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let data = terminal_json(&out);
    let table = data["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "base/ui/system/settings.en.strings")
        .unwrap();
    assert_eq!(table["entries"]["game.screen.settings.title"], "Settings");
    // Component tables are fragments, not exhaustive translations of Yarn.
    // Its authored base line remains a runtime fallback in every locale.
    let extracted = og_cook::cook::strings_extract::extract(&root).unwrap();
    assert!(extracted.keys.contains_key("more"));
    assert_eq!(extracted.tables.len(), 2);
    assert!(extracted.complete(), "{extracted:?}");
    assert!(
        extracted
            .tables
            .iter()
            .all(|table| table.missing.is_empty())
    );
    // An explicit fallback is resolved before the base. Validate every use's
    // arguments against that message, not a union of its sibling's arguments.
    write(
        "content/fallback-base.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'en',entries:{'needs-name':'No argument'}});",
    );
    write(
        "content/fallback-zh.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'zh-CN',entries:{'needs-name':'Hi {who}'}});",
    );
    write(
        "content/fallback-fr.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'fr',fallback:'zh-CN',entries:{}});",
    );
    write(
        "content/fallback-uses.ts",
        "import {file} from '@origingame/engine/author';export default file.quest({id:'fallback',title:'keep',stages:[{id:'start',objectives:[{id:'supplied',text:{key:'needs-name',args:{who:{kind:'literal',value:'North'}}}},{id:'missing',text:{key:'needs-name'}}]}]});",
    );
    let extracted = og_cook::cook::strings_extract::extract(&root).unwrap();
    assert!(!extracted.complete(), "{extracted:?}");
    for table in &extracted.tables {
        assert!(table.missing.is_empty(), "{table:?}");
        if table.locale == "en" {
            assert!(table.unpassed.is_empty(), "{table:?}");
        } else {
            assert_eq!(
                table.unpassed,
                vec![("needs-name".to_string(), "who".to_string())],
                "{table:?}"
            );
        }
    }
    assert_eq!(extracted.tables.len(), 3);
    write(
        "content/fallback-zh.ts",
        "import {file} from '@origingame/engine/author';export default file.strings({locale:'zh-CN',entries:{'needs-name':'Hi'}});",
    );
    let extracted = og_cook::cook::strings_extract::extract(&root).unwrap();
    assert!(extracted.complete(), "{extracted:?}");
    for file in [
        "content/fallback-base.ts",
        "content/fallback-zh.ts",
        "content/fallback-fr.ts",
        "content/fallback-uses.ts",
    ] {
        std::fs::remove_file(root.join(file)).unwrap();
    }
    let before = std::fs::read(root.join("src/ui/system/settings.tsx")).unwrap();
    let out = run(&[
        "apply",
        "--input",
        r#"{"ops":[{"op":"write","path":"src/ui/system/settings.tsx","content":"export const overwrite = true;\n"}]}"#,
        "--json",
    ]);
    assert!(!out.status.success(), "{}", text(&out));
    assert_eq!(
        std::fs::read(root.join("src/ui/system/settings.tsx")).unwrap(),
        before
    );
    // A requested locale with no declaration has a coverage diagnostic at
    // project.ts, not an editable strings file. Creation must use the index.
    let configuration = std::fs::read_to_string(root.join("project.ts")).unwrap();
    let configuration = configuration.replace(
        "entry:'src/main.ts',",
        "entry:'src/main.ts',create:{lang:['en','fr']},",
    );
    write("project.ts", &configuration);
    let english = std::fs::read(root.join("content/ui/system/settings.en.strings.ts")).unwrap();
    let out = run(&[
        "apply",
        "--input",
        r#"{"ops":[{"op":"syncStrings","locale":"fr"}]}"#,
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    let out = run(&[
        "apply",
        "--input",
        r#"{"ops":[{"op":"syncStrings","locale":"fr","sync":true}]}"#,
        "--json",
    ]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        std::fs::read_to_string(root.join("project.ts")).unwrap(),
        configuration
    );
    assert_eq!(
        std::fs::read(root.join("content/ui/system/settings.en.strings.ts")).unwrap(),
        english
    );
    let out = run(&["inspect", "i18n", "--tables", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let tables = terminal_json(&out);
    let french = tables["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|table| table["locale"] == "fr")
        .unwrap();
    assert_eq!(french["path"], "content/strings/fr.ts");
    assert_eq!(french["base"], false);
    assert_eq!(french["entries"]["more"], "More");
    assert!(!root.join("assets/ui").exists());
}
