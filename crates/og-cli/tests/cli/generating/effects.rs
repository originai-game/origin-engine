use super::*;

/// Generated effects use the public cook/load contracts, including virtual
/// array links; uncached deterministic noise and cache hits agree.
#[test]
fn generated_effect_sources_cook_and_link() {
    let root = TempDir::new("og-generated-effects");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject,ref} from '@origingame/engine/author'; export default defineProject({name:'effects',id:'effects',entry:'src/main.ts',roots:[ref('base/volume#array'),ref('base/volume#emission#array#layer2')]});").unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let volume = r#"import {file} from '@origingame/engine/author';
export default file['effect-texture']({
    mode:'noise', size:8, frames:3, columns:2, grid:8, steps:1,
    dt:0.04, pressure:4, seed:17, frequency:3, turbulence:0.03,
    source:[0.43,0.38,0.5], radius:0.3, inject:0, density:12, heat:1,
    buoyancy:0.1, expansion:0.4, decay:0.5, cooling:2, absorption:8,
    color:[0.4,0.45,0.5], emission:[1,0.2,0.01], range:1, detail:0.8,
    vorticity:2, light:[-1,2,-1], ambient:0.2, direct:1,
});"#;
    std::fs::write(root.join("content/volume.ts"), volume).unwrap();
    for (name, declaration) in [
        (
            "surface",
            "file.effect({main:{texture:ref('base/volume#emission')},look:{kind:'emissive'}})",
        ),
        (
            "emitter",
            "file.particles({maxParticles:1,rate:0,bursts:[{time:0,count:1}],render:{kind:'sprite'},array:{asset:ref('base/volume#array'),layers:3,mode:{kind:'life',cycles:1}},effect:ref('base/surface')})",
        ),
        (
            "composed",
            "file.vfx({duration:0.75,elements:[{node:{kind:'emitter',asset:ref('base/emitter')}}]})",
        ),
    ] {
        std::fs::write(
            root.join(format!("content/{name}.ts")),
            format!("import {{file,ref}} from '@origingame/engine/author'; export default {declaration};"),
        )
        .unwrap();
    }
    let cook = |cache: &str| {
        og().args(["cook", ".", "--json"])
            .env("OG_COOK_CACHE", cache)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let out = cook("off");
    assert!(out.status.success(), "{}", text(&out));
    let load = || og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let bundle = load();
    let sheet = bundle.load_texture("base/volume").unwrap();
    assert_eq!((sheet.meta.width, sheet.meta.height), (16, 16));
    let array = bundle.load_texture_array("base/volume#array").unwrap();
    assert_eq!(
        (array.meta.width, array.meta.height, array.layers.len()),
        (8, 8, 3)
    );
    assert_eq!(array.layers[2], "base/volume#array#layer2");
    assert!(bundle.load_texture("base/volume#emission").is_ok());
    let bytes = bundle.read("base/composed").unwrap();
    let vfx = bundle.vfx("base/composed", &bytes).unwrap();
    assert_eq!(vfx.duration, 0.75);
    assert_eq!(vfx.references().emitters, ["base/emitter"]);
    let first = bundle.read("base/volume#array#layer1").unwrap().to_vec();
    let pixels = bundle
        .load_texture("base/volume#array#layer1")
        .unwrap()
        .ktx2;
    // Remove only this test's disposable cooked output, forcing a cold
    // generation. Then exercise population and reuse of its private cache.
    for cache in [
        "off".to_string(),
        root.join("cache").to_string_lossy().into_owned(),
        root.join("cache").to_string_lossy().into_owned(),
    ] {
        std::fs::remove_dir_all(root.join("cooked")).unwrap();
        let out = cook(&cache);
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(&*load().read("base/volume#array#layer1").unwrap(), first);
    }
    std::fs::write(
        root.join("content/volume.ts"),
        volume.replace("seed:17", "seed:29"),
    )
    .unwrap();
    assert!(cook("off").status.success());
    assert_ne!(
        load()
            .load_texture("base/volume#array#layer1")
            .unwrap()
            .ktx2,
        pixels
    );
    std::fs::write(
        root.join("content/volume.ts"),
        volume.replace("'noise'", "'explosion'"),
    )
    .unwrap();
    let out = cook("off");
    assert!(!out.status.success(), "unbaked explosion accepted");
    assert!(
        text(&out).contains("assets/effect-textures/base/volume.ogfx"),
        "{}",
        text(&out)
    );
    // Only the producer's real outputs may be referenced, not guessed suffixes.
    std::fs::write(
        root.join("content/volume.ts"),
        volume.replace("frames:3", "frames:2"),
    )
    .unwrap();
    let out = cook("off");
    assert!(!out.status.success(), "nonexistent derived layer accepted");
    assert!(
        text(&out).contains("base/volume#emission#array#layer2"),
        "{}",
        text(&out)
    );
    std::fs::write(root.join("content/volume.ts"), volume).unwrap();
    std::fs::write(assets.join("volume.ogt"), "type effect-texture\n---\n").unwrap();
    let out = cook("off");
    assert!(!out.status.success(), "removed OGT author entry accepted");
    assert!(
        text(&out).contains("OGT authoring is removed"),
        "{}",
        text(&out)
    );
    std::fs::remove_file(assets.join("volume.ogt")).unwrap();
    // Checked input rejects unknown fields without a body-text bridge.
    std::fs::write(
        root.join("content/surface.ts"),
        "import {file} from '@origingame/engine/author'; export default file.effect({notAnEffectField:3});",
    )
    .unwrap();
    let out = cook("off");
    assert!(!out.status.success(), "invalid material accepted");
}
