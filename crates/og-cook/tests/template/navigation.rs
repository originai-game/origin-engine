use super::*;

/// A public navigation bake roundtrip, including imported buffer changes,
/// module refs, profile selection, ordered areas and full-width link IDs.
#[test]
fn typed_navigation_bakes_captured_geometry_and_preserves_profiles_and_links() {
    use og_ai::nav::cooked::BundleNav;
    use og_core::glam::Vec3;
    let root = crate::temp::TempDir::new("typed-nav");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'nav',id:'nav',entry:'src/main.ts',modules:[{id:'north',root:'modules/north',dependsOn:['base']}]});",
    );
    write("assets/platform.gltf", &serde_json::json!({
        "asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}],
        "nodes":[{"mesh":0}], "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "buffers":[{"uri":"platform.bin","byteLength":72}],
        "bufferViews":[{"buffer":0,"byteLength":72}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":6,"type":"VEC3","min":[-5,0,-3],"max":[5,3,3]}]
    }).to_string());
    crate::declare_import(&root, "platform", "model", "assets/platform.gltf");
    write(
        "content/scene.ts",
        "import {file} from '@origingame/engine/author';export default file.scene({entities:[{name:'east',components:{'og.Transform':{position:[20,1,0]},'og.Collider':{size:[6,2,6]}}}]});",
    );
    let declaration = "import {file,ref} from '@origingame/engine/author';\nexport default file.navmesh({
        scene:ref('base/scene'),models:[{model:ref('base/platform'),transform:{position:[2,0,0],scale:[2,1,1]}}],
        boxes:[{center:[-20,0,0],size:[6,2,6]}],
        agents:[{name:'large',radius:0.75,height:2.5},{radius:0,height:1}],
        cellSize:0.5,cellHeight:0.25,tileSize:16,
        bounds:{min:[-26,-2,-8],max:[26,12,8]},
        areas:[{id:3,shape:{kind:'box',center:[0,0,0],size:[10,10,6],yaw:0.2}},
               {id:5,shape:{kind:'cylinder',center:[0,0,0],radius:2,height:8}},
               {id:7,shape:{kind:'convex',points:[[-1,-1],[1,-1],[1,1],[-1,1]],bottom:0,top:8}}],
        links:[{id:16777217,start:[-2,1,0],end:[2,1,0],kind:'door',bidirectional:false,cost:2.75,duration:0.625,open:false,traverse:'game'}]
    });";
    write("modules/north/content/navigation.ts", declaration);
    let options = CookOptions {
        threads: 2,
        ..Default::default()
    };
    let mut previous = None;
    for height in [1.0f32, 3.0] {
        let positions = [
            [-5., height, -3.],
            [-5., height, 3.],
            [5., height, 3.],
            [-5., height, -3.],
            [5., height, 3.],
            [5., height, -3.],
        ];
        std::fs::write(
            root.join("assets/platform.bin"),
            positions
                .into_iter()
                .flatten()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        for warm in [false, true] {
            let report = cook_project(&root, &options).unwrap();
            assert!(report.ok(), "{:?}", report.errors());
            let b = Bundle::open(&root.join("cooked")).unwrap();
            let bytes = b.read("north/navigation").unwrap();
            assert_eq!(
                b.navmesh_profiles("north/navigation", &bytes).unwrap(),
                ["", "large"]
            );
            let (meta, tiles) = b.navmesh("north/navigation", &bytes).unwrap();
            let areas = b.navmesh_areas("north/navigation", &bytes).unwrap();
            assert_eq!(
                areas.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
                [3, 5, 7]
            );
            let mesh = og_ai::nav::NavMesh::from_tiles_with_areas(meta, tiles, areas).unwrap();
            let sample = |x: f32, expected_y: f32| {
                let (_, pt) = mesh
                    .nearest(Vec3::new(x, expected_y, 0.0), Vec3::new(0.5, 2.0, 0.5))
                    .unwrap_or_else(|| panic!("walkable surface at x={x}"));
                pt.y
            };
            assert!((sample(0.0, height) - height).abs() <= 0.25);
            assert!(
                (sample(-7.0, height) - height).abs() <= 0.25,
                "model scale missing"
            );
            assert!(
                (sample(11.0, height) - height).abs() <= 0.25,
                "model position missing"
            );
            assert!(
                (sample(20.0, 2.0) - 2.0).abs() <= 0.25,
                "scene geometry missing"
            );
            assert!(
                (sample(-20.0, 1.0) - 1.0).abs() <= 0.25,
                "explicit box missing"
            );
            let (poly, _) = mesh
                .nearest(Vec3::new(0.0, height, 0.0), Vec3::splat(0.5))
                .expect("walkable model surface");
            assert_eq!(
                mesh.poly(poly).unwrap().1.area,
                7,
                "last overlapping area wins"
            );
            let links = b.navmesh_links("north/navigation", &bytes).unwrap();
            let (id, link) = &links[0];
            assert_eq!(
                (*id, link.bidirectional, link.game, link.open),
                (16777217, false, true, false)
            );
            assert_eq!((link.cost, link.duration), (2.75, 0.625));
            assert!(matches!(link.kind, og_ai::nav::LinkKind::Door));
            let profile = b
                .navmesh_profile("north/navigation", &bytes, "large")
                .unwrap()
                .unwrap();
            let (large, _) = b.navmesh("north/navigation", profile).unwrap();
            assert_eq!(
                (large.params.agent_radius, large.params.agent_height),
                (0.75, 2.5)
            );
            if warm {
                assert_eq!(previous.as_ref().unwrap(), &bytes.to_vec());
            } else if let Some(previous) = &previous {
                assert_ne!(previous, &bytes.to_vec(), "stale external buffer");
            }
            previous = Some(bytes.to_vec());
        }
    }
    for (suffix, expected) in [
        ("agents:[{},{}]", "agent profile '' is used twice"),
        ("boxes:[{quaternion:[0,0,0,0]}]", "zero length"),
        (
            "links:[{id:1,start:[0,0,0],end:[1,0,0]},{id:1,start:[0,0,0],end:[2,0,0]}]",
            "link id 1 is used twice",
        ),
    ] {
        write(
            "modules/north/content/navigation.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author';\nexport default file.navmesh({{{suffix}}});"
            ),
        );
        let result = cook_project(&root, &options);
        let error = match result {
            Err(e) => e.to_string(),
            Ok(report) => format!("{:?}", report.errors()),
        };
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("content/navigation.ts:2"), "{error}");
    }
    write("modules/north/content/navigation.ts", declaration);
    write("assets/old.ogt", "type navmesh\n---\n");
    let report = cook_project(&root, &options).unwrap();
    assert!(!report.ok(), "old navigation author entry was accepted");
}

