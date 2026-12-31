use super::*;

/// A district's lots take building rules as a buildings asset's plots do:
/// one entity per building, its storeys streamed with its cell, imported
/// rule parameters invalidating warm cooks.
#[test]
fn district_buildings_cook_from_building_rules() {
    let root = crate::temp::TempDir::new("district-buildings");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'district',id:'district',entry:'src/main.ts',modules:[{id:'north',root:'modules/north',dependsOn:['base']}]});",
    );
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['wall','interior','reveal','floor','ceiling','foundation','roof','gable','eave','fascia','steps','road','pavement','ground','kerb'],surface:{color:[0.2,0.4,0.7],map:'surface.png'}}]});",
    );
    std::fs::create_dir_all(root.join("assets")).unwrap();
    image::RgbaImage::from_pixel(2, 3, image::Rgba([17, 89, 231, 255]))
        .save(root.join("assets/surface.png"))
        .unwrap();
    crate::declare_import(&root, "surface", "texture", "assets/surface.png");
    let district = "import {file,ref} from '@origingame/engine/author';import {building} from '../lib/building.ts';export default file.district({seed:7,region:{kind:'along',street:{points:[[0,0],[0,24]],width:4,sidewalk:1},depth:10},lots:{width:[6,6],depth:[8,8]},buildings:{density:1,rules:[{building}]},materials:ref('base/materials')});";
    write("modules/north/content/town.ts", district);
    let building = |height: u32| {
        format!(
            "export const building={{foundation:{{level:'lowest',height:0,plinth:0,depth:0.5}},storeys:[{{height:{height},inset:0,slab:0}}],openings:[],facades:[],uses:[],roof:{{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0,parapet:0,coping:0}},steps:{{riser:0,tread:0.3,margin:0}},courses:[]}};"
        )
    };
    let mut options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let mut previous = None;
    for height in [3, 5] {
        write("modules/north/lib/building.ts", &building(height));
        for threads in [1, 3] {
            options.threads = threads;
            let report = cook_project(&root, &options).unwrap();
            assert!(report.ok(), "{:?}", report.errors());
            let bundle = Bundle::open(&root.join("cooked")).unwrap();
            let scene = bundle.load_scene("north/town").unwrap();
            let houses: Vec<_> = scene
                .entities
                .iter()
                .filter(|e| e.name.starts_with("north/town/building-"))
                .collect();
            assert!(!houses.is_empty(), "no lot took a building");
            // Its street, for what drives along it.
            let id = og_cook::format::world_semantics_id("north/town");
            let laid = bundle.read(&id).unwrap();
            let laid = bundle.world_semantics(&id, &laid).unwrap();
            let line: Vec<_> = laid
                .stations_of(&laid.roads[0])
                .iter()
                .map(|s| [s.x, s.y, s.z, s.distance])
                .collect();
            assert_eq!((laid.roads.len(), laid.roads[0].width), (1, 4.0));
            assert_eq!(line, [[0.0; 4], [0.0, 0.0, 24.0, 24.0]]);
            let storey = scene
                .entities
                .iter()
                .filter_map(|e| e.instance.as_deref())
                .find(|m| m.contains("#building-") && m.contains("#storey-0"))
                .expect("a building's storey model");
            let model = bundle.load_model(storey).unwrap();
            assert!(
                (model.max.y - height as f32).abs() < 1e-3,
                "imported building parameter was stale: {}",
                model.max.y
            );
            let bytes = bundle.read(storey).unwrap().to_vec();
            if threads == 3 {
                assert_eq!(
                    previous.as_ref().unwrap(),
                    &bytes,
                    "warm or parallel cook changed geometry"
                );
            } else if let Some(old) = &previous {
                assert_ne!(old, &bytes, "changed parameter reused old model bytes");
            }
            previous = Some(bytes);
        }
        // Generated storeys refer to captured maps, not files beside the
        // virtual model. They must not prevent an unchanged cook from skipping.
        let idle = cook_project(&root, &options).unwrap();
        assert!(matches!(&idle.stages[..], [stage] if stage.name == "index"));
    }
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let old = bundle.read("base/surface").unwrap().to_vec();
    image::RgbaImage::from_pixel(2, 3, image::Rgba([217, 89, 31, 255]))
        .save(root.join("assets/surface.png"))
        .unwrap();
    let changed = cook_project(&root, &options).unwrap();
    assert!(changed.ok(), "{:?}", changed.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    assert_ne!(bundle.read("base/surface").unwrap().to_vec(), old);
    // Streamed outputs must be discovered before authored scenes bind their
    // references; a cell streams its buildings' models with its own.
    write(
        "modules/north/content/town.ts",
        &district.replace("seed:7", "seed:7,cells:{size:16,load:37}"),
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let scene = bundle.load_scene("north/town").unwrap();
    let cells: Vec<_> = scene
        .entities
        .iter()
        .filter_map(|e| e.subscene.as_deref())
        .collect();
    assert!(cells.len() > 1, "district did not stream across cells");
    let mut generated = 0;
    for id in cells {
        assert!(id.starts_with("north/town#cell-"), "{id}");
        let cell = bundle.load_scene(id).unwrap();
        for model in cell
            .entities
            .iter()
            .filter_map(|e| e.instance.as_deref())
            .filter(|id| id.starts_with("north/town#"))
        {
            assert!(bundle.load_model(model).is_ok(), "{model}");
            generated += 1;
        }
    }
    assert!(generated > 1);
    for (from, to, expected) in [
        ("width:[6,6]", "width:[8,4]", "width"),
        ("density:1,rules:[{building}]", "density:1", "building rule"),
        (
            "ref('base/materials')",
            "ref('base/surface')",
            "material library",
        ),
    ] {
        write("modules/north/content/town.ts", &district.replace(from, to));
        let error = match cook_project(&root, &options) {
            Err(e) => e.to_string(),
            Ok(r) => format!("{:?}", r.errors()),
        };
        assert!(
            error.contains(expected) && error.contains("content/town.ts:"),
            "{error}"
        );
    }
    write("modules/north/content/town.ts", district);
    write("assets/old.ogt", "type district\n---\n");
    assert!(
        !cook_project(&root, &options).unwrap().ok(),
        "old author input was accepted"
    );
}

/// A lot whose raised door's steps fit its plot neither straight out nor
/// along the facade from a landing stands no building, and the cook
/// warns, naming the lot, the rule, the wall and the opening.
#[test]
fn a_lot_whose_door_steps_fit_neither_way_is_a_cook_warning_naming_the_door() {
    let root = crate::temp::TempDir::new("district-steps");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['wall','interior','reveal','floor','ceiling','foundation','roof','gable','eave','fascia','steps','rail','road','pavement','ground','kerb'],surface:{color:[0.5,0.5,0.5]}}]});",
    );
    // The floor 1.5 m up, 1 m before the front: neither the steps straight
    // out nor a landing as wide as they are fit.
    let building = "{foundation:{level:'lowest',height:0,plinth:1.5,depth:0.5},storeys:[{height:3,inset:0,slab:0}],wall:0.3,openings:[{width:1.1,height:2.2,sill:0,rise:0,kind:0,depth:0.1,dressing:null}],facades:[{parts:[{size:'fill',length:1,opening:null},{size:'abs',length:2,opening:0},{size:'fill',length:1,opening:null}]}],uses:[{facade:0,from:0,to:0,sides:'front'}],roof:{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0.2,parapet:0,coping:0},steps:{riser:0.17,tread:0.3,margin:0.3},courses:[]}";
    write(
        "content/town.ts",
        &format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.district({{seed:7,region:{{kind:'along',street:{{points:[[0,0],[0,12]],width:4,sidewalk:1}},depth:12}},lots:{{width:[12,12],depth:[12,12]}},buildings:{{density:1,rules:[{{setback:[1,1,1],building:{building}}}]}},materials:ref('base/materials')}});"
        ),
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let warned: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.contains("stands no building"))
        .collect();
    assert!(
        warned.iter().any(|w| w.contains("assets/base/town")
            && w.contains(
                "lot 0 stands no building: rule 0's building: wall 0: opening 0: the steps down"
            )),
        "{:?}",
        report.warnings
    );
}

