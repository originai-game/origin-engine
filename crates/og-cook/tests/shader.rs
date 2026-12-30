//! TS shader-family cook/load contract: native backend validation, parameter
//! order, captured WGSL inputs, module identities and no author text fallback.
use og_cook::runtime::Bundle;
use og_cook::{CookOptions, cook_project};

/// The material hooks the shader cooks (og-tests' dissolve, read where it lives).
const DISSOLVE_WGSL: &str = include_str!("../../og-tests/assets/shaders/dissolve.wgsl");

/// The parameters `DISSOLVE` declares, as the cook resolves them.
fn dissolve_params() -> Vec<og_render_data::ShaderParam> {
    use og_render_data::{ParamKind, ShaderParam};
    let param = |name: &str, kind, default| ShaderParam {
        name: name.into(),
        kind,
        default,
    };
    vec![
        param("amount", ParamKind::Float, [0.0; 4]),
        param("scale", ParamKind::Float, [3.0, 0.0, 0.0, 0.0]),
        param("edgeWidth", ParamKind::Float, [0.08, 0.0, 0.0, 0.0]),
        param("edgeColor", ParamKind::Vec3, [4.0, 1.6, 0.4, 0.0]),
    ]
}

const DISSOLVE: &str = r#"import {file,input} from '@origingame/engine/author';
import {scale} from '../lib/scale.ts';
export default file.shader({
  code:input.text('sources/dissolve.wgsl'),
  params:[{name:'amount',kind:'float'}, {name:'scale',kind:'float',default:scale},
          {name:'edgeWidth',kind:'float',default:0.08},
          {name:'edgeColor',kind:'color',default:[4,1.6,0.4]}]
});"#;