#[test]
fn scene_and_scatter_capsules_block_trunks_not_canopies() {
    use og_ai::nav::cooked::BundleNav;
    use og_core::glam::Vec3;
    let root = crate::temp::TempDir::new("nav-capsules");
    crate::init_project(&root);
    crate::declare_import(&root, "tree", "model", "assets/tree.gltf");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    // The visual canopy alone would seal the ground under it.
    let canopy = [
        [-3., 1., -3.],
        [-3., 1., 3.],
        [3., 1., 3.],
        [-3., 1., -3.],
        [3., 1., 3.],
        [3., 1., -3.],
    ];
    std::fs::write(
        root.join("assets/tree.bin"),
        canopy
            .into_iter()
            .flatten()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let mut model = serde_json::json!({
        "asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}],
        "nodes":[{"children":[1]},{"mesh":0}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"extras":{"ogCapsules":[
            [0,0.4,0,0,1.3,0,0.4], [0,4,0,3,4,0,0.2], [-2,1,0,-2,4,0,0.3]
        ]}}]}],
        "buffers":[{"uri":"tree.bin","byteLength":72}],
        "bufferViews":[{"buffer":0,"byteLength":72}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":6,"type":"VEC3","min":[-3,1,-3],"max":[3,1,3]}]
    });
    std::fs::write(root.join("assets/tree.gltf"), model.to_string()).unwrap();
    let write = |file: &str, declaration: &str| {
        std::fs::write(root.join(format!("content/{file}.ts")), format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.{declaration};"
        )).unwrap();
    };
    write("grove", "scatter({kinds:[
        {target:{kind:'model',asset:ref('base/tree')}},
        {target:{kind:'model',asset:ref('base/tree')},role:'collide',collider:{shape:'capsules',offset:[1,0,0]}}
    ],points:[{kind:0,positions:[-4,0,0]},
        {kind:1,positions:[2,0,0],quaternions:[0,1,0,0],scales:[2,1,1]}]})");
    write("stand", "scene({entities:[
        {name:'tree',model:ref('base/tree'),components:{'og.Transform':{position:[-5,0,0]},'og.Collider':{shape:'capsules'}}},
        {name:'copies',scene:ref('base/grove'),components:{'og.Transform':{position:[5,0,0]}}}
    ]})");
    write(
        "navigation",
        "navmesh({scene:ref('base/stand'),boxes:[{center:[0,-0.1,0],size:[22,0.2,12]}],cellSize:0.1})",
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).unwrap();
    let tree = b.load_model("base/tree").unwrap();
    let bytes = tree.primitives[0].collider.as_deref().unwrap();
    let collider = og_physics_data::trimesh::unbake(bytes).unwrap();
    assert_eq!(collider.capsules().unwrap().shapes().len(), 3);
    for id in ["base/stand", "base/grove"] {
        let scene = b.load_scene(id).unwrap();
        let c = scene
            .bindings
            .values()
            .find_map(|b| b.get("og.Collider"))
            .unwrap();
        assert_eq!(c["mesh"]["$ogRef"], "base/tree");
        if id == "base/grove" {
            assert_eq!(c["instances"]["$ogRef"], "base/grove#instances");
        }
    }
    let bytes = b.read("base/navigation").unwrap();
    let (meta, tiles) = b.navmesh("base/navigation", &bytes).unwrap();
    let mesh = og_ai::nav::NavMesh::from_tiles(meta, tiles).unwrap();
    let ground = |x| {
        let p = Vec3::new(x, 0., 0.);
        mesh.nearest(p, Vec3::splat(0.3))
            .is_some_and(|(_, q)| p.distance(q) < 0.3)
    };
    assert!(!ground(-5.), "ordinary trunk");
    assert!(!ground(-7.), "low hanging segment");
    assert!(ground(-3.), "ground under the branch and visual canopy");
    assert!(
        !ground(5.),
        "instanced trunk at parent + point + rotated scaled offset"
    );
    assert!(ground(7.), "the copy's unoffset origin");
    assert!(!ground(9.), "rotated and scaled low segment");
    assert!(
        ground(2.),
        "below the high branch and at the draw-only kind's offset"
    );

    // A later primitive cannot supply the first Geometry's collider.
    let prims = model["meshes"][0]["primitives"].as_array_mut().unwrap();
    prims.insert(0, serde_json::json!({"attributes":{"POSITION":0}}));
    std::fs::write(root.join("assets/tree.gltf"), model.to_string()).unwrap();
    let err = cook_project(&root, &options).expect_err("missing first geometry capsules");
    assert!(err.to_string().contains("extras.ogCapsules"), "{err}");
}