/// A building laid of stones keeps, cooked, what its stones were given:
/// each its own tone under the material's, and clusters to be drawn by.
#[test]
fn a_ruin_laid_of_stones_cooks_with_each_stones_tone() {
    let root = crate::temp::TempDir::new("district-stone");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['stone'],surface:{color:[0.5,0.5,0.5]}},{name:'rest',labels:['break','mortar','rubble','floor','ceiling','roof','steps','road','pavement','ground','kerb'],surface:{color:[0.5,0.5,0.5]}}]});",
    );
    let building = "{foundation:{level:'lowest',height:0,plinth:0,depth:0.4},storeys:[{height:3.4,inset:0,slab:0},{height:3.4,inset:0,slab:0.2}],wall:1,stonework:{masonry:{course:0.5,length:0.9,relief:0,tone:0.4},ruin:{broken:[{x:0,y:5.5},{x:4,y:3},{x:8,y:5}]}},openings:[{width:1.5,height:2.6,sill:0,rise:0.75,kind:0,depth:0.1,dressing:null}],facades:[{parts:[{size:'fill',length:1,opening:null},{size:'abs',length:2.4,opening:0},{size:'fill',length:1,opening:null}]}],uses:[{facade:0,from:0,to:0,sides:'back'}],roof:{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0.2,parapet:0,coping:0},steps:{riser:0,tread:0.3,margin:0}}";
    write(
        "content/town.ts",
        &format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.district({{seed:7,region:{{kind:'along',street:{{points:[[0,0],[0,12]],width:4,sidewalk:1}},depth:12}},lots:{{width:[12,12],depth:[12,12]}},buildings:{{density:1,rules:[{{setback:[2,2,2],building:{building}}}]}},materials:ref('base/materials')}});"
        ),
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let scene = bundle.load_scene("base/town").unwrap();
    let id = scene
        .entities
        .iter()
        .filter_map(|e| e.instance.as_deref())
        .find(|m| m.contains("#building-") && m.contains("#storey-0"))
        .expect("the building's model");
    let model = bundle.load_model(id).unwrap();
    let (mut least, mut most) = (f32::MAX, 0.0f32);
    for p in &model.primitives {
        assert!(p.mesh_clusters().is_some(), "a primitive has no clusters");
        let mesh = p.mesh(0);
        let tones = mesh.vertices.iter().map(|v| v.color[1]);
        let (lo, hi) = tones.fold((f32::MAX, 0.0f32), |(a, b), t| (a.min(t), b.max(t)));
        if hi - lo > most - least || most == 0.0 {
            (least, most) = (lo, hi);
        }
    }
    assert!(
        least < 0.75 * most,
        "the stones' tones run from {least} to {most}"
    );
}

