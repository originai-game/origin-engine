//! Checked FX inputs cross the native transport and bind to host resources.
use og_bundle::fx::cooked::{Effect, Emitter, Resource};
use og_cook::cook::source_schemas::procedural::{EffectInput, ParticlesInput, VfxInput};
use og_render_data as r;
use serde_json::json;

#[test]
fn emission_budget_shares_rgb_without_changing_coverage_or_count() {
    let build = |budget: f32, look: &str| {
        let input = ParticlesInput::schema()
            .decode(json!({
                "look":{"kind":look}, "emissionBudget":budget,
                "rate":8, "lifetime":[0.5,1], "maxParticles":64,
                "bursts":[{"time":0,"count":4,"cycles":3,"interval":0.5}],
                "colorOverLife":[[0,[4,2,1,0.7]]], "randomColorOverLife":[[0,[1,2,8,0.3]]]
            }))
            .unwrap();
        input.build(
            "",
            &mut og_bundle::fx::EmitterLinks {
                texture: &mut |_| unreachable!(),
                array: &mut |_| unreachable!(),
                mesh: &mut |_| unreachable!(),
                emitter: &mut |_| unreachable!(),
                effect: &mut |_| unreachable!(),
            },
            &|_, _, _| unreachable!(),
        )
    };
    // Eight continuous particles and two overlapping bursts of four.
    let e = build(4.0, "emissive").unwrap();
    assert_eq!((e.rate, e.max_particles, e.bursts[0].count), (8.0, 64, 4));
    assert_eq!(e.color_over_life.eval(0.0), [1.0, 0.5, 0.25, 0.7]);
    assert_eq!(
        e.random_color_over_life.unwrap().eval(0.0),
        [0.25, 0.5, 2.0, 0.3]
    );
    assert_eq!(
        build(32.0, "emissive").unwrap().color_over_life.eval(0.0),
        [4.0, 2.0, 1.0, 0.7]
    );
    assert!(build(4.0, "medium").is_err());
}

fn shader_params() -> Vec<r::ShaderParam> {
    vec![
        r::ShaderParam {
            name: "untouched".into(),
            kind: r::ParamKind::Float,
            default: [0.7, 0.0, 0.0, 0.0],
        },
        r::ShaderParam {
            name: "tint".into(),
            kind: r::ParamKind::Vec4,
            default: [0.0; 4],
        },
    ]
}