fn write(root: &std::path::Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn shader_graph_cooks_as_a_shared_material_and_effect_hook() {
    let root = crate::temp::TempDir::new("typed-shader-graph");
    crate::init_project(&root);
    write(
        &root,
        "content/halo.ts",
        r#"import {file} from '@origingame/engine/author';
export default file.shader({
  params:[{name:'hot',kind:'color',default:[4,1.6,0.4]}],
  code:{
    nodes:[
      {kind:'polar',name:'ring',uv:'uv'},
      {kind:'transform',name:'tiles',uv:'ring',scale:[26,4],offset:[0,0]},
      {kind:'interior',name:'room',uv:'tiles',size:[5,3,4]},
      {kind:'scroll',name:'flow',uv:'room.xy',speed:[1,-2],time:'time'},
      {kind:'noise',name:'grain',uv:'flow'},
      {kind:'noise3',name:'volume',position:'world',scale:3},
      {kind:'worley',name:'cells',position:'local',scale:5},
      {kind:'curl',name:'swirl',uv:'flow'},
      {kind:'multiply',name:'amount',a:'volume',b:0.04},
      {kind:'distort',name:'warp',uv:'local.xy',offset:'swirl',strength:'amount'},
      {kind:'sample',name:'tex',uv:'warp'},
      {kind:'sample',name:'cell',source:'frame',uv:'local.xy'},
      {kind:'sample',name:'stencil',source:'mask',uv:'uv'},
      {kind:'sample',name:'cloud',source:'noise',uv:'flow'},
      {kind:'sample',name:'field',source:'flow',uv:'warp'},
      {kind:'mix',name:'ink',a:'cloud.rgb',b:'field.rgb',factor:'stencil.r'},
      {kind:'mix',name:'base',a:'tex.rgb',b:'ink',factor:'cell.a'},
      {kind:'mask',name:'band',value:'ring.y',start:0.3,end:1,feather:0.2},
      {kind:'erode',name:'cut',value:'grain',amount:'life',softness:0.12},
      {kind:'mask',name:'touch',value:'gap',start:0,end:0.4,feather:0.2},
      {kind:'multiply',name:'met',a:'band',b:'touch'},
      {kind:'multiply',name:'opacity',a:'met',b:'cut'},
      {kind:'multiply',name:'coverage',a:'opacity',b:'tex.a'},
      {kind:'mix',name:'fire',a:'base',b:'hot',factor:'cells'},
      {kind:'tint',name:'glow',color:'fire',intensity:1.5}
    ],
    color:'glow',alpha:'coverage',highlightLimit:3.5
  }
});"#,
    );
    write(
        &root,
        "content/aura.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.effect({shader:ref('base/halo')});",
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let shader = bundle
        .shader("base/halo", &bundle.read("base/halo").unwrap())
        .unwrap();
    assert_eq!(shader.mode, og_render_data::ShaderMode::Hooks);
    assert_eq!(shader.defaults()[0], [4.0, 1.6, 0.4, 0.0]);
    for symbol in [
        "fn surface_color",
        "effect_life()",
        "effect_gap()",
        "h.time",
        "p.hot",
    ] {
        assert!(shader.code.contains(symbol), "{}", shader.code);
    }
    // Both graph outputs reuse the same texel. Check the other hook targets
    // too: cook validates lit shaders and effects, not sprite or shadow hooks.
    assert_eq!(shader.code.matches("hook_texel(").count(), 1);
    for source in [
        og_render_data::sprite_module_source(&shader),
        og_render_data::physical_module_source(&shader),
        og_render_data::shadow_module_source(&shader),
        og_render_data::effect_hook_module_source(&shader),
    ] {
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    }
}

#[test]
fn a_shader_cooks_for_every_back_end_and_loads() {
    use og_render_data::{ParamKind, ShaderMode};
    let root = crate::temp::TempDir::new("typed-shaders");
    crate::init_project(&root);
    write(
        &root,
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'shaders',id:'shaders',entry:'src/main.ts',modules:[{id:'north',root:'modules/north'}]});",
    );
    write(&root, "modules/north/content/dissolve.ts", DISSOLVE);
    write(&root, "modules/north/content/copy.ts", DISSOLVE);
    write(&root, "modules/north/lib/scale.ts", "export const scale=3;");
    write(
        &root,
        "content/post.ts",
        "import {file} from '@origingame/engine/author';export default file.post({code:'fn post(f: PostInput, p: Params) -> vec4<f32> {return previous(f.uv + p.offset)*p.tint;}',params:[{kind:'vec2',name:'offset',default:[0.125,-0.25]},{kind:'vec4',name:'tint',default:[0.5,0.75,1.25,0.875]}]});",
    );
    write(
        &root,
        "content/ui.ts",
        "import {file} from '@origingame/engine/author';export default file['ui-material']({code:'fn material(m: MaterialInput, p: Params) -> vec4<f32> {return layer(m.uv)*vec4<f32>(p.tint,1.0);}',params:[{kind:'vec3',name:'tint',default:[0.25,0.5,0.75]}]});",
    );
    write(
        &root,
        "content/sprite.ts",
        "import {file} from '@origingame/engine/author';export default file.shader({mode:{kind:'sprite'},code:'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> {return sprite_texel(h.uv)*c;}'});",
    );
    let full = og_render_data::custom::example();
    for lit in [false, true] {
        write(&root, &format!("content/full-{lit}.ts"), &format!("import {{file}} from '@origingame/engine/author';export default file.shader({{mode:{{kind:'full',lit:{lit}}},code:{},params:{}}});",
            serde_json::to_string(&full.code).unwrap(),
            serde_json::to_string(&full.params.iter().map(|p| serde_json::json!({"name":p.name,"kind":match p.kind {ParamKind::Float=>"float",ParamKind::Vec2=>"vec2",ParamKind::Vec3=>"vec3",ParamKind::Vec4=>"vec4"},"default":if p.kind==ParamKind::Float {serde_json::json!(p.default[0])} else {serde_json::json!(&p.default[..p.kind.count()])}})).collect::<Vec<_>>()).unwrap()));
    }
    let id = "north/dissolve";
    let options = CookOptions {
        threads: 3,
        ..Default::default()
    };
    let mut previous = None;
    for revision in [1, 2] {
        let code = format!("{DISSOLVE_WGSL}\n// captured revision {revision}\n");
        write(&root, "modules/north/sources/dissolve.wgsl", &code);
        for warm in [false, true] {
            let report = cook_project(&root, &options).unwrap();
            assert!(report.ok(), "{:?}", report.errors());
            let bundle = Bundle::open(&root.join("cooked")).unwrap();
            let bytes = bundle.read(id).unwrap().to_vec();
            let shader = bundle.shader(id, &bytes).unwrap();
            assert_eq!(shader.code, code, "external input was stale or absent");
            assert_eq!(shader.params, dissolve_params());
            assert_eq!(shader.mode, ShaderMode::Hooks);
            assert_eq!(shader.name, id);
            let copy = bundle.read("north/copy").unwrap();
            assert_eq!(
                bytes.as_slice(),
                &*copy,
                "identical declarations must share payloads"
            );
            assert_eq!(
                bundle.shader("north/copy", &copy).unwrap().name,
                "north/copy"
            );
            if warm {
                assert_eq!(previous.as_ref().unwrap(), &bytes);
            } else if let Some(previous) = &previous {
                assert_ne!(previous, &bytes, "stale WGSL cache");
            }
            previous = Some(bytes);
            let post = bundle
                .post("base/post", &bundle.read("base/post").unwrap())
                .unwrap();
            assert_eq!(post.defaults()[0], [0.125, -0.25, 0.0, 0.0]);
            assert_eq!(post.defaults()[1], [0.5, 0.75, 1.25, 0.875]);
            let ui = bundle
                .ui_material("base/ui", &bundle.read("base/ui").unwrap())
                .unwrap();
            assert_eq!(ui.defaults()[0], [0.25, 0.5, 0.75, 0.0]);
            assert_eq!(
                bundle
                    .shader("base/sprite", &bundle.read("base/sprite").unwrap())
                    .unwrap()
                    .mode,
                ShaderMode::Sprite
            );
            for lit in [false, true] {
                let id = format!("base/full-{lit}");
                let shader = bundle.shader(&id, &bundle.read(&id).unwrap()).unwrap();
                assert_eq!(shader.mode, ShaderMode::Full { lit });
                assert_eq!(shader.code, full.code);
                assert_eq!(shader.params, full.params);
            }
        }
    }
    write(
        &root,
        "modules/north/lib/scale.ts",
        "export const scale=2.5;",
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(
        bundle
            .shader(id, &bundle.read(id).unwrap())
            .unwrap()
            .defaults()[1][0],
        2.5
    );
    for kind in ["shader", "post", "ui-material"] {
        write(&root, "assets/old.ogt", &format!("type {kind}\n---\n"));
        let report = cook_project(&root, &options).unwrap();
        assert!(!report.ok(), "legacy {kind} author entry was accepted");
    }
}

#[test]
fn shaders_that_do_not_compile_are_refused_with_the_reason() {
    let root = crate::temp::TempDir::new("typed-shader-errors");
    crate::init_project(&root);
    for (body, expected) in [
        (
            "code:'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c * ; }'",
            "hooks:1",
        ),
        (
            "code:'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c.rgb; }'",
            "surface_color",
        ),
        (
            "code:'fn surface_emissive(h: Hook, p: Params, e: vec3<f32>) -> vec3<f32> { return e * p.glow; }'",
            "glow",
        ),
        // The lit pass has a `frame`; its shadow pass has not.
        (
            "code:'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c * frame.time.x; }'",
            "its clock is `h.time`",
        ),
        (
            "code:'fn helper() -> f32 { return 1.0; }'",
            "defines none of the hooks",
        ),
        (
            "code:input.text('sources/nowhere.wgsl')",
            "sources/nowhere.wgsl",
        ),
        (
            "code:{nodes:[{kind:'noise',name:'n',uv:'later'},{kind:'polar',name:'later',uv:'uv'}],color:[1,1,1],alpha:'n'}",
            "forward shader graph reference 'later'",
        ),
        (
            "code:{nodes:[{kind:'interior',name:'room',uv:'uv',size:[4,0,3]}],color:'room',alpha:1}",
            "interior size requires positive width, height and depth",
        ),
        (
            "code:{nodes:[{kind:'noise',name:'n',uv:'uv'}],color:'n',alpha:1}",
            "expects Vec3, got Float",
        ),
        (
            "code:{nodes:[],color:[1,1,1],alpha:'uv.z'}",
            "invalid component 'uv.z'",
        ),
        (
            "code:{nodes:[],color:[2,4,8],alpha:1,highlightLimit:0}",
            "highlightLimit",
        ),
        (
            "code:{nodes:[{kind:'sample',name:'tex',uv:'uv'}],color:'tex',alpha:1}",
            "expects Vec3, got Vec4; select .rgb",
        ),
        (
            "code:{nodes:[{kind:'sample',name:'tex',uv:'world'}],color:'tex.rgb',alpha:1}",
            "nodes[0]: shader graph reference 'world' expects Vec2, got Vec3",
        ),
        (
            "code:{nodes:[{kind:'curl',name:'flow',uv:'normal.xr'}],color:[1,1,1],alpha:1}",
            "invalid component 'normal.xr'",
        ),
        (
            "code:{nodes:[{kind:'distort',name:'warp',uv:'uv',offset:'time',strength:1}],color:[1,1,1],alpha:1}",
            "expects Vec2, got Float",
        ),
        (
            "code:{nodes:[{kind:'polar',name:'uv',uv:'uv'}],color:[1,1,1],alpha:1}",
            "duplicate shader graph name 'uv'",
        ),
        (
            "mode:{kind:'sprite'},code:{nodes:[],color:[1,1,1],alpha:1}",
            "shader graphs require hooks mode",
        ),
        ("code:'',params:[{kind:'matrix',name:'scale'}]", "params"),
    ] {
        write(
            &root,
            "content/shader.ts",
            &format!(
                "import {{file,input}} from '@origingame/engine/author';\nexport default file.shader({{{body}}});"
            ),
        );
        let error = match cook_project(&root, &CookOptions::default()) {
            Ok(report) => {
                assert!(!report.ok());
                format!("{:?}", report.errors())
            }
            Err(e) => e.to_string(),
        };
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("shader"), "{error}");
    }
}

