use super::*;

/// Computed and literal TS declarations share native scene/prefab packing,
/// including captured input invalidation and sub-scene cycle refusal.
#[test]
fn generated_scene_cooks_as_authored_declarations() {
    let root = TempDir::new("og-generated-scene");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::create_dir_all(root.join("src/schema")).unwrap();
    std::fs::write(root.join("src/schema/records.ts"), "import * as s from '@origingame/engine/schema';export const Stats=s.defineComponent('Stats',{weight:s.f32()});export const Run=s.defineResource('Run',{count:s.u32(),enabled:s.bool(),weights:s.list(s.f32(),4)});").unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'scene',id:'scene',entry:'src/main.ts',schemas:['src/schema/records.ts']});").unwrap();
    std::fs::write(
        root.join("content/sub.ts"),
        "import {file} from '@origingame/engine/author';export default file.scene({entities:[{name:'nested'}]});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/model.ts"),
        "import {file} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'part',input:{kind:'part',desc:{geometry:{kind:'boxGeometry',desc:{}}}}}]}});",
    )
    .unwrap();
    std::fs::write(root.join("content/base.ts"), "import {file} from '@origingame/engine/author';export default file.prefab({entity:{name:'base',components:{Stats:{weight:2}},children:[{name:'prefab-child',components:{Stats:{weight:4}}}]}});").unwrap();
    let declaration = |weight: &str| {
        format!(
            "import {{file,ref,input}} from '@origingame/engine/author';export default file.scene({{name:'Generated',entities:[{{name:'manual',components:{{Stats:{{weight:1}}}}}},{{name:'generated',prefab:ref('base/base'),components:{{Stats:{{weight:{weight}}}}},children:[{{name:'instance',model:ref('base/model'),static:true}},{{name:'cell',scene:ref('base/sub')}}]}}],resources:{{Run:{{count:3,enabled:true,weights:[2,7,3]}}}}}});"
        )
    };
    std::fs::write(
        root.join("content/made.ts"),
        declaration("input.bytes('assets/weight.bin')[0]"),
    )
    .unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for weight in [7, 9] {
        std::fs::write(assets.join("weight.bin"), [weight]).unwrap();
        std::fs::write(
            root.join("content/authored.ts"),
            declaration(&weight.to_string()),
        )
        .unwrap();
        let out = cook();
        assert!(out.status.success(), "{}", text(&out));
        let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let made = bundle.load_scene("base/made").unwrap();
        let authored = bundle.load_scene("base/authored").unwrap();
        assert_eq!(made.entities.len(), 5);
        for (mut a, mut b) in made.entities.into_iter().zip(authored.entities) {
            a.line = None;
            b.line = None;
            assert_eq!(a, b);
        }
        assert_eq!(made.components, authored.components);
        assert_eq!(made.resources, authored.resources);
        assert_eq!(made.prefabs, authored.prefabs);
    }
    for invalid in [
        "({entities: [{name: 'bad', model: ref('base/missing')}]})",
        "({entities: [{name: 'bad', scene: ref('base/made')}]})",
        "({entities: [{name: 'bad', components: {Stats: {weight: {nested: 1}}}}]})",
        "({entities: [{name: 'bad', components: {entity: {}}}]})",
        "({entities: [{name: 'bad', unexpected: true}]})",
    ] {
        std::fs::write(
            root.join("content/made.ts"),
            format!("import {{file,ref}} from '@origingame/engine/author';export default file.scene{invalid};"),
        )
        .unwrap();
        let out = cook();
        assert!(!out.status.success(), "accepted {invalid}: {}", text(&out));
    }
}
