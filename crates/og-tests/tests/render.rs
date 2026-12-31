//! Render scene resource contracts.

use og_core::reflect::Reflect;
use og_render::StandardMaterial;
use std::path::PathBuf;

#[test]
fn owned_plant_upload_preserves_the_canopy_for_later_lods() {
    use og_tests::stage::assets;
    let root = assets::cook(
        "mixed-lods",
        [(
            "content/birch.ts".into(),
            assets::asset("plants/birch.ts").unwrap().into_owned(),
        )],
    )
    .unwrap();
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let mut model = bundle.load_model("base/birch").unwrap();
    let textures = model
        .textures
        .iter()
        .map(|t| {
            bundle
                .load_texture(&t.id)
                .unwrap()
                .to_texture_source(None)
                .unwrap()
        })
        .collect();
    // A level's mesh made from the clusters is the one the cook made.
    for (i, p) in model.primitives.iter().enumerate() {
        let (clusters, foliage) = (p.mesh_clusters().unwrap(), model.mesh_foliage(i));
        for (k, l) in p.lods.iter().enumerate().skip(1) {
            let own = clusters.level_indices(k, l.error).into_iter();
            let rows = foliage.as_ref().map(|f| &f.vertices[..]);
            let scale = foliage.as_ref().map_or(1.0, |f| f.level_scales[k]);
            let (mesh, sources) = og_render::meshlet::level_mesh(&p.vertices, rows, scale, own);
            assert!(mesh == p.mesh_compact(k), "primitive {i}, level {k}");
            assert_eq!(sources, p.lod_sources(k));
        }
    }
    // Keep the leaves at full detail while the wood has a second level.
    let leaves = model
        .primitives
        .iter()
        .position(|p| p.foliage.as_ref().is_some_and(|f| f.1))
        .unwrap();
    let wood = model
        .primitives
        .iter()
        .position(|p| p.foliage.as_ref().is_some_and(|f| !f.1))
        .unwrap();
    let p = &mut model.primitives[leaves];
    p.lods.truncate(1);
    p.indices.truncate(p.lods[0].count);
    let p = &mut model.primitives[wood];
    if p.lods.len() == 1 {
        p.lods.push(p.lods[0]);
    }
    let mut scene = og_render::RenderScene::new();
    let mut cache = og_cook::runtime::GeometryCache::default();
    let (_, meshes) = model.add_to_cached_owned(&mut scene, textures, Some(&mut cache));
    assert!(model.primitives[leaves].indices.is_empty());
    let levels = model.add_lod_levels_cached(&mut scene, &meshes, &mut cache, |_, _| false);
    let full = scene.mesh_foliage(meshes[leaves]).unwrap();
    let coarse = scene.mesh_foliage(levels[wood][0].0).unwrap();
    assert_eq!(coarse.top, full.top);
    assert_eq!(coarse.canopy_center, full.canopy_center);
    assert_eq!(coarse.crown, full.crown);
    assert_eq!(coarse.albedo, full.albedo);
}

