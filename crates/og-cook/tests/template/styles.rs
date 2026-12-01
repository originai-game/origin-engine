use super::*;

/// One checked theme/pack cook→load path, including canonical cross-module
/// resources, transitive recipe inputs and native scheme-specific values.
#[test]
fn typed_styles_load_native_layers_and_refresh_inherited_inputs() {
    use og_ui_next::pack::Layer;
    let root = crate::temp::TempDir::new("typed-styles");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'Styles',ui:{pack:{$ogRef:'base/styles/child'}},id:'styles',entry:'src/main.ts',dependsOn:['north'],modules:[{id:'north',root:'modules/north'}]});",
    );
    write(
        "modules/north/content/parent.ts",
        "import {file} from '@origingame/engine/author';import {gap} from '../lib/options.ts';export default file.theme({extends:'@themes/candy',pack:{theme:{radius:{asym:gap}}}});",
    );
    write("modules/north/lib/options.ts", "export const gap=7;");
    let child = "import {file,ref} from '@origingame/engine/author';export default file.theme({extends:ref('north/parent'),pack:{images:{panel:{src:ref('north/paint'),slice:[1,0,2,0],width:[3,4,5,6]}},theme:{colors:{choice:{light:'#123456',dark:'#abcdef'}}}}});";
    write("content/styles/child.ts", child);
    write(
        "content/styles/plain.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.pack({theme:{fontSize:{shared:[23,1.75],adaptive:{light:[17,1.2],dark:[29,1.6]}}},icons:{coin:ref('north/paint')},haptics:{press:'tap','Button.plate':{hover:'none'}},sounds:{press:{volume:0}},variants:{'Panel.frame':'bg-glass text-fg'}});",
    );
    write(
        "modules/north/content/paint.ts",
        "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/paint.png'});",
    );
    std::fs::create_dir_all(root.join("modules/north/assets")).unwrap();
    image::RgbaImage::from_pixel(3, 7, image::Rgba([31, 57, 109, 255]))
        .save(root.join("modules/north/assets/paint.png"))
        .unwrap();
    let load = || {
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        // project.ts's ui.pack is a root of the game, as its look is.
        let bytes = bundle.read("base/styles/child").unwrap();
        let data = bundle.pack_data("base/styles/child", &bytes).unwrap();
        let layer = Layer::from_bytes(&data).unwrap();
        assert_eq!(layer.images[0]["panel"].src, "north/paint");
        assert_eq!(layer.images[1]["panel"].slice, [1., 0., 2., 0.]);
        assert_eq!(layer.images[0]["panel"].width, Some([3., 4., 5., 6.]));
        assert_eq!(layer.theme[0]["colors"]["choice"], "#123456");
        assert_eq!(layer.theme[1]["colors"]["choice"], "#abcdef");
        assert!(!layer.fonts.is_empty());
        assert!(
            !layer.images[0]
                .values()
                .any(|i| i.src.starts_with("base/styles/child#art/")),
            "GPU-native Surface Recipe themes should not emit unused procedural #art/ PNGs"
        );
        assert!(
            layer
                .variants
                .get("Button.plate")
                .is_some_and(|v| v.contains("corner-squircle")),
            "compiled candy theme should emit GPU corner-squircle Surface Recipe slots"
        );
        for image in layer.images[0].values() {
            assert!(bundle.read(&image.src).is_ok(), "{}", image.src);
        }
        // Pack effects can inherit their resources through TS imports. The
        // evaluated emitter, not its source text, owns the delivery edge.
        for id in layer.emitters.iter().flat_map(|m| m.values()) {
            let bytes = bundle.read(id).unwrap();
            let emitter = bundle.emitter(id, &bytes).unwrap();
            for asset in emitter.resources.iter().filter_map(|r| r.asset()) {
                assert!(bundle.read(asset).is_ok(), "{id}: {asset}");
            }
        }
        assert!(bundle.read("base/styles/child/pack.json").is_err());
        let plain = bundle.read("base/styles/plain").unwrap();
        let plain =
            Layer::from_bytes(&bundle.pack_data("base/styles/plain", &plain).unwrap()).unwrap();
        assert_eq!(plain.icons["coin"], "north/paint");
        assert_eq!(plain.haptics["Button.plate"]["hover"], "none");
        assert_eq!(plain.sounds[""]["press"].volume, [0., 0.]);
        let pack = og_ui_next::pack::Pack::new(&[plain]);
        for (scheme, size, leading) in [
            (og_ui_next::pack::Scheme::Light, 17., 1.2),
            (og_ui_next::pack::Scheme::Dark, 29., 1.6),
        ] {
            let (mut classes, ignored) =
                og_ui_next::classes::Classes::new(Some(&pack.theme_json(scheme))).unwrap();
            assert!(ignored.is_empty(), "{ignored:?}");
            let env = og_ui_next::classes::Env::default();
            let shared = classes.record("text-shared", &env);
            assert_eq!((shared.font_size, shared.text.line), (23., 1.75));
            let adaptive = classes.record("text-adaptive", &env);
            assert_eq!((adaptive.font_size, adaptive.text.line), (size, leading));
        }
        (
            bytes.to_vec(),
            layer.theme[0]["radius"]["asym"].as_f64().unwrap(),
        )
    };
    let mut first = None;
    for threads in [1, 3] {
        let report = cook_project(
            &root,
            &CookOptions {
                threads,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let (bytes, gap) = load();
        assert_eq!(gap, 7.);
        if let Some(first) = &first {
            assert_eq!(&bytes, first);
        } else {
            first = Some(bytes);
        }
    }
    write("modules/north/lib/options.ts", "export const gap=13;");
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    assert_eq!(load().1, 13.);

    // An entry's closure includes stream declarations and shared roots, not
    // another entry's catalogue. Native style payloads, private images and
    // faces must still be readable out of the stream transport's pack.
    write(
        "content/unused.ts",
        "import {file} from '@origingame/engine/author';export default file.theme({extends:'@themes/anime'});",
    );
    write(
        "content/lazy.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.theme({extends:'@themes/candy',pack:{images:{private:{src:ref('base/paint'),slice:[1,1,1,1]}}}});",
    );
    write(
        "content/paint.ts",
        "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/paint.png'});",
    );
    std::fs::create_dir_all(root.join("assets")).unwrap();
    image::RgbaImage::from_pixel(3, 5, image::Rgba([59, 23, 139, 255]))
        .save(root.join("assets/paint.png"))
        .unwrap();
    write(
        "content/scene.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{switch:{assets:[ref('base/lazy')]}}});",
    );
    let mut options = CookOptions {
        entry_only: true,
        code: og_cook::cook::CodeGraph {
            tsx: true,
            files: vec![root.join("src/main.ts")],
            text: ["base/scene".to_owned()].into(),
            ..Default::default()
        },
        ..Default::default()
    };
    for chinese in [false, true, false] {
        options.code.text = ["base/scene".to_owned()].into();
        if chinese {
            options.code.text.insert("你好".into());
        }
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let default = bundle.output(og_ui_next::pack::DEFAULT_FONT_ASSET).unwrap();
        assert!(
            default.group.is_none(),
            "the default face cannot depend on a style's residency"
        );
        assert!(bundle.manifest().preload.contains(&default.file));
        assert!(bundle.output("base/unused").is_err());
        assert!(bundle.output("base/styles/plain").is_err());
        assert!(
            bundle.output("base/styles/child").is_ok(),
            "the project's ui pack is shared"
        );
        let group = &bundle.manifest().streams[0];
        let files: BTreeMap<_, _> = og_cook::runtime::unpack(
            &std::fs::read(root.join("cooked").join(&group.file)).unwrap(),
        )
        .unwrap()
        .into_iter()
        .collect();
        let output = bundle.output("base/lazy").unwrap();
        assert_eq!(output.group.as_deref(), Some(group.name.as_str()));
        assert_eq!(bundle.output("base/paint").unwrap().group, output.group);
        let layer =
            Layer::from_bytes(&bundle.pack_data("base/lazy", &files[&output.file]).unwrap())
                .unwrap();
        assert_eq!(!layer.fallback_fonts.is_empty(), chinese);
        for id in layer.assets() {
            assert!(bundle.output(id).is_ok(), "missing style dependency: {id}");
        }
        assert!(
            !bundle
                .manifest()
                .preload
                .iter()
                .any(|f| f.contains("/cjk/") || f.starts_with("@fonts/"))
        );
    }
    write(
        "content/styles/child.ts",
        &child.replace("north/paint", "north/missing"),
    );
    let error = cook_project(&root, &CookOptions::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("content/styles/child.ts") && error.contains("north/missing"),
        "{error}"
    );

    // A directly loaded effect needs its evaluated resource closure even
    // without TSX or a pack that happens to name the same texture.
    let bare = crate::temp::TempDir::new("style-effect-closure");
    crate::init_project(&bare);
    let rays = "@styles/shared/fx/candy/flourish/rays.particles.ts";
    let report = cook_project(
        &bare,
        &CookOptions {
            entry_only: true,
            code: og_cook::cook::CodeGraph {
                files: vec![bare.join("src/main.ts")],
                ids: [rays.to_owned()].into(),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&bare.join("cooked")).unwrap();
    let bytes = bundle.read(rays).unwrap();
    let emitter = bundle.emitter(rays, &bytes).unwrap();
    let resources: Vec<_> = emitter.resources.iter().filter_map(|r| r.asset()).collect();
    assert_eq!(resources, ["@styles/shared/fx/ray.png"]);
    let texture = resources[0];
    let bytes = bundle.read(texture).unwrap();
    assert!(bundle.texture(texture, &bytes).is_ok());
    assert!(
        bundle
            .output("@styles/shared/fx/flourish/rays.particles.ts")
            .is_err(),
        "an imported declaration is not a second cooked output"
    );
    assert!(bundle.output("@styles/shared/fx/glint.png").is_err());
}