/// A door link whose end finds no walkable floor for the agent is cooked
/// and said as a cook warning naming its door; one wholly outside the
/// bake's bounds is a note only.
#[test]
fn a_door_link_with_an_end_off_the_mesh_is_a_cook_warning_naming_its_door() {
    let root = crate::temp::TempDir::new("nav-door-off");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    // Floor up to z = -1 only: the door at z = -0.2 has floor behind it
    // and none before it. A second door stands far outside the bounds.
    let door = |name: &str, x: f32, z: f32, link: u32| {
        format!(
            "{{name:'{name}',components:{{'og.Transform':{{position:[{x},0,{z}]}},'og.Collider':{{size:[1,2,0.1],offset:[0.5,1,0]}},'og.Door':{{link:{link}}}}}}}"
        )
    };
    write(
        "content/scene.ts",
        &format!(
            "import {{file}} from '@origingame/engine/author';export default file.scene({{entities:[{{name:'floor',components:{{'og.Transform':{{position:[0,-0.1,-3.5]}},'og.Collider':{{size:[10,0.2,5]}}}}}},{},{}]}});",
            door("front door", -0.5, -0.2, 1),
            door("far door", 60.0, 0.0, 2)
        ),
    );
    write(
        "content/navigation.ts",
        "import {file,ref} from '@origingame/engine/author';\nexport default file.navmesh({scene:ref('base/scene'),cellSize:0.2,cellHeight:0.1,bounds:{min:[-6,-2,-7],max:[6,4,3]}});",
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let links: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.contains("links "))
        .collect();
    assert_eq!(links.len(), 1, "{:?}", report.warnings);
    assert!(links[0].contains("1 (door 'front door')"), "{}", links[0]);
    assert!(!links[0].contains("far door"), "{}", links[0]);
}