/// The reflected schema is the IDL's `render.StandardMaterialDesc`: every
/// IDL field exists under the same three.js name with the same default.
/// Fields the IDL does not carry yet are listed (and only those).
#[test]
fn the_material_schema_matches_the_idl() {
    let schema = StandardMaterial::schema();
    schema.validate().expect("a valid schema");
    let idl_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../og-api/api");
    let api = og_idl::read(&idl_path).expect("the IDL");
    let material = api
        .modules
        .iter()
        .find(|m| m.name == "render")
        .expect("render in the IDL")
        .items
        .iter()
        .find_map(|item| match item {
            og_idl::model::Item::Struct(s) if s.name == "StandardMaterialDesc" => Some(s),
            _ => None,
        })
        .expect("StandardMaterialDesc in the IDL");
    let fields: Vec<(String, Vec<f64>)> = material
        .fields
        .iter()
        .map(|field| {
            let values = field
                .default
                .iter()
                .flatten()
                .map(|v| {
                    v.as_f64().unwrap_or_else(|| {
                        f64::from(u8::from(v.as_bool().expect("a numeric or boolean default")))
                    })
                })
                .collect();
            (field.name.clone(), values)
        })
        .collect();
    let zero = |n: usize| vec![0.0; n];
    for (name, default) in &fields {
        let f = schema
            .fields
            .iter()
            .find(|f| &f.name == name)
            .unwrap_or_else(|| panic!("IDL field {name} is missing from og.StandardMaterial"));
        let lanes = f.ty.lanes();
        let ours = f.default.clone().unwrap_or_else(|| zero(lanes));
        let theirs = if default.is_empty() {
            zero(lanes)
        } else {
            default.clone()
        };
        assert_eq!(ours, theirs, "default of {name}");
    }
    let extra: Vec<&str> = schema
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .filter(|n| !fields.iter().any(|(m, _)| m == n))
        .collect();
    println!("og.StandardMaterial fields the IDL does not have yet: {extra:?}");
    for n in &extra {
        assert!(
            [
                "normalScale",
                "aoMapIntensity",
                "unlit",
                // The effects.
                "toon",
                "gradientMap",
                "rimColor",
                "rimIntensity",
                "rimPower",
                "flashColor",
                "flash",
                "dissolve",
                "dissolveMap",
                "dissolveEdgeColor",
                "dissolveEdgeWidth",
                "dissolveScale",
                "outlineColor",
                "outlineWidth",
                // Nested there, in `foliage`.
                "thicknessFromRoughness",
            ]
            .contains(n),
            "{n} is in neither the IDL nor the list of fields awaiting it"
        );
    }
}

/// A look's picture kept while another took its place: a canvas that arrives
/// after its stand-in, or a grading table in a freed slot, shows on the next
/// frame, though nothing else of the frame changed.
#[test]
#[ignore = "requires GPU"]
fn a_looks_texture_shows_on_the_frame_after_it_is_replaced() {
    use og_render::{
        ColorGrading, ColorLut, ColorSpace, Exposure, Mips, Paint, RenderTarget, Renderer,
        TextureData, Tonemap,
    };
    let paper = |v: u8| TextureData {
        width: 4,
        height: 4,
        rgba: [v, v, v, 255].repeat(16),
        color_space: ColorSpace::Srgb,
        mips: Mips::None,
    };
    let mut s = og_tests::contract::exposure::dim_scene();
    s.look.post.gi = None;
    s.look.post.ssr = None;
    s.look.post.tonemap = Tonemap::None;
    s.frame.camera.exposure = Exposure::Manual { ev: 2.0 };
    let mut r = Renderer::new_blocking(&og_render::RenderDesc {
        width: 160,
        height: 90,
        antialias: og_render::Antialias::Off,
        ..og_tests::registry::default_desc()
    })
    .expect("renderer");
    let mut tick = 0;
    let mut mean = |s: &mut og_render::RenderScene| {
        for _ in 0..4 {
            tick += 1;
            s.frame.tick = tick;
            r.render(s, &RenderTarget::Offscreen).expect("render");
            og_render::settle_pipelines();
        }
        let img = r.read_offscreen().expect("the frame");
        img.pixels.iter().map(|&v| f64::from(v)).sum::<f64>() / img.pixels.len() as f64
    };

    let canvas = s.add_texture(paper(255));
    s.look.stylise.paint = Some(Paint {
        canvas: Some(canvas),
        canvas_strength: 1.0,
        ..Paint::DEFAULT
    });
    let white = mean(&mut s);
    assert!(s.set_texture(canvas, paper(0)));
    let black = mean(&mut s);
    assert!(
        black < white - 5.0,
        "white paper {white}, black paper {black}"
    );

    s.look.stylise.paint = None;
    let grade = |lut| {
        Some(ColorGrading {
            lut,
            intensity: 1.0,
        })
    };
    let plain = s.add_lut(ColorLut::identity());
    s.look.post.color_grading = grade(plain);
    let graded = mean(&mut s);
    assert!(s.remove_lut(plain));
    let mut dark = ColorLut::identity();
    for p in dark.rgba.as_chunks_mut::<4>().0 {
        p[..3].fill(0);
    }
    let dark = s.add_lut(dark);
    assert_eq!(dark.index(), plain.index(), "the freed slot");
    s.look.post.color_grading = grade(dark);
    let darkened = mean(&mut s);
    assert!(darkened < graded - 5.0, "plain {graded}, dark {darkened}");
}