/// A rule's own footprint stands on its lot turned to face the street,
/// never mirrored, whichever side the lot is on, and passes over a lot it
/// does not fit in; the cook names a rule that fits none and what it lacks.
#[test]
fn a_building_with_a_footprint_of_its_own_faces_its_street() {
    let root = crate::temp::TempDir::new("district-outline");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['wall','interior','floor','ceiling','foundation','roof','road','pavement','ground','kerb'],surface:{color:[0.5,0.5,0.5]}}]});",
    );
    let rule = |outline: &str, weight: u32| {
        format!(
            "{{weight:{weight},setback:[0.5,0.5,0.5],building:{{footprint:{outline},foundation:{{level:'lowest',height:0,plinth:0,depth:0.4}},storeys:[{{height:3,inset:0,slab:0}}],wall:0.3,openings:[],facades:[],uses:[],roof:{{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0.2,parapet:0,coping:0}},steps:{{riser:0,tread:0.3,margin:0}}}}}}"
        )
    };
    // The first reaches 0.2 m past what the setback leaves of a lot.
    let rules = [
        rule("[{x:-3,y:1},{x:3,y:1},{x:0,y:11.7}]", 1000),
        rule("[{x:-3,y:1},{x:4,y:1},{x:-3,y:7}]", 1),
    ]
    .join(",");
    write(
        "content/town.ts",
        &format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.district({{seed:7,region:{{kind:'along',street:{{points:[[0,0],[0,12]],width:4,sidewalk:1}},depth:12}},lots:{{width:[12,12],depth:[12,12]}},buildings:{{density:1,rules:[{rules}]}},materials:ref('base/materials')}});"
        ),
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let nowhere: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.contains("stands nowhere"))
        .collect();
    assert!(
        matches!(nowhere[..], [w] if w.contains("building rule 0") && w.contains("0.2 m deeper")),
        "{nowhere:?}"
    );
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let scene = bundle.load_scene("base/town").unwrap();
    let mut sides = [false; 2];
    for (i, e) in scene.entities.iter().enumerate() {
        if !e.name.starts_with("base/town/building-") || e.name.ends_with("/storey-0") {
            continue;
        }
        let model = (scene.entities[i..].iter())
            .filter_map(|e| e.instance.as_deref())
            .find(|m| m.contains("#storey-0"))
            .unwrap();
        let model = bundle.load_model(model).unwrap();
        // About its corners' mean, 2/3 m to the left of the frontage's
        // middle and 3 m in from it.
        let (into, along) = ([-2.0, 4.0], [-7.0 / 3.0, 14.0 / 3.0]);
        // Facing the street from x > 0 its left is +z, from x < 0 it is -z.
        let right = model.max.z < 3.0;
        let flip = |[a, b]: [f32; 2]| [-b, -a];
        let (x, z) = if right {
            (into, flip(along))
        } else {
            (flip(into), along)
        };
        let got = [model.min.x, model.max.x, model.min.z, model.max.z];
        for (g, want) in got.iter().zip([x[0], x[1], z[0], z[1]]) {
            assert!((g - want).abs() < 1e-3, "{}: {got:?}", e.name);
        }
        sides[usize::from(right)] = true;
    }
    assert_eq!(sides, [true; 2], "a building on each side of the street");
}