#[test]
fn checked_fx_fields_round_trip_and_bind_typed_resources() {
    let reference = json!({"$ogRef":"north/texture"});
    let input = EffectInput::schema().decode(json!({
        "main":{"texture":reference,"channel":"blue","uv":{"tile":[2,3],"offset":[0.2,0.7],"rotate":17}},
        "mask":{"texture":{"$ogRef":"north/mask"}},
        "shaderMaps":{"noise":{"$ogRef":"north/grain"},"flow":{"$ogRef":"north/warp"}},
        "erosion":{"kind":"curve","keys":[[0,0.2],[1,0.9]]},
        "color":[3,2,1,0.7],"intensity":{"kind":"random","min":0.4,"max":3},
        "shader":{"$ogRef":"base/shader"},"params":{"tint":[1,0.25,0.5,0.75]}
    })).unwrap();
    let native = Effect::capture(|links| input.build(links), &|id| {
        assert_eq!(id, "base/shader");
        Ok(shader_params())
    })
    .unwrap();
    let bytes = native.to_bytes().unwrap();
    let decoded = Effect::from_bytes(&bytes).unwrap();
    let material = decoded
        .bind(&mut og_bundle::effect::EffectLinks {
            texture: &mut |id| {
                Ok(Some(r::TextureHandle(match id {
                    "north/texture" => 17,
                    "north/mask" => 29,
                    "north/grain" => 37,
                    "north/warp" => 43,
                    _ => panic!("unexpected texture {id}"),
                })))
            },
            // Runtime metadata must not overwrite the defaults/overrides fixed at cook.
            shader: &mut |id| {
                assert_eq!(id, "base/shader");
                Ok(Some((r::ShaderHandle(41), Vec::new())))
            },
        })
        .unwrap();
    assert_eq!(material.main.texture, Some(r::TextureHandle(17)));
    assert_eq!(material.mask.unwrap().texture, Some(r::TextureHandle(29)));
    assert_eq!(
        material.texture_slots(),
        [17, 29, 37, 43].map(|i| Some(r::TextureHandle(i)))
    );
    assert!(material.flow.is_none());
    assert!(material.erosion.as_ref().unwrap().noise.texture.is_none());
    let mut conflict = decoded.clone();
    conflict.data.shader_maps[0] = conflict.data.main.texture;
    assert!(conflict.to_bytes().unwrap_err().contains("shaderMaps.mask"));
    assert_eq!(material.main.channel, r::EffectChannel::Blue);
    assert_eq!(material.main.uv.tile, glam::Vec2::new(2.0, 3.0));
    assert_eq!(material.main.uv.offset, glam::Vec2::new(0.2, 0.7));
    assert_eq!(material.main.uv.rotation, 17.0);
    assert_eq!(material.color, [3.0, 2.0, 1.0, 0.7]);
    assert_eq!(material.intensity, r::EffectValue::Random([0.4, 3.0]));
    assert_eq!(material.erosion.unwrap().amount.eval(0.5, 0.0), 0.55);
    assert_eq!(material.shader, Some(r::ShaderHandle(41)));
    assert_eq!(material.params[0], [0.7, 0.0, 0.0, 0.0]);
    assert_eq!(material.params[1], [1.0, 0.25, 0.5, 0.75]);
    for end in 0..bytes.len() {
        assert!(Effect::from_bytes(&bytes[..end]).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(Effect::from_bytes(&trailing).is_err());
    let mut bad = decoded;
    bad.data.main.texture = Some(r::TextureHandle(u32::MAX));
    assert!(bad.to_bytes().is_err());

    let input = ParticlesInput::schema().decode(json!({
        "maxParticles":257,"rate":19,"lifetime":[0.3,1.7],"look":{"kind":"surface","translucency":0.37},
        "texture":reference,"render":{"kind":"mesh","mesh":{"$ogRef":"north/model"}},
        "shape":{"kind":"mesh","mesh":"sphere"},"effect":{"$ogRef":"north/material"},
        "subEmitters":[{"trigger":"death","emitter":{"$ogRef":"north/child"},"count":3,"inheritVelocity":0.7}],
        "field":{"kind":"asset","asset":{"$ogRef":"north/field"},"strength":0.7,"size":3},
        "sizeOverLife":[[0,0.4],[1,1.3]]
    })).unwrap();
    let native = Emitter::capture(|links| {
        input.build("", links, &|id, strength, size| {
            assert_eq!(id.id, "north/field");
            Ok(r::VectorField::Grid {
                cells: 1,
                strength,
                size,
                vectors: vec![glam::Vec3::new(1.3, -2.7, 3.1)],
            })
        })
    })
    .unwrap();
    let bytes = native.to_bytes().unwrap();
    let decoded = Emitter::from_bytes(&bytes).unwrap();
    let emitter = decoded
        .bind(&mut og_bundle::fx::EmitterLinks {
            texture: &mut |id| {
                assert_eq!(id, "north/texture");
                Ok(Some(r::TextureHandle(47)))
            },
            array: &mut |_| unreachable!(),
            mesh: &mut |mesh| {
                Ok(Some(r::MeshHandle(match mesh {
                    og_bundle::fx::ParticleMesh::Builtin("sphere") => 53,
                    og_bundle::fx::ParticleMesh::Asset("north/model") => 67,
                    _ => panic!("unexpected mesh"),
                })))
            },
            emitter: &mut |id| {
                assert_eq!(id, "north/child");
                Ok(Some(r::EmitterHandle(71)))
            },
            effect: &mut |id| {
                assert_eq!(id, "north/material");
                Ok(Some(r::EffectMaterialHandle(83)))
            },
        })
        .unwrap();
    assert_eq!(emitter.texture, Some(r::TextureHandle(47)));
    assert_eq!(
        emitter.shape,
        r::EmitterShape::Mesh {
            mesh: r::MeshHandle(53)
        }
    );
    assert_eq!(
        emitter.render,
        r::ParticleRender::Mesh {
            mesh: r::MeshHandle(67)
        }
    );
    assert_eq!(emitter.effect, Some(r::EffectMaterialHandle(83)));
    assert_eq!(
        emitter.look,
        Some(r::FxLook::Surface {
            roughness: 1.0,
            translucency: 0.37
        })
    );
    assert_eq!(emitter.sub_emitters[0].emitter, r::EmitterHandle(71));
    assert_eq!(emitter.sub_emitters[0].count, 3);
    assert_eq!(emitter.sub_emitters[0].inherit_velocity, 0.7);
    assert_eq!(
        (emitter.max_particles, emitter.rate, emitter.lifetime),
        (257, 19.0, [0.3, 1.7])
    );
    assert_eq!(emitter.size_over_life.keys, [(0.0, 0.4), (1.0, 1.3)]);
    assert_eq!(
        emitter.field,
        Some(r::VectorField::Grid {
            cells: 1,
            strength: 0.7,
            size: 3.0,
            vectors: vec![glam::Vec3::new(1.3, -2.7, 3.1)]
        })
    );
    for end in 0..bytes.len() {
        assert!(Emitter::from_bytes(&bytes[..end]).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(Emitter::from_bytes(&trailing).is_err());
    let mut bad = decoded;
    bad.resources[0] = Resource::Shader("wrong kind".into());
    assert!(bad.to_bytes().is_err());

    let input = ParticlesInput::schema().decode(json!({"render":{"kind":"sprite","layer":-3},"array":{"asset":{"$ogRef":"base/array"},"layers":7,"mode":{"kind":"life","cycles":2.3}}})).unwrap();
    let native =
        Emitter::capture(|links| input.build("", links, &|_, _, _| unreachable!())).unwrap();
    let decoded = Emitter::from_bytes(&native.to_bytes().unwrap()).unwrap();
    let emitter = decoded
        .bind(&mut og_bundle::fx::EmitterLinks {
            texture: &mut |_| unreachable!(),
            array: &mut |id| {
                assert_eq!(id, "base/array");
                Ok(Some(r::TextureArrayHandle(97)))
            },
            mesh: &mut |_| unreachable!(),
            emitter: &mut |_| unreachable!(),
            effect: &mut |_| unreachable!(),
        })
        .unwrap();
    assert_eq!(emitter.array, Some(r::TextureArrayHandle(97)));
    assert_eq!(emitter.sheet.frames, 7);
    assert_eq!(emitter.sheet.mode, r::SheetMode::OverLife { cycles: 2.3 });
}

#[test]
fn directional_runs_survive_cook_and_must_fit_the_sheet() {
    let capture = |frames| {
        let input = ParticlesInput::schema().decode(json!({
            "texture":{"$ogRef":"base/plume"},
            "sheet":{"columns":5,"rows":4,"frames":frames,"directions":3,"mode":{"kind":"life"},"blend":true}
        })).unwrap();
        Emitter::capture(|links| input.build("", links, &|_, _, _| unreachable!()))
    };
    assert!(capture(20).is_err());
    assert!(capture(21).is_err());
    let bytes = capture(18).unwrap().to_bytes().unwrap();
    let decoded = Emitter::from_bytes(&bytes).unwrap();
    assert_eq!(decoded.data.sheet.directions, 3);
    assert_eq!(decoded.data.sheet.frames, 18);
}

#[test]
fn checked_vfx_timeline_preserves_native_fields_and_seeded_draws() {
    use og_bundle::vfx::{Vfx, VfxInstance, VfxKind};
    let input = VfxInput::schema().decode(json!({"duration":2.3,"params":[{"name":"other","default":0.7},{"name":"power","default":0.3}],
        "events":[{"time":0.7,"name":"later"},{"time":0.3,"name":"earlier"},{"time":0.7,"name":"same-time"}],
        "elements":[
            {"node":{"kind":"emitter","asset":{"$ogRef":"north/emitter"},"seed":16777219},"at":0.2,"until":0.9,"offset":[1,2,3],"when":"power","amount":"other"},
            {"node":{"kind":"beam","to":[1,3,2],"stretch":"power","jitterRate":12,"forks":5},"at":0.2,"life":0.4},
            {"node":{"kind":"mesh","shape":{"kind":"ring","ring":{"band":1,"width":[0,1,0.5]}},"effect":{"$ogRef":"north/slash"}},"life":0.4},
            {"node":{"kind":"solid","shape":{"kind":"spikes","broken":0.25}},"life":0.4}
        ]})).unwrap();
    let native = input.build().unwrap();
    assert_eq!(
        native
            .events
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>(),
        ["earlier", "later", "same-time"]
    );
    assert_eq!(native.elements[0].when, Some(1));
    assert_eq!(native.elements[0].amount, Some(0));
    assert_eq!(native.elements[1].stretch, Some(1));
    // Forks alone make lightning: joints to leave from, and a jitter by its length.
    let VfxKind::Beam { path, .. } = &native.elements[1].kind else {
        panic!("a beam");
    };
    assert_eq!((path.segments, path.jitter_rate, path.forks), (32, 12.0, 5));
    assert!((path.jitter - 14.0_f32.sqrt() * 0.05).abs() < 1e-6);
    assert_eq!(native.elements[0].offset, glam::Vec3::new(1.0, 2.0, 3.0));
    assert!((native.elements[0].life - 0.7).abs() < 0.000001);
    assert!(
        matches!(&native.elements[0].kind,VfxKind::Emitter{id,seed:16777219,..} if id=="north/emitter")
    );
    let bytes = native.to_bytes().unwrap();
    let decoded = Vfx::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, native);
    for seed in [0, 83, u32::MAX] {
        let instance = VfxInstance {
            id: 12345,
            seed,
            transform: glam::Mat4::from_translation(glam::Vec3::new(1.3, -2.7, 0.9)),
            scale: 1.7,
            tint: glam::Vec3::new(0.3, 0.7, 0.9),
            hue: 0.23,
            values: native.values(&[0.37, 0.73]),
        };
        for tick in [0u32, 12, 24, 54, 90] {
            let elapsed = f64::from(tick) / 60.0;
            assert_eq!(
                decoded.draws_at(&instance, elapsed, 5, 60.0, None),
                native.draws_at(&instance, elapsed, 5, 60.0, None)
            );
        }
    }
    for end in 0..bytes.len() {
        assert!(Vfx::from_bytes(&bytes[..end]).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(Vfx::from_bytes(&trailing).is_err());
    let mut bad = decoded;
    bad.elements[1].stretch = Some(2);
    assert!(bad.to_bytes().is_err());
    for element in [
        json!({"node":{"kind":"glow"},"at":0.2,"until":0.1}),
        json!({"node":{"kind":"glow"},"life":0.4,"until":0.9}),
        json!({"node":{"kind":"glow"},"life":0.4,"when":"missing"}),
        json!({"node":{"kind":"glow"},"at":2.5,"life":0.1}),
        json!({"node":{"kind":"glow"},"at":1.5,"life":0.6}),
        json!({"node":{"kind":"trail","width":[-0.1,0]},"life":0.4}),
        json!({"node":{"kind":"beam","forks":3,"segments":2},"life":0.4}),
    ] {
        let declaration = json!({"duration":2,"elements":[element]});
        assert!(
            !matches!(VfxInput::schema().decode(declaration.clone()), Ok(v) if v.build().is_ok()),
            "{declaration}"
        );
    }
    // A looping effect's end is its next start: an event there is refused.
    let looped =
        json!({"duration":1,"looping":true,"events":[{"time":1,"name":"x"}],"elements":[]});
    assert!(
        VfxInput::schema()
            .decode(looped)
            .unwrap()
            .build()
            .is_err_and(|e| e.contains("write time 0"))
    );
}

#[test]
fn look_and_mood_colors_resolve_at_cook_and_recook_on_change() {
    use og_anim::cooked::BundleAnim;
    use og_bundle::runtime::Bundle;

    let temp = crate::temp::TempDir::new("og-cook-vfx-look");
    let root = temp.as_path();
    crate::init_project(root);
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write("assets/palettes/pal.hex", "ff3300\n00cc88\n");
    write(
        "content/look.ts",
        "import {file,ref} from '@origingame/engine/author';\n\
         export default file.look({\n\
           mood:'cold',\n\
           ArtLine:{width:1,color:'#40f0ff'},\n\
           ArtPalette:{colors:ref('base/palettes/pal'),accents:[1,0]},\n\
         });\n",
    );
    write(
        "project.ts",
        "import {defineProject,ref} from '@origingame/engine/author';\n\
         export default defineProject({id:'vfx-look',name:'vfx-look',entry:'src/main.ts',look:ref('base/look')});\n",
    );
    write(
        "content/fx/slash2d.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.vfx2d({\n\
           recipe:{\n\
             w:16,h:16,frames:4,fps:12,outline:'outside',outlineColor:'$lookOutline',\n\
             layers:[{type:'flash',r:0.6,dur:1}]\n\
           }\n\
         });\n",
    );
    write(
        "content/fx/sparks.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.particles({\n\
           rate:20,lifetime:[0.2,0.2],\n\
           color:{kind:'lookAccent',index:0,alpha:0.9}\n\
         });\n",
    );
    write(
        "content/fx/mat.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.effect({\n\
           color:{kind:'moodTinted',base:[1,1,1,0.8],moodWeight:1}\n\
         });\n",
    );
    write(
        "content/fx/combo.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.vfx({\n\
           duration:0.5,\n\
           elements:[\n\
             {life:0.5,node:{kind:'light',color:{kind:'lookAccent',index:1}}},\n\
             {life:0.5,node:{kind:'glow',color:{kind:'lookOutline',alpha:0.75}}}\n\
           ]\n\
         });\n",
    );

    let opts = og_cook::CookOptions::default();
    let report = og_cook::cook_project(root, &opts).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    // 1. vfx2d `$lookOutline` baked with cyan (#40f0ff), not default dark brown (#2a1a10).
    let sheet = bundle.load_flipbook("base/fx/slash2d").unwrap();
    let tex = bundle
        .load_texture(&sheet.texture)
        .unwrap()
        .to_texture_data()
        .unwrap();
    let has_cyan = tex
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] > 200 && p[0] < 100 && p[1] > 200 && p[2] > 200);
    assert!(
        has_cyan,
        "vfx2d sheet with $lookOutline must contain cyan outline pixels from Look ArtLine.color"
    );

    // 2. Emitter accent[0] = palette index 1 (#00cc88 -> green-cyan, high G, ~0 R) and keeps color_source.
    let sparks = bundle
        .emitter("base/fx/sparks", &bundle.read("base/fx/sparks").unwrap())
        .unwrap();
    assert_eq!(
        sparks.data.color_source,
        Some(r::ColorSource::LookAccent {
            index: 0,
            alpha: 0.9
        })
    );
    assert!(
        sparks.data.color[0] < 0.02 && sparks.data.color[1] > 0.5 && sparks.data.color[2] > 0.2,
        "sparks color should resolve to palette[1] #00cc88, got {:?}",
        sparks.data.color
    );

    // 3. Effect moodTinted with cold mood (blue > red) and keeps color_source.
    let mat = bundle
        .effect("base/fx/mat", &bundle.read("base/fx/mat").unwrap())
        .unwrap();
    assert!(mat.data.color_source.is_some());
    assert!(
        mat.data.color[2] > mat.data.color[0],
        "cold mood effect should have blue > red, got {:?}",
        mat.data.color
    );

    // 4. Composed VFX light (accent[1] = palette[0] #ff3300 -> red > green) and glow (lookOutline cyan).
    let combo = bundle
        .vfx("base/fx/combo", &bundle.read("base/fx/combo").unwrap())
        .unwrap();
    assert!(combo.elements[0].color_source.is_some());
    assert!(combo.elements[1].color_source.is_some());
    match &combo.elements[0].kind {
        og_bundle::vfx::VfxKind::Light { color, .. } => {
            assert!(
                color[0] > 0.9 && color[1] < 0.1 && color[2] < 0.02,
                "light color should resolve to palette[0] #ff3300, got {:?}",
                color
            );
        }
        other => panic!("expected light, got {other:?}"),
    }
    match &combo.elements[1].kind {
        og_bundle::vfx::VfxKind::Glow { color, .. } => {
            assert!(
                color[0] < 0.1
                    && color[1] > 0.8
                    && color[2] > 0.9
                    && (color[3] - 0.75).abs() < 1e-4,
                "glow color should resolve to cyan outline with alpha 0.75, got {:?}",
                color
            );
        }
        other => panic!("expected glow, got {other:?}"),
    }

    // 5. Changing the Look invalidates stamps and updates cooked sheet & FX colours.
    write(
        "content/look.ts",
        "import {file,ref} from '@origingame/engine/author';\n\
         export default file.look({\n\
           mood:'warm',\n\
           ArtLine:{width:1,color:'#ff00aa'},\n\
           ArtPalette:{colors:ref('base/palettes/pal'),accents:[0,1]},\n\
         });\n",
    );
    let report2 = og_cook::cook_project(root, &opts).unwrap();
    assert!(report2.ok(), "{:?}", report2.errors());
    let bundle2 = Bundle::open(&root.join("cooked")).unwrap();
    let tex2 = bundle2
        .load_texture(&sheet.texture)
        .unwrap()
        .to_texture_data()
        .unwrap();
    let has_magenta = tex2
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] > 200 && p[0] > 200 && p[1] < 40 && p[2] > 120);
    assert!(
        has_magenta,
        "recooked vfx2d sheet must pick up new magenta #ff00aa outline"
    );
    let mat2 = bundle2
        .effect("base/fx/mat", &bundle2.read("base/fx/mat").unwrap())
        .unwrap();
    assert!(
        mat2.data.color[0] > mat2.data.color[2],
        "warm mood effect should have red > blue after recook, got {:?}",
        mat2.data.color
    );
}

/// Lit pieces are a look only particles draw. An effect material and a visual effect's
/// mesh, trail and beam refuse it where it is written, not at cook.
#[test]
fn looks_only_particles_draw_are_refused_on_effect_materials_and_vfx_elements() {
    let effect =
        |look: &serde_json::Value| EffectInput::schema().decode(json!({"look":look})).is_ok();
    let particles = |look: &serde_json::Value| {
        ParticlesInput::schema()
            .decode(json!({"look":look}))
            .is_ok()
    };
    let vfx = |kind: &str, look: &serde_json::Value| {
        let mut node = json!({"kind":kind,"look":look});
        if kind == "mesh" {
            node["shape"] = json!({"kind":"sphere"});
            node["effect"] = json!({"$ogRef":"north/effect"});
        }
        VfxInput::schema()
            .decode(json!({"duration":1,"elements":[{"node":node}]}))
            .is_ok()
    };
    for look in [
        json!({"kind":"emissive"}),
        json!({"kind":"medium"}),
        json!({"kind":"multiply"}),
        json!({"kind":"subtract"}),
        json!({"kind":"distortion","strength":0.05}),
    ] {
        assert!(effect(&look) && particles(&look), "{look}");
        assert!(
            ["mesh", "trail", "beam"].iter().all(|k| vfx(k, &look)),
            "{look}"
        );
    }
    let look = json!({"kind":"surface"});
    assert!(particles(&look) && !effect(&look));
    assert!(!["mesh", "trail", "beam"].iter().any(|k| vfx(k, &look)));
}

#[test]
fn inline_vfx_nodes_curve_easing_and_effect_shader_validation() {
    use og_bundle::runtime::Bundle;

    let temp = crate::temp::TempDir::new("og-cook-vfx-inline");
    let root = temp.as_path();
    crate::init_project(root);
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    // External texture + valid effect hook shader referenced from inside inline nodes!
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let tex_path = root.join("assets/fx/dot.png");
    std::fs::create_dir_all(tex_path.parent().unwrap()).unwrap();
    std::fs::write(tex_path, png).unwrap();
    write(
        "content/fx/dot.ts",
        "import {file} from '@origingame/engine/author';\nexport default file.import({kind:'texture',source:'assets/fx/dot.png'});\n",
    );
    write(
        "content/fx/hook.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.shader({\n\
           code: 'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return vec4<f32>(c.rgb * (0.5 + 0.5 * h.front), c.a * (1.0 - effect_life())); }'\n\
         });\n",
    );
    write(
        "content/fx/single.ts",
        "import {file,ref} from '@origingame/engine/author';\n\
         export default file.vfx({\n\
           duration: 1.5,\n\
           sustain: [0.3, 1.0],\n\
           elements: [\n\
             {\n\
               node: {\n\
                 kind: 'emitter',\n\
                 asset: {\n\
                   rate: 25,\n\
                   effect: { main: { texture: ref('base/fx/dot') }, erosion: 0.3 },\n\
                   lifetime: [0.3, 0.3],\n\
                   texture: ref('base/fx/dot'),\n\
                   sizeOverLife: { keys: [[0, 0], [1, 1]], ease: 'in' },\n\
                   speedOverLife: { keys: [[0, 0], [1, 1]], ease: 'out' },\n\
                   spinOverLife: { keys: [[0, 0], [1, 1]], ease: 'in-out' },\n\
                   rateOverTime: { keys: [[0, 1], [0.5, 0]], ease: 'hold' }\n\
                 }\n\
               }\n\
             },\n\
             {\n\
               at: 0.3, life: 0.7,\n\
               node: {\n\
                 kind: 'mesh',\n\
                 shape: { kind: 'ring' },\n\
                 effect: {\n\
                   shader: ref('base/fx/hook'),\n\
                   alpha: { kind: 'curve', keys: [[0, 1], [1, 0]], ease: 'out' }\n\
                 }\n\
               }\n\
             },\n\
             {\n\
               at: 0.0, life: 1.0,\n\
               node: {\n\
                 kind: 'trail',\n\
                 color: [1, 0.5, 0, 1],\n\
                 tailColor: [0, 0.2, 1, 0],\n\
                 look: { kind: 'emissive', opacity: 0.5 }\n\
               }\n\
             },\n\
             {\n\
               at: 0.0, life: 1.0,\n\
               node: {\n\
                 kind: 'beam',\n\
                 to: [0, 2, 0],\n\
                 look: { kind: 'emissive', opacity: 0.25 }\n\
               }\n\
             }\n\
           ]\n\
         });\n",
    );

    let opts = og_cook::CookOptions::default();
    let report = og_cook::cook_project(root, &opts).unwrap();
    assert!(report.ok(), "{:?}", report.errors());

    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let vfx = bundle
        .vfx("base/fx/single", &bundle.read("base/fx/single").unwrap())
        .unwrap();
    assert_eq!(vfx.sustain, Some([0.3, 1.0]));
    assert!(matches!(
        &vfx.elements[0].kind,
        og_bundle::vfx::VfxKind::Emitter { id, .. } if id == "base/fx/single#emitter-0"
    ));
    assert!(matches!(
        &vfx.elements[1].kind,
        og_bundle::vfx::VfxKind::Mesh { effect, .. } if effect == "base/fx/single#effect-1"
    ));
    assert!(matches!(
        &vfx.elements[2].kind,
        og_bundle::vfx::VfxKind::Trail {
            tail_color: Some([0.0, 0.2, 1.0, 0.0]),
            look: r::FxLook::Emissive { opacity, .. },
            ..
        } if (*opacity - 0.5).abs() < 1e-5
    ));
    assert!(matches!(
        &vfx.elements[3].kind,
        og_bundle::vfx::VfxKind::Beam {
            look: r::FxLook::Emissive { opacity, .. },
            ..
        } if (*opacity - 0.25).abs() < 1e-5
    ));

    // Derived inline emitter & effect blobs exist in the bundle with eased curves baked <= 8 keys.
    let em = bundle
        .emitter(
            "base/fx/single#emitter-0",
            &bundle.read("base/fx/single#emitter-0").unwrap(),
        )
        .unwrap();
    // The material written inside the emitter is an asset beside it.
    let own = "base/fx/single#effect-0";
    assert!(em.data.effect.is_some());
    assert!(
        em.resources
            .iter()
            .any(|x| matches!(x, Resource::Effect(id) if id == own))
    );
    let own = bundle.effect(own, &bundle.read(own).unwrap()).unwrap();
    assert!((own.data.erosion.unwrap().amount.eval(0.5, 0.0) - 0.3).abs() < 1e-5);
    assert_eq!(em.data.size_over_life.keys.len(), r::MAX_CURVE_KEYS);
    assert!(
        (em.data.size_over_life.eval(0.5) - 0.25).abs() < 0.03,
        "ease-in midpoint should be ~0.25, got {}",
        em.data.size_over_life.eval(0.5)
    );
    assert!(
        (em.data.speed_over_life.as_ref().unwrap().eval(0.5) - 0.75).abs() < 0.03,
        "ease-out midpoint should be ~0.75, got {}",
        em.data.speed_over_life.as_ref().unwrap().eval(0.5)
    );
    assert!(
        (em.data.spin_over_life.as_ref().unwrap().eval(0.25) - 0.15625).abs() < 0.04,
        "ease-in-out at 0.25 should be ~0.156"
    );
    let hold = em.data.rate_over_time.as_ref().unwrap();
    assert!(
        (hold.eval(0.49) - 1.0).abs() < 1e-4 && hold.eval(0.5).abs() < 1e-4,
        "hold curve must hold 1.0 until 0.5 then step to 0.0: {:?}",
        hold.keys
    );

    let ef = bundle
        .effect(
            "base/fx/single#effect-1",
            &bundle.read("base/fx/single#effect-1").unwrap(),
        )
        .unwrap();
    assert!(ef.data.shader.is_some());
    assert!(
        (ef.data.alpha.eval(0.5, 0.0) - 0.25).abs() < 0.03,
        "ease-out alpha 1->0 at 0.5 should be ~0.25, got {}",
        ef.data.alpha.eval(0.5, 0.0)
    );

    // Invalid effect shader (lit-only `material.base_color`) must fail cook via naga effect hook check.
    write(
        "content/fx/bad_lit_only.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.shader({\n\
           code: 'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return material.base_color * c; }'\n\
         });\n",
    );
    write(
        "content/fx/bad_effect.ts",
        "import {file,ref} from '@origingame/engine/author';\n\
         export default file.effect({ shader: ref('base/fx/bad_lit_only') });\n",
    );
    let bad_lit = og_cook::cook_project(root, &opts);
    let err = match bad_lit {
        Ok(rep) => {
            assert!(
                !rep.ok(),
                "lit-only shader attached to effect must fail cook"
            );
            format!("{:?}", rep.errors())
        }
        Err(e) => e.to_string(),
    };
    assert!(
        err.contains("bad_lit_only") || err.contains("WGSL") || err.contains("validation"),
        "expected effect shader validation error, got: {err}"
    );

    // Invalid effect shader (`mode: 'sprite'`) must fail cook.
    let _ = std::fs::remove_file(root.join("content/fx/bad_lit_only.ts"));
    write(
        "content/fx/sprite_mode.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.shader({\n\
           mode: { kind: 'sprite' },\n\
           code: 'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c; }'\n\
         });\n",
    );
    write(
        "content/fx/bad_effect.ts",
        "import {file,ref} from '@origingame/engine/author';\n\
         export default file.effect({ shader: ref('base/fx/sprite_mode') });\n",
    );
    let bad_mode = og_cook::cook_project(root, &opts);
    let err2 = match bad_mode {
        Ok(rep) => {
            assert!(
                !rep.ok(),
                "sprite-mode shader attached to effect must fail cook"
            );
            format!("{:?}", rep.errors())
        }
        Err(e) => e.to_string(),
    };
    assert!(
        err2.contains("hooks"),
        "expected hooks-mode refusal error, got: {err2}"
    );
}

/// `file.surface` gives the maps `og.procgen.surface` makes from the same parameters, each under
/// its own id, as close as block compression keeps them. Height is in the colour's alpha, so the
/// colour of the deepest texels, alpha 0, is the generator's too.
#[test]
fn a_surface_cooks_to_the_maps_the_runtime_makes() {
    use og_api::wire;
    let temp = crate::temp::TempDir::new("og-cook-surface");
    let root = temp.as_path();
    crate::init_project(root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let desc = json!({
        "pattern": "soil", "side": 128, "size": {"x": 1.2, "y": 0.8}, "relief": 0.02,
        "color": {"r": 0.4, "g": 0.15, "b": 0.08}, "moisture": 0.5, "weathering": 1, "seed": 5
    });
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';\n\
         export default defineProject({id:'surface',name:'surface',entry:'src/main.ts'});\n",
    );
    write("src/main.ts", "export {};\n");
    write(
        "content/wall.ts",
        &format!(
            "import {{file}} from '@origingame/engine/author';\nexport default file.surface({desc});\n"
        ),
    );
    let report = og_cook::cook_project(root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = og_bundle::runtime::Bundle::open(&root.join("cooked")).unwrap();

    let made =
        og_generation::og_procgen_surface(Some(&wire::encode_value(&wire::WireValue::from(desc))))
            .unwrap();
    let deep: Vec<bool> = made.albedo.chunks(4).map(|p| p[3] == 0).collect();
    assert!(deep.contains(&true) && deep.contains(&false));
    for (id, rgba, channels) in [
        ("base/wall", &made.albedo, 4),
        ("base/wall#normal", &made.normal, 2),
        ("base/wall#orm", &made.orm, 3),
    ] {
        let cooked = bundle.load_texture(id).unwrap().to_texture_data().unwrap();
        assert_eq!(
            (cooked.width, cooked.height),
            (made.side, made.side),
            "{id}"
        );
        for of in [true, false] {
            let off: Vec<u32> = (cooked.rgba.chunks(4).zip(rgba.chunks(4)).zip(&deep))
                .filter(|(_, deep)| **deep == of)
                .flat_map(|((a, b), _)| (0..channels).map(|i| u32::from(a[i].abs_diff(b[i]))))
                .collect();
            let mean = f64::from(off.iter().sum::<u32>()) / off.len() as f64;
            assert!(mean < 8.0, "{id}, deepest {of}: {mean} of 255 off");
        }
    }
}

/// `file.surface` composes its three textures from image files: their shape kept, square or not,
/// each channel from the map it is said to hold, smaller maps brought to the largest, and a normal
/// map whose green points down turned up.
#[test]
fn a_surface_cooks_from_the_images_of_its_maps() {
    let temp = crate::temp::TempDir::new("og-cook-scan");
    let root = temp.as_path();
    crate::init_project(root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';\n\
         export default defineProject({id:'scan',name:'scan',entry:'src/main.ts'});\n",
    );
    write("src/main.ts", "export {};\n");
    std::fs::create_dir_all(root.join("assets/rock")).unwrap();
    // The left half of each map differs from the right one.
    let save = |name: &str, (w, h): (u32, u32), left: [u8; 3], right: [u8; 3]| {
        image::RgbImage::from_fn(w, h, |x, _| {
            image::Rgb(if x < w / 2 { left } else { right })
        })
        .save(root.join("assets/rock").join(name))
        .unwrap();
    };
    save("color.png", (128, 64), [200, 40, 40], [40, 40, 200]);
    save("normal.png", (128, 64), [128, 200, 230], [128, 60, 230]);
    save("packed.png", (128, 64), [250, 60, 10], [100, 180, 220]);
    save("small.png", (64, 32), [90; 3], [220; 3]);
    save("square.png", (64, 64), [90; 3], [220; 3]);
    // Displacement as it is usually saved: an EXR of one channel.
    {
        use exr::prelude::*;
        let depth = SpecificChannels::build()
            .with_channel("Y")
            .with_pixel_fn(|p: Vec2<usize>| {
                (if p.x() < 32 {
                    90f32 / 255.0
                } else {
                    220.0 / 255.0
                },)
            });
        (Image::from_channels((64, 32), depth).write())
            .to_file(root.join("assets/rock/depth.exr"))
            .unwrap();
    }
    let surface = |fields: &str| {
        write(
            "content/rock.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author';\nexport default file.surface({{{fields}}});\n"
            ),
        );
        match og_cook::cook_project(root, &og_cook::CookOptions::default()) {
            Ok(report) if report.ok() => Ok(()),
            Ok(report) => Err(format!("{:?}", report.errors())),
            Err(e) => Err(e.to_string()),
        }
    };
    // The texels a quarter in from the left and from the right.
    let texels = |id: &str| {
        let bundle = og_bundle::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let t = bundle.load_texture(id).unwrap().to_texture_data().unwrap();
        assert_eq!((t.width, t.height), (128, 64), "{id}");
        [32, 96].map(|x| {
            let at = (32 * t.width as usize + x) * 4;
            [0, 1, 2, 3].map(|c| i32::from(t.rgba[at + c]))
        })
    };
    let near = |id: &str, got: [[i32; 4]; 2], want: [[i32; 4]; 2], channels: usize| {
        for (got, want) in got.iter().zip(&want) {
            for c in 0..channels {
                assert!(
                    (got[c] - want[c]).abs() <= 12,
                    "{id}: {got:?}, not {want:?}"
                );
            }
        }
    };

    surface(
        "maps:{color:'assets/rock/color.png',normal:'assets/rock/normal.png',\
         roughness:'assets/rock/packed.png',metalness:'assets/rock/packed.png',\
         occlusion:'assets/rock/small.png',height:'assets/rock/depth.exr'},normalGreen:'down'",
    )
    .unwrap();
    let color = texels("base/rock");
    near("color", color, [[200, 40, 40, 90], [40, 40, 200, 220]], 4);
    let normal = texels("base/rock#normal");
    near("normal", normal, [[128, 55, 0, 0], [128, 195, 0, 0]], 2);
    let orm = texels("base/rock#orm");
    near("orm", orm, [[90, 60, 10, 0], [220, 180, 220, 0]], 3);

    // An image changed is cooked again. Green is up, and no metal, when nothing says otherwise.
    save("normal.png", (128, 64), [128, 60, 230], [128, 200, 230]);
    surface(
        "maps:{color:'assets/rock/color.png',normal:'assets/rock/normal.png',\
         roughness:'assets/rock/packed.png'}",
    )
    .unwrap();
    let normal = texels("base/rock#normal");
    near("normal", normal, [[128, 60, 0, 0], [128, 200, 0, 0]], 2);
    let orm = texels("base/rock#orm");
    near("orm", orm, [[255, 60, 0, 0], [255, 180, 0, 0]], 3);

    for (fields, said) in [
        (
            "maps:{color:'assets/rock/color.png',height:'assets/rock/square.png'}",
            ["assets/rock/square.png", "one shape"],
        ),
        (
            "maps:{color:'assets/rock/color.png'},pattern:'stone',relief:0.01",
            ["maps", "pattern"],
        ),
        (
            "maps:{normal:'assets/rock/normal.png'}",
            ["/maps", "color is missing"],
        ),
    ] {
        let refused = surface(fields).unwrap_err();
        for said in said {
            assert!(refused.contains(said), "{said}: {refused}");
        }
    }
}

/// A model's material wears a `file.surface` at its real size: a repeat every `size` metres on a
/// box whose uvs are 0 to 1 a face, and its own images one every `tile`. A rock of no named
/// material is stone, with maps.
#[test]
fn a_model_wears_a_surface_in_metres_and_a_bare_rock_is_stone() {
    let temp = crate::temp::TempDir::new("og-cook-worn");
    let root = temp.as_path();
    crate::init_project(root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let model = |file: &str, imports: &str, items: &str| {
        write(
            file,
            &format!(
                "import {{file}} from '@origingame/engine/author';{imports}\n\
                 export default file.model({{kind:'geometry',desc:{{items:[{items}]}}}});\n"
            ),
        );
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';\n\
         export default defineProject({id:'worn',name:'worn',entry:'src/main.ts'});\n",
    );
    write("src/main.ts", "export {};\n");
    write(
        "content/wall.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.surface({pattern:'soil',side:128,size:{x:0.5,y:0.25},color:{r:0.4,g:0.15,b:0.08},seed:5});\n",
    );
    let wall = "import {ref} from '@origingame/engine/author';";
    let block = "{name:'block',input:{kind:'part',desc:{material:'wall',geometry:{kind:'boxGeometry',desc:{}}}}}";
    model(
        "content/block.ts",
        wall,
        &format!(
            "{{name:'wall',input:{{kind:'material',desc:{{surface:ref('base/wall')}}}}}},{block}"
        ),
    );
    std::fs::create_dir_all(root.join("assets")).unwrap();
    image::RgbImage::from_fn(4, 4, |x, y| image::Rgb([x as u8 * 60, y as u8 * 60, 0]))
        .save(root.join("assets/scan.png"))
        .unwrap();
    model(
        "content/scan.ts",
        "",
        &format!(
            "{{name:'wall',input:{{kind:'material',desc:{{map:'assets/scan.png',tile:[0.5,0.25]}}}}}},{block}"
        ),
    );
    write(
        "content/photo.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.surface({maps:{color:'assets/scan.png'},size:{x:0.5,y:0.25}});\n",
    );
    model(
        "content/photographed.ts",
        wall,
        &format!(
            "{{name:'wall',input:{{kind:'material',desc:{{surface:ref('base/photo')}}}}}},{block}"
        ),
    );
    model(
        "content/rock.ts",
        "",
        "{name:'rock',input:{kind:'part',desc:{geometry:{kind:'rockGeometry',desc:{}}}}}",
    );
    let report = og_cook::cook_project(root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = og_bundle::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let texture = |m: &og_cook::runtime::CookedModel, t: Option<usize>| {
        let id = &m.textures[t.expect("a map")].id;
        bundle.load_texture(id).unwrap().to_texture_data().unwrap()
    };

    let m = bundle.load_model("base/block").unwrap();
    // Drawn from the declaration's own textures, not from copies.
    let id = |t: Option<usize>| m.textures[t.expect("a map")].id.as_str();
    assert_eq!(id(m.materials[0].base_color_texture), "base/wall");
    assert_eq!(id(m.materials[0].normal_texture), "base/wall#normal");
    let photographed = bundle.load_model("base/photographed").unwrap();
    let color = photographed.materials[0].base_color_texture.expect("a map");
    assert_eq!(photographed.textures[color].id, "base/photo");
    for m in [&m, &photographed, &bundle.load_model("base/scan").unwrap()] {
        let uvs: Vec<_> = (m.primitives[0].vertices.iter())
            .map(|v| glam::Vec2::from(v.uv))
            .collect();
        let low = uvs.iter().copied().reduce(glam::Vec2::min).unwrap();
        let high = uvs.iter().copied().reduce(glam::Vec2::max).unwrap();
        assert!(
            (high - low).abs_diff_eq(glam::Vec2::new(2.0, 4.0), 1e-3),
            "{low} to {high}"
        );
    }

    let m = bundle.load_model("base/rock").unwrap();
    let stone = &m.materials[m.primitives[0].material];
    for t in [
        stone.base_color_texture,
        stone.normal_texture,
        stone.metallic_roughness_texture,
    ] {
        let map = texture(&m, t);
        assert!(
            map.rgba.chunks(4).any(|p| p != &map.rgba[..4]),
            "a plain map"
        );
    }

    write("assets/a.png", "");
    model(
        "content/block.ts",
        wall,
        &format!(
            "{{name:'wall',input:{{kind:'material',desc:{{surface:ref('base/wall'),map:'assets/a.png'}}}}}},{block}"
        ),
    );
    let refused = match og_cook::cook_project(root, &og_cook::CookOptions::default()) {
        Ok(report) => format!("{:?}", report.errors()),
        Err(e) => e.to_string(),
    };
    assert!(refused.contains("brings every map"), "{refused}");
    model(
        "content/block.ts",
        wall,
        &format!(
            "{{name:'wall',input:{{kind:'material',desc:{{surface:ref('base/wall')}}}}}},{block}"
        ),
    );
    write(
        "content/photo.ts",
        "import {file} from '@origingame/engine/author';\n\
         export default file.surface({maps:{color:'assets/scan.png'}});\n",
    );
    let refused = match og_cook::cook_project(root, &og_cook::CookOptions::default()) {
        Ok(report) => format!("{:?}", report.errors()),
        Err(e) => e.to_string(),
    };
    assert!(refused.contains("'base/photo' has no `size`"), "{refused}");

    // A cooked vertex cannot hold a colour past 1: said, not cut off.
    model(
        "content/block.ts",
        "",
        "{name:'bright',input:{kind:'part',desc:{geometry:{kind:'bufferGeometry',desc:{\
         positions:[0,0,0, 1,0,0, 0,1,0],colors:[1,0,0.5, 1,1.5,0, 0,1,1]}}}}}",
    );
    let refused = match og_cook::cook_project(root, &og_cook::CookOptions::default()) {
        Ok(report) => format!("{:?}", report.errors()),
        Err(e) => e.to_string(),
    };
    for said in ["base/block", "part 'bright'", "colors[4] is 1.5"] {
        assert!(refused.contains(said), "{said}: {refused}");
    }
}