/// A door's leaf is in the way where it swings to, not only where it is
/// shut: a path from one side of the open leaf to the other goes round it.
#[test]
fn a_path_goes_round_the_leaf_of_an_open_door() {
    use og_ai::nav::{NavMesh, cooked::BundleNav};
    use og_core::glam::Vec3;
    let root = crate::temp::TempDir::new("nav-door-open");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    // Shut it lies along +x from the origin, open along +z.
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file} from '@origingame/engine/author';export default file.scene({entities:[{name:'floor',components:{'og.Transform':{position:[0,-0.1,0]},'og.Collider':{size:[10,0.2,10]}}},{name:'door',components:{'og.Transform':{},'og.Collider':{size:[1,2,0.1],offset:[0.5,1,0]},'og.Door':{link:1,open:true,swing:-1.5}}}]});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/navigation.ts"),
        "import {file,ref} from '@origingame/engine/author';\nexport default file.navmesh({scene:ref('base/scene'),agents:[{radius:0.3}],cellSize:0.1,cellHeight:0.1});",
    )
    .unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let bytes = bundle.read("base/navigation").unwrap();
    let (meta, tiles) = bundle.navmesh("base/navigation", &bytes).unwrap();
    let mesh = NavMesh::from_tiles(meta, tiles).unwrap();
    let at = |x: f32| Vec3::new(x, 0.0, 0.5);
    let path = (mesh.find_path(at(-0.8), at(0.8), Vec3::splat(0.3))).expect("a path");
    assert!(path.complete);
    let long: f32 = path.points.windows(2).map(|p| p[0].distance(p[1])).sum();
    assert!(long > 2.0, "straight through the leaf: {long} m");
}

