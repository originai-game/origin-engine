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