/// What hangs on a district's houses is one cover a model over the scene's
/// instance set, a lit lamp the only entity of its own; its shares and
/// `false` say how much.
#[test]
fn a_districts_fittings_hang_by_their_shares() {
    let root = crate::temp::TempDir::new("district-fittings");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['wall','interior','reveal','floor','ceiling','foundation','roof','gable','eave','fascia','road','pavement','ground','kerb'],surface:{color:[0.5,0.5,0.5]}}]});",
    );
    let bay = |opening: u32| {
        format!(
            "{{parts:[{{size:'fill',length:1,opening:null}},{{size:'abs',length:3,opening:{opening}}},{{size:'fill',length:1,opening:null}}]}}"
        )
    };
    let building = format!(
        "{{foundation:{{level:'lowest',height:0,plinth:0,depth:0.5}},storeys:[{{height:3,inset:0,slab:0}},{{height:3,inset:0,slab:0.2}}],wall:0.3,openings:[{{width:1.1,height:2.2,sill:0,rise:0,kind:0,depth:0.1,dressing:null}},{{width:1,height:1.4,sill:0.9,rise:0,kind:0,depth:0.1,dressing:null}}],facades:[{},{}],uses:[{{facade:0,from:0,to:0,sides:'front'}},{{facade:1,from:1,to:1,sides:'front'}}],roof:{{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0.2,parapet:0,coping:0}},steps:{{riser:0,tread:0.3,margin:0}},courses:[]}}",
        bay(0),
        bay(1)
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let along = "region:{kind:'along',street:{points:[[0,0],[0,24]],width:4,sidewalk:1},depth:10}";
    // Its houses, covers and lamps.
    let hung = |region: &str, fittings: &str| {
        write(
            "content/town.ts",
            &format!(
                "import {{file,ref}} from '@origingame/engine/author';export default file.district({{seed:7,{region},lots:{{width:[8,8],depth:[8,8]}},buildings:{{density:1,{fittings}rules:[{{building:{building}}}]}},materials:ref('base/materials')}});"
            ),
        );
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let scene = bundle.load_scene("base/town").unwrap();
        for m in scene
            .bindings
            .values()
            .filter_map(|b| b.get("og.CoverModel"))
        {
            let id = m["model"]["$ogRef"].as_str().unwrap();
            assert!(bundle.load_model(id).is_ok(), "{id}");
        }
        let named = |what: &str| {
            let at = format!("base/town/{what}-");
            scene
                .entities
                .iter()
                .filter(move |e| e.name.starts_with(&at))
        };
        [
            named("building")
                .filter(|e| !e.name.contains("/storey-"))
                .count(),
            named("fitting").count(),
            named("lamp").count(),
        ]
    };
    let none =
        "fascia:0,awning:0,shutters:0,windowBox:0,gutter:0,wallLamp:0,letterbox:0,clothesline:0";
    let lamps = none.replace("wallLamp:0", "wallLamp:1");
    let [houses, covers, lit] = hung(along, &format!("fittings:{{{lamps},makes:['classic']}},"));
    assert!(houses > 2, "{houses} houses");
    assert_eq!(lit, houses, "a lamp at each street door");
    assert!((1..=2).contains(&covers), "{covers} covers of one kind");
    assert!(hung(along, "")[1] > covers, "unasked, the usual ones");
    for bare in [format!("fittings:{{{none}}},"), "fittings:false,".into()] {
        assert_eq!(hung(along, &bare), [houses, 0, 0], "{bare}");
    }
    // A house at a corner has a door, and its lamp, on each street.
    let crossing = "region:{kind:'area',points:[[-24,-24],[24,-24],[24,24],[-24,24]]},streets:{streets:[{name:'a',points:[[-24,0],[24,0]],width:4,sidewalk:1},{name:'b',points:[[0,-24],[0,24]],width:4,sidewalk:1}]}";
    let [houses, _, lit] = hung(crossing, &format!("fittings:{{{lamps}}},"));
    assert_eq!(lit, houses + 4, "{houses} houses, one at each of 4 corners");
}