/// A `medium_at` cooks with the shape and noise functions in reach, and one of
/// another signature is refused at the cook, not by the device in the game.
#[test]
fn a_medium_cooks_on_an_effect_and_a_wrong_one_is_refused() {
    let cook = |code: &str| {
        let root = crate::temp::TempDir::new("medium");
        crate::init_project(&root);
        write(
            &root,
            "content/smoke.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author';export default file.shader({{code:`{code}`}});"
            ),
        );
        write(
            &root,
            "content/puff.ts",
            "import {file,ref} from '@origingame/engine/author';export default file.effect({shader:ref('base/smoke')});",
        );
        match cook_project(&root, &CookOptions::default()) {
            Ok(report) if report.ok() => String::new(),
            Ok(report) => format!("{:?}", report.errors()),
            Err(e) => e.to_string(),
        }
    };
    let good = cook(
        "fn medium_at(h: Hook, p: Params) -> Medium { let d = fbm3(turn_y(h.local, h.time), 1.5, 3, 7u) - sd_sphere(h.local, 1.0); return Medium(max(d, 0.0), vec3f(0.5), vec3f(0.0)); }",
    );
    assert!(good.is_empty(), "{good}");
    let bad =
        cook("fn medium_at(q: vec3f) -> Medium { return Medium(q.x, vec3f(0.5), vec3f(0.0)); }");
    assert!(bad.contains("medium_at"), "{bad}");
}

