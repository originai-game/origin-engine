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

/// `mesh` in `material`, seen along `out` (towards the eye) with `up` upright
/// and a metre high, under one light 45 degrees from the eye towards `up`
/// (or, `aside`, to the right): each pixel's green, linear.
fn lit_from(
    renderer: &mut og_render::Renderer,
    scene: &mut og_render::RenderScene,
    (mesh, material): (og_render::MeshHandle, og_render::MaterialHandle),
    [out, up]: [glam::Vec3; 2],
    aside: bool,
) -> Vec<f64> {
    use glam::Vec3;
    use og_render::{Background, Camera, Exposure, Projection};
    scene.objects.instances.clear();
    scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
    scene.frame.camera = Camera {
        position: out * 2.0,
        target: Vec3::ZERO,
        up,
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
    light.direction_to_light = (out + if aside { up.cross(out) } else { up }).normalize();
    light.color = Vec3::ONE;
    light.intensity = 1.0;
    for _ in 0..6 {
        scene.frame.tick += 1;
        renderer
            .render_capture(scene, &og_render::RenderTarget::Offscreen)
            .expect("render");
    }
    let seen = renderer.read_offscreen().expect("the frame");
    let green = seen.pixels.as_chunks::<4>().0.iter().map(|p| p[1]);
    green.map(|g| (f64::from(g) / 255.0).powf(2.2)).collect()
}

/// How far the slopes of `height` that face up the image (or, `aside`, to its
/// right) are the `lit` ones, over the `inner` pixels: 1 all, -1 none.
fn lit_slopes(
    side: usize,
    inner: &[(usize, usize)],
    height: impl Fn(usize, usize) -> f64,
    lit: &[f64],
    aside: bool,
) -> f64 {
    let lit = |(x, y): (usize, usize)| lit[y * side + x];
    let mean = inner.iter().map(|&p| lit(p)).sum::<f64>() / inner.len() as f64;
    let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
    for &(x, y) in inner {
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

/// An image of numbers for [`lit_from`]'s materials.
fn linear(side: u32, rgba: Vec<u8>) -> og_render::TextureData {
    og_render::TextureData {
        width: side,
        height: side,
        rgba,
        color_space: og_render::ColorSpace::Linear,
        mips: og_render::Mips::Generate,
    }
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
        let desc = SurfaceDesc {
            pattern,
            side: SIDE,
            size: glam::Vec2::ONE,
            relief: 0.03,
            seed: 9,
            cut,
            ..Default::default()
        };
        og_generation::surface(&desc, og_core::form::Form::LIFE).expect("a surface")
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
        .map(|(what, maps, aside)| {
            let mut scene = og_render::RenderScene::new();
            let normals = scene.add_texture(linear(SIDE, maps.normal.clone()));
            let material = scene.add_standard_material(StandardMaterial {
                normalMap: normals.slot(),
                roughness: 1.0,
                ..Default::default()
            });
            // The image upright, a texel to the pixel.
            let sheet = scene.add_mesh(og_render::shapes::plane_xy(1.0, 1.0));
            let views = [glam::Vec3::Z, glam::Vec3::Y];
            let lit = lit_from(&mut renderer, &mut scene, (sheet, material), views, aside);
            let side = SIDE as usize;
            let inner: Vec<_> = (8..side - 8)
                .flat_map(|y| (8..side - 8).map(move |x| (x, y)))
                .collect();
            let height = |x: usize, y: usize| f64::from(maps.albedo[4 * (y * side + x) + 3]);
            (what, aside, lit_slopes(side, &inner, height, &lit, aside))
        })
        .inspect(|(what, aside, lit)| println!("{what}, aside {aside}: {lit:.2}"))
        .filter(|(.., lit)| *lit < 0.3)
        .collect();
    assert!(wrong.is_empty(), "lit from the wrong side: {wrong:?}");
}

/// The veins stand proud of a leaf and pass the least light, so where its
/// `finish` says it is thicker it is higher. That picture is drawn on the
/// leaf's own mesh too, which leaves no way round its uvs run to assume.
#[test]
#[ignore = "requires GPU"]
fn a_botanical_leafs_veins_are_lit_on_the_side_the_light_is() {
    use glam::Vec3;
    use og_api::wire::{PlantDesc, PlantKind, encode_value};
    use og_render::{MeshData, Vertex};
    const SIDE: u32 = 512;
    let side = SIDE as usize;
    let mut renderer = og_render::Renderer::new_blocking(&og_render::RenderDesc {
        width: SIDE,
        height: SIDE,
        // One material's frames leave nothing in the next one's.
        antialias: og_render::Antialias::Off,
        ..Default::default()
    })
    .expect("renderer");
    let mut wrong = Vec::new();
    for (what, kind) in [("a broadleaf", None), ("a herb", Some(PlantKind::Daisy))] {
        let desc = PlantDesc {
            botanical: true,
            kind,
            leaves: Some(Default::default()),
            ..Default::default()
        };
        let plant = og_generation::og_procgen_plant(Some(&encode_value(&desc))).expect("a plant");
        // The level whose veins its normal map alone draws.
        let part = plant.levels[0].leaves.as_ref().expect("leaves");
        let at = |of: &[f32], i: u32| Vec3::from_slice(&of[3 * i as usize..]);
        let stem = |i: u32| Vec3::from_slice(&part.wind_leaf[4 * i as usize..]);
        let tiles = plant.textures.leaves.as_ref().expect("its cutout").cutout as f32;
        // The largest leaf: the blades, left in their picture, on one stem.
        let blades = || {
            let whole = part.indices.as_chunks::<3>().0;
            whole
                .iter()
                .filter(|t| (part.uvs[2 * t[0] as usize] * tiles).fract() < 0.5)
        };
        let reach = |i: u32| at(&part.positions, i).distance(stem(i));
        let tip = blades()
            .flatten()
            .copied()
            .max_by(|a, b| reach(*a).total_cmp(&reach(*b)))
            .expect("a blade");
        let foot = stem(tip);
        let along = at(&part.positions, tip) - foot;
        let mut leaf = MeshData {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        let mut out = Vec3::ZERO;
        for i in blades().filter(|t| stem(t[0]) == foot).flatten() {
            let v = *i as usize;
            leaf.indices.push(leaf.vertices.len() as u32);
            leaf.vertices.push(Vertex {
                position: ((at(&part.positions, *i) - foot - along / 2.0) * 0.9 / along.length())
                    .to_array(),
                normal: at(&part.normals, *i).to_array(),
                uv: [part.uvs[2 * v], part.uvs[2 * v + 1]],
                ..Default::default()
            });
            out += at(&part.normals, *i);
        }
        let up = along.normalize();
        let views = [out.reject_from(up).normalize(), up];
        let mut scene = og_render::RenderScene::new();
        let leaf = scene.add_mesh(leaf);
        let image = |i: &Option<og_api::wire::PlantImage>| {
            let i = i.as_ref().expect("a botanical plant's");
            (i.width, i.rgba.clone())
        };
        let (n, normal) = image(&plant.textures.leaf_normal);
        let normals = scene.add_texture(linear(n, normal));
        let (n, mut thick) = image(&plant.textures.finish);
        for p in thick.as_chunks_mut::<4>().0 {
            *p = [p[0], p[0], p[0], 255];
        }
        let thick = scene.add_texture(linear(n, thick));
        let base = StandardMaterial {
            roughness: 1.0,
            ..Default::default()
        };
        let smooth = scene.add_standard_material(base);
        let veined = scene.add_standard_material(StandardMaterial {
            normalMap: normals.slot(),
            ..base
        });
        let drawn = scene.add_standard_material(StandardMaterial {
            map: thick.slot(),
            unlit: 1,
            ..base
        });
        let height = lit_from(&mut renderer, &mut scene, (leaf, drawn), views, false);
        let inner: Vec<_> = (4..side - 4)
            .flat_map(|y| (4..side - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let near = |k: usize| k - 4..=k + 4;
                near(y).all(|y| near(x).all(|x| height[y * side + x] > 0.0))
            })
            .collect();
        assert!(inner.len() > 5000, "{what} fills {} pixels", inner.len());
        for aside in [false, true] {
            let [bent, flat] = [veined, smooth].map(|material| {
                lit_from(&mut renderer, &mut scene, (leaf, material), views, aside)
            });
            // What the map alone changes, not the leaf's own curve.
            let lit: Vec<_> = bent.iter().zip(flat).map(|(a, b)| a - b).collect();
            let lit = lit_slopes(side, &inner, |x, y| height[y * side + x], &lit, aside);
            println!("{what}, aside {aside}: {lit:.2}");
            if lit < 0.3 {
                wrong.push((what, aside, lit));
            }
        }
    }
    assert!(wrong.is_empty(), "lit from the wrong side: {wrong:?}");
}
