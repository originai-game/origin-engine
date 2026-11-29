//! Structured author contracts through the registry and emitted TypeScript.
use super::*;
use crate::cook::{source_schemas, test_dir::TempDir};
use og_core::reflect::source::typescript;
use serde_json::{Value, json};

fn texture() -> Value {
    json!({
        "mode": "noise", "size": 16, "frames": 3, "columns": 2,
        "grid": 8, "steps": 2, "dt": 0.025, "pressure": 7, "seed": 16777219,
        "frequency": 2.5, "range": 1.5, "turbulence": 0.2,
        "source": [0.1, 0.35, 0.8], "detail": 0.25, "vorticity": 0.4,
        "radius": 0.15, "inject": 0.2, "density": 0.7, "heat": 0.8,
        "buoyancy": -0.3, "expansion": 0.4, "decay": 0.6, "cooling": 0.9,
        "absorption": 1.5, "color": [0.1, 0.5, 0.8], "emission": [0.9, 0.4, 0.2],
        "light": [-1, 2, 3], "ambient": 0.3, "direct": 0.7
    })
}

#[test]
fn procedural_inputs_share_their_registry_value_and_typescript_contracts() {
    let fixtures = [
        (
            "scatter",
            "ScatterInput",
            json!({
                "kinds": [{"target": {"kind": "model", "asset": {"$ogRef": "base/model/gate"}}, "role": "collide",
                    "collider": {"shape": "cylinder", "radius": 0.4, "height": 6}}],
                "points": [{"kind": 0, "positions": [-2, 3, 7, 5, 11, -13], "quaternions": [0, 0, 0, 1, 0, 1, 0, 0],
                    "scales": [1, 2, 3, 4, 5, 6]}],
                "layers": [{"kind": 0, "radius": 4, "density": [{"field": "slope", "min": 0, "max": 30, "fade": 5}],
                    "exclude": [{"kind": "mask", "field": "layer2", "threshold": 0.5}]}],
                "project": {"$ogRef": "base/terrain/north"}, "align": true
            }),
        ),
        (
            "look",
            "LookInput",
            json!({
                "name": "Cold pixel", "extends": ["pixel", {"$ogRef": "base/look/common"}],
                "mood": "cold", "variant": "topdown", "antialias": "taa",
                "RenderSettings": {"exposure": 1.25, "toneMapping": "agx"},
                "PostEffects": {"outlineColor": "#1b1420", "lut": {"$ogRef": "base/lut/dusk"}},
                "uiSeeds": {"primary": "#1122aa", "team": "#bb88cc"}
            }),
        ),
        (
            "effect",
            "EffectInput",
            json!({
                "main": {"texture": {"$ogRef": "base/effect-texture/smoke"}, "channel": "red", "uv": {"tile": [2, 3], "scroll": [-0.2, 0.7]}},
                "erosion": {"kind": "curve", "keys": [[0, 0.25], [1, 0.8]]},
                "intensity": {"kind": "random", "min": 0.5, "max": 3},
                "shader": {"$ogRef": "base/shader/glow"}, "params": {"tint": [1, 0.25, 0.5, 1]}
            }),
        ),
        (
            "particles",
            "ParticlesInput",
            json!({
                "maxParticles": 257, "shape": {"kind": "cone", "angleDegrees": 23, "radius": 0.7},
                "speed": [2, 7], "lifetime": [0.3, 1.1], "color": [2, 0.5, 0.25, 1],
                "bursts": [{"time": 0.2, "count": 17, "cycles": 3, "interval": 0.4}],
                "subEmitters": [{"trigger": "death", "emitter": {"$ogRef": "base/particles/sparks"}, "count": 3}],
                "field": {"kind": "grid", "cells": 1, "size": 2, "strength": 0.5, "vectors": [[1, -2, 3]]},
                "colorOverLife": [[0, [2, 0.5, 0.25, 1]], [1, [0, 0.2, 0.8, 0]]]
            }),
        ),
        (
            "vfx",
            "VfxInput",
            json!({
                "duration": 1.5, "events": [{"time": 0.3, "name": "impact"}], "params": [{"name": "power", "default": 0.75}],
                "elements": [
                    {"at": 0.2, "life": 0.5, "offset": [-1, 2, 3], "node": {"kind": "mesh", "shape": {"kind": "ring", "ring": {"inner": 0.3, "segments": 23}}, "effect": {"$ogRef": "base/effect/shock"}, "scale": {"kind": "curve", "keys": [[0, 0.5], [1, 3]]}}},
                    {"at": 0.3, "node": {"kind": "sound", "asset": {"$ogRef": "base/sfx/impact"}, "pitch": [0.8, 1.2]}},
                    {"life": 0.7, "node": {"kind": "decal", "texture": {"$ogRef": "base/texture/scorch"}, "normal": {"$ogRef": "base/texture/cracks"}, "normalScale": 2.3, "emissive": [4, 0.3, 0.1], "roughness": 0.8, "metallic": 0.2, "wet": false, "angleFade": 65, "turn": [-35, 17]}}
                ]
            }),
        ),
        (
            "sfx",
            "SfxInput",
            json!({
                "seed": 16777219, "volume": 0.7, "layers": [
                    {"wave": "triangle", "freq": 523.25, "freqEnd": 130.5, "attack": 0.003, "sustainLevel": 0.6, "duty": 0.35},
                    {"freq": 440, "sample": {"kind": "pcm", "samples": [-1, 0.25, 0.7], "rate": 22050, "reference": 440, "looping": false}}
                ]
            }),
        ),
        ("effect-texture", "EffectTextureInput", texture()),
    ];
    for (kind, _, value) in &fixtures {
        (source_schemas::get(kind).unwrap().schema)()
            .check(value)
            .unwrap_or_else(|e| panic!("{kind}: {e}"));
        let mut unknown = value.clone();
        unknown["typo"] = json!(true);
        assert!(
            (source_schemas::get(kind).unwrap().schema)()
                .check(&unknown)
                .is_err(),
            "{kind} accepted unknown field"
        );
    }
    let scatter = ScatterInput::schema()
        .decode(fixtures[0].2.clone())
        .unwrap();
    let points = &scatter.points.as_ref().unwrap()[0];
    assert_eq!(points.positions, [-2., 3., 7., 5., 11., -13.]);
    assert_eq!(points.scales.as_ref().unwrap(), &[1., 2., 3., 4., 5., 6.]);
    // A layer is og.procgen.place's PlaceLayer (its defaults where the
    // fixture is silent) with the fields it names read by the cook.
    let Desc(layer, named) = &scatter.layers.as_ref().unwrap()[0];
    assert_eq!((layer.radius, layer.rounds, layer.max_scale), (4.0, 8, 1.0));
    let Desc(exclusion, mask) = &named.exclude.as_ref().unwrap()[0];
    assert_eq!(exclusion.kind, og_api::wire::PlaceExclusionKind::Mask);
    assert!(matches!(mask.field, Some(ScatterField::Layer2)));
    let tex = EffectTextureInput::schema().decode(texture()).unwrap();
    assert_eq!(tex.seed, 16777219);
    assert_eq!(tex.buoyancy, -0.3);
    assert_eq!(tex.source[2], 0.8);

    for (kind, pointer, wrong) in [
        (
            "scatter",
            "/kinds/0/target",
            json!({"kind": "sound", "asset": {"$ogRef": "base/sfx/a"}}),
        ),
        ("scatter", "/project", json!("base/terrain/north")),
        ("look", "/RenderSettings", json!({"toneMapping": "wrong"})),
        ("look", "/PostEffects", json!({"flash": 0.5})),
        ("look", "/uiSeeds", json!({"primary": "red"})),
        ("effect", "/main", json!({"channel": "rgb"})),
        (
            "effect",
            "/erosion",
            json!({"kind": "curve", "keys": [[0, 0, 1]]}),
        ),
        ("particles", "/maxParticles", json!(1048577)),
        ("particles", "/bursts", json!([{"time": 0.2, "count": 1.5}])),
        (
            "particles",
            "/shape",
            json!({"kind": "spline", "points": [[0, 1, 2]]}),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "sound", "asset": 12}}]),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "shake", "effect": {"$ogRef": "base/effect/a"}}}]),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "decal", "normalScale": 4.01}}]),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "decal", "emissive": [4, -0.01, 0.1]}}]),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "decal", "emissive": [1e39, 0.3, 0.1]}}]),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "decal", "roughness": -1}}]),
        ),
        (
            "vfx",
            "/elements",
            json!([{"node": {"kind": "decal", "angleFade": 90.01}}]),
        ),
        (
            "sfx",
            "/layers",
            json!([{"sample": {"kind": "pcm", "samples": [1.01], "rate": 22050}}]),
        ),
        ("sfx", "/layers", json!([{"duty": 0.009}])),
        ("sfx", "/layers", json!([{"freq": 0}])),
        ("effect-texture", "/source", json!([0.2, -0.01, 0.8])),
        ("effect-texture", "/size", json!(7)),
        ("effect-texture", "/dt", json!(0)),
        ("effect-texture", "/seed", json!(4294967296u64)),
        ("effect-texture", "/mode", json!("cloud")),
    ] {
        let mut invalid = fixtures.iter().find(|f| f.0 == kind).unwrap().2.clone();
        *invalid.pointer_mut(pointer).unwrap() = wrong;
        assert!(
            (source_schemas::get(kind).unwrap().schema)()
                .check(&invalid)
                .is_err(),
            "{kind} accepted {pointer}: {invalid}"
        );
    }
    let mut declarations = String::new();
    for (kind, name, value) in &fixtures {
        declarations.push_str(&typescript(source_schemas::schema(kind).unwrap(), name).unwrap());
        declarations.push_str(&format!("\nconst valid{name}: {name} = {value};\n"));
    }
    declarations.push_str(r#"
// @ts-expect-error A scatter target is model or prefab, not sound.
const badScatter: ScatterInput = { target: { kind: "sound", asset: { $ogRef: "base/sfx/a" } }, positions: [] };
// @ts-expect-error Reflected fields are closed and keep the enum type.
const badLook: LookInput = { RenderSettings: { toneMapping: "wrong" } };
// @ts-expect-error A curve key is a pair, not a triple.
const badEffect: EffectInput = { erosion: { kind: "curve", keys: [[0, 0, 1]] } };
// @ts-expect-error Cone shape fields are not sphere shape fields.
const badParticles: ParticlesInput = { shape: { kind: "sphere", angleDegrees: 23, radius: 1 } };
// @ts-expect-error Sound nodes use a tagged content identity, not a numeric handle.
const badVfx: VfxInput = { duration: 1, elements: [{ node: { kind: "sound", asset: 12 } }] };
// @ts-expect-error Per-decal normal maps are content tokens, not runtime handles.
const badDecal: VfxInput = { duration: 1, elements: [{ node: { kind: "decal", normal: 12 } }] };
// @ts-expect-error Oscillator waveform is an enum.
const badSfx: SfxInput = { layers: [{ wave: "pulse" }] };
// @ts-expect-error The injection centre is exactly three coordinates.
const badTexture: EffectTextureInput = { ...validEffectTextureInput, source: [0, 1] };
// @ts-expect-error Author shapes, including nested tuples, are readonly.
validScatterInput.positions[0] = 1;
"#);
    let dir = TempDir::new("procedural-contract");
    std::fs::write(dir.join("inputs.ts"), declarations).unwrap();
    let check = std::process::Command::new("tsrs")
        .args(["--ignoreConfig", "--strict", "--noEmit", "inputs.ts"])
        .current_dir(&dir)
        .output()
        .expect("pinned tsrs is installed");
    assert!(
        check.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}

#[test]
fn terrain_and_theme_compose_shared_inputs_and_typescript_contracts() {
    let terrain = json!({
        "source": {"kind": "heightfield", "field": {"columns": 3, "rows": 2, "heights": [-2, 3, 7, 11, -13, 17]}},
        "generate": {
            "size": {"x": 29, "y": 13}, "columns": 3, "rows": 2, "seed": 16777219,
            "stages": [
                {"kind": "erosion", "steps": 17, "tile": 32},
                {"kind": "thermal", "talus": 32, "iterations": 3},
                {"kind": "channels", "lines": [{"points": [{"x": -1, "y": 3, "z": 2}, {"x": 4, "y": 2, "z": 7}], "width": 2.5, "river": true}]},
                {"kind": "preserve", "border": 1},
                {"kind": "flow"},
                {"kind": "materials", "rules": [{"layer": 0, "weight": 0.7, "bands": [{"input": "height", "min": -13, "max": 7, "fade": 2, "breakup": 0.5}]}]},
                {"kind": "edit", "mask": {"minSlope": 4, "slopeFade": 2}, "edits": [
                    {"kind": "paint", "area": {"kind": "circle", "centre": {"x": -2, "y": 3}, "radius": 2}, "layer": 0},
                    {"kind": "flatten", "area": {"kind": "polygon", "points": [{"x": -4, "y": 1}, {"x": 3, "y": 2}, {"x": 0, "y": 6}]}, "falloff": 1.5, "side": "up"},
                    {"kind": "stamp", "centre": {"x": 2, "y": -1}, "size": {"x": 4, "y": 4}, "columns": 2, "rows": 2, "heights": [0, 1, 1, 2], "blend": "raise"}
                ]}
            ]
        },
        "preserve": {"$ogRef": "base/field/cliffs"}, "tile": 16,
        "layers": [{"albedo": {"$ogRef": "base/texture/rock"}, "roughness": 0.4, "normalStrength": 2.3}]
    });
    let theme = json!({
        "about": "Cold brass", "extends": {"$ogRef": "base/theme/common"},
        "with": ["compact"], "type": "editorial", "material": "brass",
        "color": {"source": "oklch(0.7 0.2 25)", "scheme": "dark"},
        "ornament": {"button": "studs", "panel": "none"},
        "pack": {
            "scheme": "dark", "variants": {"Button.plate": "px-3"},
            "theme": {"duration": {"flash": 160}, "colors": {"accent": "#aa7711"}},
            "fonts": [{"$ogRef": "base/font/display"}]
        }
    });
    let fixtures = [
        ("terrain", "TerrainInput", terrain),
        ("theme", "ThemeInput", theme),
    ];
    let mut declarations = String::new();
    for (kind, name, value) in &fixtures {
        (source_schemas::get(kind).unwrap().schema)()
            .check(value)
            .unwrap_or_else(|e| panic!("{kind}: {e}"));
        declarations.push_str(&typescript(source_schemas::schema(kind).unwrap(), name).unwrap());
        declarations.push_str(&format!("\nconst valid{name}: {name} = {value};\n"));
        let mut unknown = value.clone();
        unknown["typo"] = json!(true);
        assert!(
            (source_schemas::get(kind).unwrap().schema)()
                .check(&unknown)
                .is_err()
        );
    }
    let decoded = TerrainInput::schema()
        .decode(fixtures[0].2.clone())
        .unwrap();
    let Some(terrain::TerrainSource::Heightfield { field, .. }) = decoded.source else {
        panic!("heightfield source was not retained")
    };
    // The IDL's reader filled what the fixture left out with its defaults.
    let generate = decoded.generate.unwrap().0;
    assert_eq!((generate.seed, generate.stages.len()), (16777219, 7));
    let og_api::wire::TerrainStage::Erosion(erosion) = &generate.stages[0] else {
        panic!("the first stage is erosion")
    };
    assert_eq!((erosion.steps, erosion.tile, erosion.overlap), (17, 32, 64));
    field.validate().unwrap();
    assert_eq!(field.heights, [-2., 3., 7., 11., -13., 17.]);
    let og_api::wire::TerrainStage::Edit(edit) = &generate.stages[6] else {
        panic!("the last stage is an edit layer")
    };
    let og_api::wire::TerrainEditOp::Flatten(flatten) = &edit.edits[1] else {
        panic!("the second edit flattens")
    };
    assert_eq!((flatten.strength, flatten.height), (1.0, None));
    let decoded = ThemeInput::schema().decode(fixtures[1].2.clone()).unwrap();
    assert_eq!(decoded.typeface.as_deref(), Some("editorial"));
    assert_eq!(decoded.pack.unwrap().fonts[0].id, "base/font/display");

    for (name, value) in [
        (
            "image",
            json!({"source": {"kind": "image", "source": "height.exr", "height": [-11, 39]}}),
        ),
        (
            "noise",
            json!({"generate": {"columns": 3, "rows": 7, "noise": {"octaves": 3, "lacunarity": 2, "mask": {"kind": "island", "falloff": 0.3}}}}),
        ),
    ] {
        TerrainInput::schema().decode(value.clone()).unwrap();
        declarations.push_str(&format!("\nconst {name}Terrain: TerrainInput = {value};\n"));
    }
    for (kind, pointer, wrong) in [
        ("terrain", "/generate/columns", json!(4098)),
        (
            "terrain",
            "/generate/stages/1",
            json!({"kind": "thermal", "talus": 89.1}),
        ),
        (
            "terrain",
            "/generate/stages/2",
            json!({"kind": "channels", "lines": [{"points": [{"x": 0, "y": 0}], "width": 1}]}),
        ),
        ("terrain", "/generate/stages/4", json!({"kind": "river"})),
        (
            "terrain",
            "/source",
            json!({"kind": "image", "source": "x.png", "noise": {}}),
        ),
        ("terrain", "/tile", json!(15)),
        ("terrain", "/layers", json!([{"roughness": 1.01}])),
        ("terrain", "/preserve", json!("base/field/cliffs")),
        (
            "terrain",
            "/generate/stages/6/edits/0",
            json!({"kind": "paint", "area": {"kind": "square"}}),
        ),
        (
            "terrain",
            "/generate/stages/6/edits/1",
            json!({"kind": "flatten", "strength": 1.5}),
        ),
        ("theme", "/pack", json!("{\"scheme\":\"dark\"}")),
        (
            "theme",
            "/pack",
            json!({"theme": {"duration": {"flash": "fast"}}}),
        ),
        ("theme", "/ornament", json!({"unknown": "studs"})),
        ("theme", "/color", json!({"scheme": "auto"})),
        ("theme", "/extends", json!(12)),
    ] {
        let mut invalid = fixtures.iter().find(|f| f.0 == kind).unwrap().2.clone();
        *invalid.pointer_mut(pointer).unwrap() = wrong;
        assert!(
            (source_schemas::get(kind).unwrap().schema)()
                .check(&invalid)
                .is_err(),
            "{kind} accepted {pointer}: {invalid}"
        );
    }
    declarations.push_str(r#"
const builtinTheme: ThemeInput = { extends: "@themes/candy", ornament: "studs" };
// @ts-expect-error A heightfield is structured data, not an embedded script path.
const badTerrainSource: TerrainInput = { source: { kind: "heightfield", field: "generate.ts" } };
// @ts-expect-error Geometry comes from the shared model schema, not arbitrary mesh JSON.
const badTerrainStamp: TerrainInput = { generate: {}, edits: [{ kind: "stamp", geometry: { kind: "boxGeometry", desc: { width: "3" } } }] };
// @ts-expect-error Reflected placements retain fixed tuple lengths.
const badTerrainTransform: TerrainInput = { generate: {}, edits: [{ kind: "stamp", geometry: { kind: "boxGeometry", desc: {} }, transform: { position: [1, 2] } }] };
// @ts-expect-error Pack numerical scales retain E2's input type.
const badThemePack: ThemeInput = { pack: { theme: { duration: { flash: "fast" } } } };
// @ts-expect-error Ornament slots are closed, not arbitrary data.
const badThemeSlot: ThemeInput = { ornament: { unknown: "studs" } };
// @ts-expect-error Nested author data is readonly.
validTerrainInput.generate.seed = 2;
"#);
    let dir = TempDir::new("terrain-theme-contract");
    std::fs::write(dir.join("inputs.ts"), declarations).unwrap();
    let check = std::process::Command::new("tsrs")
        .args(["--ignoreConfig", "--strict", "--noEmit", "inputs.ts"])
        .current_dir(&dir)
        .output()
        .expect("pinned tsrs is installed");
    assert!(
        check.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
}