/// A building on a raised floor whose plot leaves room for a landing but
/// not for its steps straight out (a landing and steps down along the
/// facade) bakes walkable for a 0.35 m agent: its door link has both ends
/// on the mesh and the cook warns of no link.
#[test]
fn a_door_over_a_landing_and_side_steps_links_onto_the_mesh_for_its_agent() {
    use og_ai::nav::cooked::BundleNav;
    let root = crate::temp::TempDir::new("nav-landing");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/materials.ts",
        "import {file} from '@origingame/engine/author';export default file.materials({materials:[{name:'stone',labels:['wall','interior','reveal','floor','ceiling','foundation','roof','gable','eave','fascia','steps','rail','frame','leaf','road','pavement','ground','kerb'],surface:{color:[0.5,0.5,0.5]}}]});",
    );
    // The floor 1.5 m up; 2 m before the front: a landing fits, the
    // steps straight out (2.4 m) do not.
    let door = "{width:1.1,height:2.2,sill:0,rise:0,kind:0,depth:0.1,dressing:{frame:0.08,frameDepth:0.1,inset:0.1,fill:'leaf',mullions:0,transoms:0,bar:0,sill:null,lintel:null,canopy:null}}";
    let building = format!(
        "{{foundation:{{level:'lowest',height:0,plinth:1.5,depth:0.5}},storeys:[{{height:3,inset:0,slab:0}}],wall:0.3,openings:[{door}],facades:[{{parts:[{{size:'fill',length:1,opening:null}},{{size:'abs',length:2,opening:0}},{{size:'fill',length:1,opening:null}}]}}],uses:[{{facade:0,from:0,to:0,sides:'front'}}],roof:{{kind:'flat',angle:0,upper:0,rise:0,overhang:0,thickness:0.2,parapet:0,coping:0}},steps:{{riser:0.17,tread:0.3,margin:0.3}},courses:[]}}"
    );
    write(
        "content/town.ts",
        &format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.district({{seed:7,region:{{kind:'along',street:{{points:[[0,0],[0,12]],width:4,sidewalk:1}},depth:12}},lots:{{width:[12,12],depth:[12,12]}},buildings:{{density:1,rules:[{{setback:[2,1,1],building:{building}}}]}},materials:ref('base/materials')}});"
        ),
    );
    // Its door turns, on the one navmesh of its scene.
    let doors = |b: &Bundle| {
        let scene = b.load_scene("base/town").unwrap();
        (scene.entities.iter().enumerate())
            .filter(|(_, e)| e.name.contains("/door-"))
            .map(|(i, _)| {
                let bound = scene.bindings.get(&i).and_then(|c| c.get("og.Door"));
                bound.and_then(|d| d.get("mesh")).cloned()
            })
            .collect::<Vec<_>>()
    };
    let nav = "import {file,ref} from '@origingame/engine/author';\nexport default file.navmesh({scene:ref('base/town'),agents:[{radius:0.35,height:1.8,climb:0.4,slope:40}],cellSize:0.2,cellHeight:0.1,bounds:{min:[-20,-2,-4],max:[20,8,16]}});";
    write("content/navigation.ts", nav);
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).unwrap();
    let bytes = b.read("base/navigation").unwrap();
    let links = b.navmesh_links("base/navigation", &bytes).unwrap();
    assert!(!links.is_empty(), "no door was linked");
    let (meta, tiles) = b.navmesh("base/navigation", &bytes).unwrap();
    let mesh = og_ai::nav::NavMesh::from_tiles(meta, tiles)
        .unwrap()
        .with_links(links.clone());
    for (id, l) in &links {
        assert!(
            mesh.link_ends(*id).is_some(),
            "door link {id} from {} to {} has an end off the mesh",
            l.start,
            l.end
        );
    }
    let warned: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.contains("links "))
        .collect();
    assert!(warned.is_empty(), "{warned:?}");
    assert!(!doors(&b).is_empty());
    for mesh in doors(&b) {
        assert!(mesh.is_some_and(|m| m.to_string().contains("base/navigation")));
    }
    // On two, the game says which.
    write("content/other.ts", nav);
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).unwrap();
    assert!(doors(&b).iter().all(Option::is_none), "{:?}", doors(&b));
}