/// Shutters hang at the side windows of houses that stand apart, and not
/// where the next house is nearer than open shutters are wide.
#[test]
fn a_wall_close_to_the_next_house_stays_bare() {
    let root = crate::temp::TempDir::new("district-gaps");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['wall','interior','reveal','floor','ceiling','foundation','roof','gable','eave','fascia','road','pavement','ground','kerb'],surface:{color:[0.5,0.5,0.5]}}]});",
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    // Two rows of three houses, a window 1 m wide in each side of each.
    let shuttered = |side: f64| {
        let building = "{foundation:{level:'lowest',height:0,plinth:0,depth:0.5},storeys:[{height:3,inset:0,slab:0},{height:3,inset:0,slab:0.2}],wall:0.3,openings:[{width:1,height:1.4,sill:0.9,rise:0,kind:0,depth:0.1,dressing:null}],facades:[{parts:[{size:'fill',length:1,opening:null},{size:'abs',length:3,opening:0},{size:'fill',length:1,opening:null}]}],uses:[{facade:0,from:1,to:1,sides:'sides'}],roof:{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0.2,parapet:0,coping:0},steps:{riser:0,tread:0.3,margin:0},courses:[]}";
        write(
            "content/town.ts",
            &format!(
                "import {{file,ref}} from '@origingame/engine/author';export default file.district({{seed:7,region:{{kind:'along',street:{{points:[[0,0],[0,24]],width:4,sidewalk:1}},depth:10}},lots:{{width:[8,8],depth:[8,8]}},buildings:{{density:1,fittings:{{fascia:0,awning:0,shutters:1,windowBox:0,gutter:0,wallLamp:0,letterbox:0,clothesline:0}},rules:[{{setback:[0,{side},0],building:{building}}}]}},materials:ref('base/materials')}});"
            ),
        );
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let id = "base/town#instances";
        let set = bundle.read(id).unwrap();
        bundle.instance_set(id, &set).unwrap().instances.len()
    };
    assert_eq!(shuttered(1.2), 12, "2.4 m apart: every side");
    assert_eq!(shuttered(0.8), 4, "1.6 m apart: the rows' ends alone");
}