/// How far the slopes of `maps`' height that face up the image (or, `aside`,
/// to its right) are the lit ones under a light from there: 1 all, -1 none.
fn lit_slopes(
    renderer: &mut og_render::Renderer,
    maps: &og_api::wire::SurfaceMaps,
    aside: bool,
) -> f64 {
    use glam::Vec3;
    use og_render::{Background, Camera, ColorSpace, Exposure, Mips, Projection, TextureData};
    let mut scene = og_render::RenderScene::new();
    let normals = scene.add_texture(TextureData {
        width: maps.side,
        height: maps.side,
        rgba: maps.normal.clone(),
        color_space: ColorSpace::Linear,
        mips: Mips::Generate,
    });
    let material = scene.add_standard_material(StandardMaterial {
        normalMap: normals.slot(),
        roughness: 1.0,
        ..Default::default()
    });
    let sheet = scene.add_mesh(og_render::shapes::plane_xy(1.0, 1.0));
    scene.add_instance(sheet, material, glam::Mat4::IDENTITY);
    // The image upright, a texel to the pixel.
    scene.frame.camera = Camera {
        position: Vec3::Z * 2.0,
        target: Vec3::ZERO,
        up: Vec3::Y,
        projection: Projection::Orthographic { height: 1.0 },
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.atmosphere.fog = None;
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.lighting.environment.intensity = 0.0;
    scene.look.post.tonemap = og_render::Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.gi = None;
    scene.look.post.ssr = None;
    scene.look.post.ao = None;
    let light = &mut scene.lighting.light;
    light.direction_to_light = (Vec3::Z + if aside { Vec3::X } else { Vec3::Y }).normalize();
    light.color = Vec3::ONE;
    light.intensity = 1.0;
    for _ in 0..6 {
        scene.frame.tick += 1;
        renderer
            .render_capture(&scene, &og_render::RenderTarget::Offscreen)
            .expect("render");
    }
    let seen = renderer.read_offscreen().expect("the frame");
    let side = maps.side as usize;
    let height = |x: usize, y: usize| f64::from(maps.albedo[4 * (y * side + x) + 3]);
    let inner = || (8..side - 8).flat_map(|y| (8..side - 8).map(move |x| (x, y)));
    let lit = |(x, y)| (f64::from(seen.pixels[4 * (y * side + x) + 1]) / 255.0).powf(2.2);
    let mean = inner().map(lit).sum::<f64>() / inner().count() as f64;
    let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
    for (x, y) in inner() {
        let falls = if aside {
            height(x - 1, y) - height(x + 1, y)
        } else {
            height(x, y + 1) - height(x, y - 1)
        };
        let lit = lit((x, y)) - mean;
        both += lit * falls;
        a += lit * lit;
        b += falls * falls;
    }
    both / (a * b).sqrt().max(1e-9)
}

#[test]
#[ignore = "requires GPU"]
fn a_made_surfaces_bumps_are_lit_on_the_side_the_light_is() {
    use og_api::wire::{MaterialCut, SurfaceDesc, SurfacePattern};
    const SIDE: u32 = 256;
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: SIDE,
        height: SIDE,
        ..Default::default()
    })
    .expect("renderer");
    let made = |pattern, cut| {
        og_generation::surface(&SurfaceDesc {
            pattern,
            side: SIDE,
            size: glam::Vec2::ONE,
            relief: 0.03,
            seed: 9,
            cut,
            ..Default::default()
        })
        .expect("a surface")
    };
    let surfaces = [
        ("a repeat", made(SurfacePattern::Alluvium, None)),
        (
            "a cut",
            made(SurfacePattern::Stone, Some(MaterialCut::default())),
        ),
    ];
    let wrong: Vec<_> = surfaces
        .iter()
        .flat_map(|(what, maps)| [(what, maps, false), (what, maps, true)])
        .map(|(what, maps, aside)| (what, aside, lit_slopes(&mut renderer, maps, aside)))
        .inspect(|(what, aside, lit)| println!("{what}, aside {aside}: {lit:.2}"))
        .filter(|(.., lit)| *lit < 0.3)
        .collect();
    assert!(wrong.is_empty(), "lit from the wrong side: {wrong:?}");
}