/// A `shape_at` cooks with the shape functions in reach on a material, and what is
/// wrong with one is said of the author's own line.
#[test]
fn a_drawn_shape_cooks_and_a_wrong_one_is_refused() {
    let cook = |code: &str| {
        let root = crate::temp::TempDir::new("shape");
        crate::init_project(&root);
        write(
            &root,
            "content/slime.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author';export default file.shader({{code:`{code}`}});"
            ),
        );
        match cook_project(&root, &CookOptions::default()) {
            Ok(report) if report.ok() => String::new(),
            Ok(report) => format!("{:?}", report.errors()),
            Err(e) => e.to_string(),
        }
    };
    let good = cook(
        "fn shape_at(h: Hook, p: Params) -> f32 { return join(sd_sphere(h.local, 0.5), h.local.y + 0.1 * fbm3(h.local, 2.0, 2, 1u), 0.2); }",
    );
    assert!(good.is_empty(), "{good}");
    let misspelt =
        cook("fn shape_at(h: Hook, p: Params) -> f32 {\n return sd_shpere(h.local, 0.5); }");
    assert!(
        misspelt.contains("sd_shpere") && misspelt.contains("hooks:2"),
        "{misspelt}"
    );
    let signature = cook("fn shape_at(q: vec3f) -> f32 { return q.x; }");
    assert!(signature.contains("shape_at"), "{signature}");
}

/// `surface_color` draws with the outlines and `ink` on every kind of draw, and a
/// function of the author's own by one of their names stays the author's.
#[test]
fn outlines_and_ink_cook_on_materials_effects_and_sprites() {
    let cook = |code: &str, mode: &str| {
        let root = crate::temp::TempDir::new("ink");
        crate::init_project(&root);
        write(
            &root,
            "content/eye.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author';export default file.shader({{code:`{code}`{mode}}});"
            ),
        );
        if mode.is_empty() {
            write(
                &root,
                "content/glow.ts",
                "import {file,ref} from '@origingame/engine/author';export default file.effect({shader:ref('base/eye')});",
            );
        }
        match cook_project(&root, &CookOptions::default()) {
            Ok(report) if report.ok() => String::new(),
            Ok(report) => format!("{:?}", report.errors()),
            Err(e) => e.to_string(),
        }
    };
    let drawn = "fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { let d = min(sd_bezier2(h.uv, vec2f(0.0), vec2f(0.5), vec2f(1.0, 0.0)) - 0.01, sd_ellipse2(h.uv - 0.5, vec2f(0.2, 0.1))); return c * ink(d, uv_pixel()); }";
    assert_eq!(cook(drawn, ""), "");
    assert_eq!(cook(drawn, ",mode:{kind:'sprite'}"), "");
    let own = "fn ink(a: f32) -> f32 { return a; } fn join(a: f32) -> f32 { return a; } fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c * ink(join(h.uv.x)); }";
    assert_eq!(cook(own, ""), "");
}