/// The floor over a terrain's cliffs is the rock a body stands on. Under
/// them the field goes on, metres below: a floor there is one inside the hill.
#[test]
fn a_navmesh_walks_on_a_terrains_cliffs_and_not_inside_them() {
    use og_ai::nav::cooked::BundleNav;
    use og_core::glam::{Vec2, Vec3};
    let root = crate::temp::TempDir::new("nav-cliffs");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    // A plain and a plateau 12 m over it, 55 degrees between them.
    std::fs::write(
        root.join("content/land.ts"),
        "import {file} from '@origingame/engine/author';const heights=[];for(let j=0;j<65;j++)for(let i=0;i<65;i++)heights.push(Math.min(12,Math.max(0,((i-28)*1.4))));export default file.terrain({source:{kind:'heightfield',field:{columns:65,rows:65,heights}},generate:{size:{x:64,y:64},columns:65,rows:65,seed:4,stages:[{kind:'cliffs'}]},layers:[{color:[0.3,0.3,0.3]}]});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/navigation.ts"),
        "import {file,ref} from '@origingame/engine/author';\nexport default file.navmesh({terrains:[{terrain:ref('base/land')}]});",
    )
    .unwrap();
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).unwrap();
    let land = b
        .terrain("base/land", &b.read("base/land").unwrap())
        .unwrap();
    let rock: Vec<[Vec3; 3]> = (land.cliffs.iter())
        .flat_map(|c| {
            c.faces()
                .map(|t| t.map(|i| Vec3::from(c.positions[i as usize])))
        })
        .collect();
    assert!(!rock.is_empty(), "the slope made no cliff");
    // Whether the next face over a place looks up: it stands in the rock.
    let inside = |p: Vec3| {
        let over = rock.iter().filter_map(|&[a, b, c]| {
            let (ab, ac, at) = (b - a, c - a, p - a);
            let flat = |u: Vec3, v: Vec3| Vec2::new(u.x, u.z).perp_dot(Vec2::new(v.x, v.z));
            let whole = flat(ab, ac);
            let (v, w) = (flat(at, ac) / whole, flat(ab, at) / whole);
            let gap = v * ab.y + w * ac.y - at.y;
            (v >= 0.0 && w >= 0.0 && v + w <= 1.0 && gap > 0.6).then_some((gap, whole < 0.0))
        });
        over.min_by(|a, b| a.0.total_cmp(&b.0))
            .is_some_and(|(_, up)| up)
    };
    let bytes = b.read("base/navigation").unwrap();
    let (_, tiles) = b.navmesh("base/navigation", &bytes).unwrap();
    let floors: Vec<Vec3> = (tiles.iter())
        .flat_map(|t| {
            t.polys.iter().map(|p| {
                let n = p.vert_count as usize;
                p.verts[..n]
                    .iter()
                    .map(|&v| t.verts[v as usize])
                    .sum::<Vec3>()
                    / n as f32
            })
        })
        .collect();
    assert!(floors.iter().any(|p| p.y > 11.0) && floors.iter().any(|p| p.y < 1.0));
    let buried: Vec<_> = floors.iter().filter(|&&p| inside(p)).collect();
    assert!(buried.is_empty(), "floors inside the rock: {buried:?}");
}

/// Ways this could fail: a plant's others are not cooked, the scatter names
/// models that do not exist or draws one tree for all, a felled wood leaves
/// no trunks, trees come up or fall where they are kept out, or a published game
/// that names a set's first plant is left without the rest.
#[test]
fn a_stand_grows_a_wood_of_a_plants_individuals() {
    let root = crate::temp::TempDir::new("stand");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    let write = |file: &str, declaration: &str| {
        std::fs::write(root.join(format!("content/{file}.ts")), format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.{declaration};"
        )).unwrap();
    };
    let tree = |more: &str| {
        format!(
            "model({{kind:'geometry',desc:{{items:[{{name:'tree',input:{{kind:'plant',desc:{{
                levels:1,trunk:{{length:6,radius:0.12,children:8}},{more}}}}}}}]}}}})"
        )
    };
    // A tree that says nothing of `variants` is a set of four.
    write("tree", &tree("seed:1"));
    write("bush", &tree("variants:2"));
    std::fs::write(
        root.join("project.ts"),
        "import {defineProject,ref} from '@origingame/engine/author';export default defineProject({name:'stand',id:'stand',entry:'src/main.ts',roots:[ref('base/bush')]});",
    )
    .unwrap();
    write("dead", &tree("variants:1,loss:{dead:1,top:0.2}"));
    write(
        "wood",
        "scatter({area:[60,60],kinds:[
            {target:{kind:'model',asset:ref('base/tree')},role:'collide',collider:{shape:'cylinder',radius:0.12,height:4,offset:[0,2,0]}},
            {target:{kind:'model',asset:ref('base/dead')}}
        ],stands:[{years:60,species:[{forms:[{from:0,kind:0}],snag:1,crown:1.5,height:6,growth:10,life:60,seeds:4,
            exclude:[{kind:'path',points:[{x:-40,y:0},{x:40,y:0}],size:8}]}]}]})",
    );
    let options = CookOptions {
        schemas: og_cook::cook::engine_schemas(),
        ..Default::default()
    };
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let b = Bundle::open(&root.join("cooked")).unwrap();
    let index = og_cook::cook::assets::Index::read(&root).unwrap();
    let plan = index.publish_plan(b.manifest());
    let omitted = |id: &str| plan.omitted.iter().any(|o| o.id == id);
    assert!(!omitted("base/bush#individual-1") && omitted("base/tree#individual-1"));
    let scene = b.load_scene("base/wood").unwrap();
    let mut models: Vec<String> = (scene.bindings.values())
        .filter_map(|b| b.get("og.CoverModel"))
        .map(|c| c["model"]["$ogRef"].as_str().unwrap().to_string())
        .collect();
    let covers = (scene.components.iter())
        .find(|t| t.name == "og.CoverModel")
        .unwrap();
    let at = og_core::Layout::of(&covers.schema).range(covers.schema.field_index("sway").unwrap());
    let sway = |model: &str| {
        let mut rows = covers.iter();
        let (_, row) = rows
            .find(|(e, _)| scene.bindings[e]["og.CoverModel"]["model"]["$ogRef"] == model)
            .unwrap();
        f32::from_le_bytes(row[at.clone()].try_into().unwrap())
    };
    // Unasked, what grows sways in the wind, and dead wood hardly.
    assert_eq!(sway("base/tree#individual-3"), 1.0);
    assert!((sway("base/dead") - 0.1).abs() < 1e-6);
    models.sort();
    assert_eq!(
        models,
        [
            "base/dead",
            "base/tree",
            "base/tree#individual-1",
            "base/tree#individual-2",
            "base/tree#individual-3"
        ]
    );
    let heights: Vec<f32> = (models[1..].iter())
        .map(|m| {
            let m = b.load_model(m).unwrap();
            let all = m.primitives.iter().flat_map(|p| &p.vertices);
            all.map(|v| v.position[1]).fold(0.0, f32::max)
        })
        .collect();
    assert!(
        heights.windows(2).all(|h| (h[0] - h[1]).abs() > 0.05),
        "{heights:?}"
    );
    let bytes = b.read("base/wood#instances").unwrap();
    let set = b.instance_set("base/wood#instances", &bytes).unwrap();
    assert!(set.instances.len() > 60, "{}", set.instances.len());
    assert!(set.instances.iter().all(|i| i.position[2].abs() >= 3.9));
    let lying: Vec<_> = (set.instances.iter())
        .map(|i| {
            (
                i.position[2],
                (i.rotation() * og_core::glam::Vec3::Y) * i.scale().y,
            )
        })
        .filter(|(_, way)| way.y < 0.2 * way.length())
        .collect();
    assert!(lying.len() > 2);
    // Nor does a trunk of the wood lie across the path it keeps off.
    assert!(
        lying
            .iter()
            .all(|(z, way)| (z + 6.0 * way.z) * z.signum() >= 3.9),
        "{lying:?}"
    );
}
