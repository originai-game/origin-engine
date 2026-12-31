use super::*;

/// A generated terrain whose stages lay a settlement cooks `<id>#semantics`
/// holding the sites, roads and plots og.procgen.heightmap answers for the
/// same desc, in the terrain's frame; a changed generation cooks it again,
/// and a terrain that lays none cooks none.
#[test]
fn a_generated_settlement_cooks_its_world_semantics() {
    use og_cook::format::{CookedWorldSemantics, NONE, crossing_kind, site_kind};
    let root = crate::temp::TempDir::new("terrain-semantics");
    crate::init_project(&root);
    let desc = |seed: u32, roads: bool| {
        let mut stages = vec![];
        if roads {
            stages.push(serde_json::json!({
                "kind": "roads",
                "points": [{"x": -100, "y": -80}, {"x": 90, "y": 100}],
                "sites": {"count": 2, "spacing": 90, "least": 0.05, "flatness": 20,
                    "slope": {"min": 0, "max": 20, "fade": 8},
                    "height": {"min": -100, "max": 100, "fade": 0},
                    "water": {"min": 0, "max": 1e9, "fade": 0}},
                "section": {"parts": [{"name": "deck", "width": 2.5}, {"name": "verge", "width": 1}]}
            }));
            stages.push(serde_json::json!({
                "kind": "plots", "seed": 3, "radius": 90, "minWidth": 8, "maxWidth": 12,
                "minDepth": 10, "maxDepth": 14, "setback": 5, "gap": 2, "slope": 30
            }));
        }
        serde_json::json!({
            "size": {"x": 240, "y": 240}, "columns": 61, "rows": 61, "seed": seed,
            "noise": {"maxHeight": 12, "frequency": 1.2, "octaves": 3},
            "stages": stages,
        })
    };
    let id = "base/terrain/land";
    let semantics = og_cook::format::world_semantics_id(id);
    let options = CookOptions::default();
    let cook = |d: &serde_json::Value| {
        let path = root.join("content/terrain/land.ts");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("import {{file}} from '@origingame/engine/author';export default file.terrain({{generate:{d},tile:32}});"),
        )
        .unwrap();
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        Bundle::open(&root.join("cooked")).unwrap()
    };
    let decode = |b: &Bundle| -> CookedWorldSemantics {
        let bytes = b.read(&semantics).unwrap();
        b.world_semantics(&semantics, &bytes).unwrap()
    };

    let mut previous = None;
    for seed in [7, 8] {
        let d = desc(seed, true);
        let bundle = cook(&d);
        let sem = decode(&bundle);
        let bytes = bundle.read(&semantics).unwrap().to_vec();
        let wire = og_api::wire::encode_value(&og_api::wire::WireValue::from(d.clone()));
        let want = og_generation::og_procgen_heightmap(Some(&wire), None, None)
            .unwrap()
            .settlement;
        assert!(
            !want.sites.is_empty() && !want.roads.is_empty() && !want.plots.is_empty(),
            "the desc lays no settlement: sites {}, roads {}, plots {}",
            want.sites.len(),
            want.roads.len(),
            want.plots.len()
        );
        assert_eq!(sem.seed(), u64::from(seed));
        assert_eq!(
            [
                sem.meta.min_x,
                sem.meta.max_x,
                sem.meta.min_z,
                sem.meta.max_z
            ],
            [-120.0, 120.0, -120.0, 120.0],
            "bounds are not the terrain's frame"
        );

        assert_eq!(sem.sites.len(), want.sites.len());
        for (i, (row, site)) in sem.sites.iter().zip(&want.sites).enumerate() {
            assert_eq!(row.id, i as u32);
            assert_eq!(row.kind, site_kind::SETTLEMENT);
            assert_eq!([row.x, row.z], [site.position.x, site.position.y]);
            assert_eq!(row.score, site.score);
            assert!(
                (sem.meta.min_y..=sem.meta.max_y).contains(&row.y),
                "site {i} stands at {} off the ground",
                row.y
            );
        }

        assert_eq!(sem.roads.len(), want.roads.len());
        for (row, road) in sem.roads.iter().zip(&want.roads) {
            assert_eq!([row.from_site, row.to_site], [NONE, NONE]);
            assert_eq!(row.width, 7.0, "the section's two parts either side");
            let stations = sem.stations_of(row);
            assert_eq!(stations.len(), road.stations.len());
            for ((st, p), &distance) in stations.iter().zip(&road.stations).zip(&road.distances) {
                assert_eq!([st.x, st.y, st.z, st.distance], [p.x, p.y, p.z, distance]);
                let bridged = road
                    .bridges
                    .iter()
                    .any(|b| distance >= b.x && distance <= b.y);
                assert_eq!(st.crossing == crossing_kind::BRIDGE, bridged);
            }
        }

        assert_eq!(sem.plots.len(), want.plots.len());
        for (row, plot) in sem.plots.iter().zip(&want.plots) {
            assert_eq!([row.site_id, row.road_id], [plot.site, plot.road]);
            let corners: Vec<[f32; 2]> = plot.footprint.iter().map(|c| [c.x, c.y]).collect();
            assert_eq!(
                corners,
                [
                    [row.x0, row.z0],
                    [row.x1, row.z1],
                    [row.x2, row.z2],
                    [row.x3, row.z3]
                ]
            );
            assert_eq!(
                [row.height, row.low, row.high, row.slope_deg],
                [plot.height, plot.min_height, plot.max_height, plot.slope]
            );
            // Inside its own footprint.
            let cx = 0.25 * (row.x0 + row.x1 + row.x2 + row.x3);
            let cz = 0.25 * (row.z0 + row.z1 + row.z2 + row.z3);
            assert_eq!(sem.plot_at(cx, cz).map(|p| p.id), Some(row.id));
        }
        // A site's radius reaches the farthest corner of its plots.
        for plot in &sem.plots {
            let site = &sem.sites[plot.site_id as usize];
            let reach = (plot.x0 - site.x).hypot(plot.z0 - site.z);
            assert!(reach <= site.radius + 1e-3, "{reach} past {}", site.radius);
        }

        assert_eq!(
            cook(&d).read(&semantics).unwrap().to_vec(),
            bytes,
            "a warm cook changed the semantics"
        );
        if let Some(old) = previous.replace(bytes.clone()) {
            assert_ne!(old, bytes, "a new seed kept the old semantics");
        }
    }

    let bundle = cook(&desc(8, false));
    assert!(bundle.read(id).is_ok());
    assert!(
        bundle.read(&semantics).is_err(),
        "a terrain that lays no settlement kept a #semantics"
    );
}

/// A road's stone bridge cooks with the scatter that lays the road: its
/// stones are left unweathered unless the desc asks, whatever else of their
/// masonry it gives, and its levels shade as the full mesh does.
#[test]
fn a_scatters_stone_bridge_cooks_with_levels_shaded_as_it_is() {
    let cook = |masonry: &str| {
        let root = crate::temp::TempDir::new("stone-bridge");
        crate::init_project(&root);
        for (file, text) in [
            ("prefabs/post", "file.prefab({entity:{name:'post',components:{'og.Transform':{}}}})".to_string()),
            ("materials/road", "file.materials({materials:['ground','stone','mortar'].map(name=>({name,labels:[name],tile:[2,2],surface:{color:[0.5,0.5,0.5]}}))})".to_string()),
            ("terrain/land", format!("file.terrain({{source:{{kind:'heightfield',field:{{columns:121,rows:41,heights:Array.from({{length:121*41}},(_,i)=>4-8*Math.exp(-(((i%121-60)/18)**4)))}}}},\
                generate:{{size:{{x:120,y:40}},columns:121,rows:41,sea:-1,stages:[{{kind:'roads',points:[{{x:-52,y:0}},{{x:52,y:0}}],cost:{{grade:0.12,bridge:120}},\
                stoneBridge:{{masonry:{masonry}}},section:{{parts:[{{name:'deck',width:2.5}}]}}}}]}},tile:40}})")),
            ("scatter/roads", "file.scatter({kinds:[{target:{kind:'prefab',asset:ref('base/prefabs/post')},role:'entity'}],project:ref('base/terrain/land'),layers:[],\
                roads:{materials:ref('base/materials/road'),parts:{deck:'ground',stone:'stone',break:'stone',mortar:'mortar'}}})".to_string()),
        ] {
            let path = root.join(format!("content/{file}.ts"));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("import {{file,ref}} from '@origingame/engine/author';export default {text};")).unwrap();
        }
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let model = bundle.load_model("base/scatter/roads#roads").unwrap();
        (root, bundle, model)
    };
    let (_root, bundle, bridge) = cook("{course:0.5}");
    let (_other, _, asked) = cook("{course:0.5,relief:0}");
    assert_eq!(bridge.primitives, asked.primitives);
    let stones = (bridge.primitives.iter())
        .max_by_key(|p| p.triangle_count(0))
        .unwrap();
    assert!(stones.lods.len() > 2, "{} levels", stones.lods.len());
    for lod in 1..stones.lods.len() {
        let [off] = levels::shading_off(&bundle, &bridge, stones, lod, [60.0]);
        assert!(
            off < 0.1,
            "level {lod}: {off} of the area is shaded over 60 degrees off"
        );
    }
}

/// A scatter's density band on `road` reads the metres past the road's edge
/// as it is laid.
#[test]
fn a_scatter_keeps_off_a_road_and_grows_beside_it() {
    let root = crate::temp::TempDir::new("scatter-road");
    crate::init_project(&root);
    for (file, text) in [
        (
            "models/post",
            "file.model({kind:'geometry',desc:{items:[{name:'m',input:{kind:'material',desc:{}}},{name:'post',input:{kind:'part',desc:{material:'m',geometry:{kind:'boxGeometry',desc:{}}}}}]}})",
        ),
        (
            "terrain/land",
            "file.terrain({source:{kind:'heightfield',field:{columns:121,rows:81,heights:Array(121*81).fill(2)}},\
            generate:{size:{x:120,y:80},columns:121,rows:81,stages:[{kind:'roads',points:[{x:-52,y:0},{x:52,y:0}],\
            vary:{width:0,wander:0},section:{parts:[{name:'deck',width:2.5}]}}]},tile:40})",
        ),
        (
            "scatter/kept",
            "file.scatter({kinds:[0,1].map(()=>({target:{kind:'model',asset:ref('base/models/post')}})),project:ref('base/terrain/land'),layers:[\
            {kind:0,radius:2,density:[{field:'road',min:4,max:100}]},{kind:1,seed:5,radius:2,density:[{field:'road',min:0,max:3}]}]})",
        ),
        (
            "scatter/grown",
            "file.scatter({kinds:[{target:{kind:'model',asset:ref('base/models/post')}}],project:ref('base/terrain/land'),stands:[{years:20,\
            species:[{forms:[{from:0,kind:0}],crown:1,height:3,growth:4,life:40,seeds:8,arrival:1,habitat:[{field:'road',min:4,max:100}]}]}]})",
        ),
    ] {
        let path = root.join(format!("content/{file}.ts"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("import {{file,ref}} from '@origingame/engine/author';export default {text};"),
        )
        .unwrap();
    }
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    // The road runs along x at z 0, 2.5 m either side, on a ground sampled
    // every metre.
    let reach = |scatter: &str, kind: u16| {
        let id = format!("base/scatter/{scatter}#instances");
        let set = bundle
            .instance_set(&id, &bundle.read(&id).unwrap())
            .unwrap();
        (set.instances.iter())
            .filter(|i| i.kind == kind && i.position[0].abs() < 45.0)
            .map(|i| i.position[2].abs())
            .fold([f32::MAX, 0.0], |[a, b], z| [a.min(z), b.max(z)])
    };
    let [_, beside] = reach("kept", 1);
    // A layer and a stand alike.
    for [clear, far] in [reach("kept", 0), reach("grown", 0)] {
        assert!(
            (5.5..9.0).contains(&clear) && far > 20.0,
            "{clear} to {far} m"
        );
    }
    assert!((3.0..6.5).contains(&beside), "{beside} m");
}

/// A scatter's copies stand round every plot its terrain laid: panels meet at
/// the corners and stop at the gate, posts share their corners, and an inset
/// row lies that far in.
#[test]
fn a_scatter_walls_the_plots_its_terrain_laid() {
    let root = crate::temp::TempDir::new("scatter-plots");
    crate::init_project(&root);
    for (file, text) in [
        (
            "models/post",
            "file.model({kind:'geometry',desc:{items:[{name:'m',input:{kind:'material',desc:{}}},{name:'post',input:{kind:'part',desc:{material:'m',geometry:{kind:'boxGeometry',desc:{}}}}}]}})",
        ),
        (
            "terrain/land",
            "file.terrain({source:{kind:'heightfield',field:{columns:121,rows:81,heights:Array(121*81).fill(2)}},\
            generate:{size:{x:120,y:80},columns:121,rows:81,stages:[{kind:'roads',points:[{x:-52,y:-10},{x:52,y:14}],\
            sites:{count:1,spacing:50,least:0,flatness:20,slope:{min:0,max:20,fade:8},height:{min:-100,max:100,fade:0},water:{min:0,max:1e9,fade:0}},\
            vary:{width:0,wander:0},section:{parts:[{name:'deck',width:2.5}]}},\
            {kind:'plots',seed:3,radius:200,minWidth:9,maxWidth:13,minDepth:11,maxDepth:15,setback:3,gap:2,slope:30}]},tile:40})",
        ),
        (
            "scatter/yards",
            "file.scatter({kinds:[0,1,2,3].map(()=>({target:{kind:'model',asset:ref('base/models/post')}})),project:ref('base/terrain/land'),plots:{along:[\
            {kind:0,spacing:2,stretch:2,gate:{width:3,at:0.25}},{kind:1,spacing:2.5},\
            {kind:2,spacing:1,inset:1.5,sides:['back']},{kind:3,spacing:2.5,share:0.5}]}})",
        ),
    ] {
        let path = root.join(format!("content/{file}.ts"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("import {{file,ref}} from '@origingame/engine/author';export default {text};"),
        )
        .unwrap();
    }
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let id = og_cook::format::world_semantics_id("base/terrain/land");
    let bytes = bundle.read(&id).unwrap();
    let sem = bundle.world_semantics(&id, &bytes).unwrap();
    let plots = &sem.plots;
    let id = "base/scatter/yards#instances";
    let set = bundle.instance_set(id, &bundle.read(id).unwrap()).unwrap();
    assert!(plots.len() > 3, "{} plots", plots.len());
    type P = [f32; 2];
    let far = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    // Metres from `p` to the edge from `a` to `b`.
    let off = |p: P, [a, b]: [P; 2]| {
        let l = far(a, b);
        let t = ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / (l * l);
        let t = t.clamp(0.0, 1.0);
        far(p, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
    };
    let copies = |kind: u16| -> Vec<&og_render_data::instances::Instance> {
        set.instances.iter().filter(|i| i.kind == kind).collect()
    };
    let at = |i: &og_render_data::instances::Instance| [i.position[0], i.position[2]];
    let mut seen = [0; 4];
    let mut taken = 0;
    for p in plots {
        let q: [P; 4] = [[p.x0, p.z0], [p.x1, p.z1], [p.x2, p.z2], [p.x3, p.z3]];
        let edges: [[P; 2]; 4] = std::array::from_fn(|i| [q[i], q[(i + 1) % 4]]);
        let on = |x: P| edges.iter().map(|e| off(x, *e)).fold(f32::MAX, f32::min) < 0.02;
        let round: f32 = edges.iter().map(|[a, b]| far(*a, *b)).sum();
        // The panels' lengths make up the way round, but for the gate.
        let panels: Vec<_> = (copies(0).into_iter()).filter(|i| on(at(i))).collect();
        let laid: f32 = panels.iter().map(|i| 2.0 * i.scale().z).sum();
        assert!((laid - (round - 3.0)).abs() < 0.05, "{laid} of {round} m");
        // The gate is a quarter along from the left: the front's second
        // corner, seen from the road.
        let gate: P = std::array::from_fn(|k| q[1][k] + 0.25 * (q[0][k] - q[1][k]));
        for i in &panels {
            let clear = far(at(i), gate) - i.scale().z;
            assert!(clear > 1.45, "a panel {clear} m from the gate's middle");
        }
        // A post on every corner, and only one.
        let posts: Vec<P> = (copies(1).into_iter().map(at)).filter(|x| on(*x)).collect();
        for c in q {
            assert_eq!(posts.iter().filter(|x| far(**x, c) < 0.5).count(), 1);
        }
        // The back, seen from the road, is the edge past the second corner.
        let back: Vec<P> = (copies(2).into_iter().map(at))
            .filter(|x| sem.plot_at(x[0], x[1]).map(|o| o.id) == Some(p.id))
            .collect();
        for x in &back {
            assert!((off(*x, edges[2]) - 1.5).abs() < 0.02);
            assert!(off(*x, edges[1]) > 1.48 && off(*x, edges[3]) > 1.48);
        }
        taken += usize::from(copies(3).into_iter().any(|i| on(at(i))));
        for (n, count) in [panels.len(), posts.len(), back.len(), 0]
            .into_iter()
            .enumerate()
        {
            assert!(count > 0 || n == 3);
            seen[n] += count;
        }
    }
    assert!(
        0 < taken && taken < plots.len(),
        "{taken} of {}",
        plots.len()
    );
    // Nothing stands anywhere else.
    for (kind, n) in seen.into_iter().enumerate().take(3) {
        assert_eq!(copies(kind as u16).len(), n, "kind {kind}");
    }
}

#[test]
fn a_scatter_keeps_out_of_ruts_narrower_than_the_samples() {
    let root = crate::temp::TempDir::new("scatter-rut");
    crate::init_project(&root);
    // Ruts 0.5 m wide from 0.6 m off the line, on ground sampled every 2 m:
    // a row of samples lies along the line and none in a rut.
    let land = |parts: &str| {
        format!(
            "file.terrain({{source:{{kind:'heightfield',field:{{columns:61,rows:41,heights:Array(61*41).fill(2)}}}},\
            generate:{{size:{{x:120,y:80}},columns:61,rows:41,stages:[{{kind:'roads',points:[{{x:-52,y:0}},{{x:52,y:0}}],\
            vary:{{width:0,wander:0,bend:0}},section:{{parts:[{parts}]}}}}]}},tile:40}})"
        )
    };
    let layers = "{kind:0,radius:0.4,exclude:[{kind:'mask',field:'rut',within:0}]},\
        {kind:1,seed:5,radius:0.4,exclude:[{kind:'mask',field:'rut',within:0.3}]},\
        {kind:2,seed:7,radius:0.4,exclude:[{kind:'mask',field:'road',within:1}]}";
    let scatter = |land: &str| {
        format!(
            "file.scatter({{kinds:[0,1,2].map(()=>({{target:{{kind:'model',asset:ref('base/models/post')}}}})),\
            project:ref('base/terrain/{land}'),layers:[{layers}]}})"
        )
    };
    for (file, text) in [
        (
            "models/post",
            "file.model({kind:'geometry',desc:{items:[{name:'m',input:{kind:'material',desc:{}}},{name:'post',input:{kind:'part',desc:{material:'m',geometry:{kind:'boxGeometry',desc:{}}}}}]}})".to_string(),
        ),
        (
            "terrain/rutted",
            land("{name:'crown',width:0.6,top:{x:0.05,y:0.05}},{name:'rut',width:0.5,top:{x:-0.05,y:-0.05}},{name:'edge',width:1.4}"),
        ),
        ("terrain/even", land("{name:'deck',width:2.5}")),
        ("scatter/rutted", scatter("rutted")),
        ("scatter/even", scatter("even")),
        (
            "scatter/grown",
            "file.scatter({kinds:[{target:{kind:'model',asset:ref('base/models/post')}}],project:ref('base/terrain/rutted'),stands:[{years:10,\
            species:[{forms:[{from:0,kind:0}],crown:0.2,height:0.5,growth:2,life:20,seeds:200,arrival:1,exclude:[{kind:'mask',field:'rut',within:0}]}]}]})"
                .to_string(),
        ),
    ] {
        let path = root.join(format!("content/{file}.ts"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("import {{file,ref}} from '@origingame/engine/author';export default {text};"),
        )
        .unwrap();
    }
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    // How many of a kind stand between two distances off the line.
    let count = |scatter: &str, kind: u16, from: f32, to: f32| {
        let id = format!("base/scatter/{scatter}#instances");
        let set = bundle
            .instance_set(&id, &bundle.read(&id).unwrap())
            .unwrap();
        (set.instances.iter())
            .filter(|i| i.kind == kind && i.position[0].abs() < 45.0)
            .filter(|i| (from..to).contains(&i.position[2].abs()))
            .count()
    };
    // Clear to the rut's edges, and no further.
    assert_eq!(count("rutted", 0, 0.61, 1.09), 0);
    assert!(count("rutted", 0, 0.4, 0.6) > 5 && count("rutted", 0, 1.1, 1.3) > 5);
    assert_eq!(count("rutted", 1, 0.31, 1.39), 0);
    assert!(count("rutted", 1, 0.0, 0.3) > 5 && count("rutted", 1, 1.4, 1.6) > 5);
    // So too what grows in a stand.
    assert_eq!(count("grown", 0, 0.61, 1.09), 0);
    assert!(count("grown", 0, 0.3, 0.6) > 5 && count("grown", 0, 1.1, 1.4) > 5);
    // Without a rut there is nothing to keep out of.
    assert!(count("even", 0, 0.6, 1.1) > 5 && count("even", 1, 0.6, 1.1) > 5);
    // Another field, straight between the samples: 0 at 2 m, 1.5 at 4 m.
    assert_eq!(count("even", 2, 0.0, 3.3), 0);
    assert!(count("even", 2, 3.4, 5.0) > 5);
}

/// Roads with no room for `cost.radius` through a place they join cook with
/// the widest bend that fits, and the cook warns where it is and how wide.
#[test]
fn roads_without_room_for_their_bends_cook_and_warn() {
    let root = crate::temp::TempDir::new("tight-road");
    crate::init_project(&root);
    let cook = |radius: f32| {
        let path = root.join("content/terrain/hills.ts");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!(
                "import {{file}} from '@origingame/engine/author';export default file.terrain({{generate:{{\
                size:{{x:480,y:480}},columns:121,rows:121,seed:11,noise:{{maxHeight:42,frequency:2,octaves:5,gain:0.42}},\
                stages:[{{kind:'roads',points:[{{x:-215,y:-190}},{{x:40,y:10}},{{x:215,y:180}}],\
                cost:{{step:1,reach:4,grade:0.13,radius:{radius}}},section:{{parts:[{{name:'deck',width:1.5}}]}}}}]}},tile:32}});"
            ),
        )
        .unwrap();
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let said = report.warnings.iter().filter(|w| w.contains("cost.radius"));
        said.cloned().collect::<Vec<_>>()
    };
    let said = cook(300.0);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("terrain/hills") && said[0].contains(" m at (4"),
        "{said:?}"
    );
    assert_eq!(cook(6.0), [""; 0]);
}

/// A layer's `ground` says how it gives and its `soft` what of that is
/// otherwise; without one, only the snow and the wet soil of a file.surface
/// give.
#[test]
fn a_layers_ground_gives_as_it_says_or_as_its_surface_is() {
    let root = crate::temp::TempDir::new("layer-ground");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(format!("content/{file}.ts"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            format!("import {{file,ref}} from '@origingame/engine/author';export default {text};"),
        )
        .unwrap();
    };
    let soil =
        |moisture: f32| format!("file.surface({{pattern:'soil',side:32,moisture:{moisture}}})");
    write("textures/snow", "file.surface({pattern:'snow',side:32})");
    write("textures/dry", &soil(0.39));
    write("textures/wet", &soil(0.4));
    write(
        "textures/gravel",
        "file.surface({pattern:'alluvium',side:32,moisture:1})",
    );
    write(
        "terrain/land",
        "file.terrain({generate:{size:{x:20,y:20},columns:21,rows:21,noise:{maxHeight:1}},tile:20,layers:[\
        {ground:'dirt'},{ground:'snow',soft:{depth:0.5}},{ground:'mud',soft:{depth:0}},{soft:{depth:0.3}},\
        ...['snow','dry','wet','gravel'].map(t=>({albedo:ref('base/textures/'+t)})),\
        {albedo:ref('base/textures/snow'),ground:'sand'},{albedo:ref('base/textures/snow'),soft:{depth:0}},\
        {albedo:ref('base/textures/sand')},{albedo:ref('base/textures/sand'),directed:false},{albedo:ref('base/textures/shore')}]})",
    );
    write("textures/sand", "file.surface({pattern:'sand',side:32})");
    write(
        "textures/shore",
        "file.surface({pattern:'sand',side:32,moisture:0.7})",
    );
    let cook = || {
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let id = "base/terrain/land";
        let terrain = bundle.terrain(id, &bundle.read(id).unwrap()).unwrap();
        (terrain
            .layers
            .iter()
            .map(|l| (l.layer.soft, l.layer.directed)))
        .unzip::<_, _, Vec<_>, Vec<_>>()
    };
    let (soft, directed) = cook();
    // The wind lays dry sand one way; the rest lies any way.
    assert_eq!(
        (0..directed.len())
            .filter(|&i| directed[i])
            .collect::<Vec<_>>(),
        [10]
    );
    let deep: Vec<bool> = soft.iter().map(|s| s.depth > 0.0).collect();
    assert_eq!(
        deep,
        [
            true, true, false, true, true, false, true, false, true, false, true, true, false
        ]
    );
    // What `soft` leaves out stays the ground's, and grounds differ.
    assert_eq!(
        soft[1],
        og_render_data::SoftGround {
            depth: 0.5,
            ..soft[4]
        }
    );
    assert!(soft[0].firmness != soft[4].firmness && soft[8].firmness != soft[4].firmness);
    // The terrain follows its texture's surface.
    write("textures/dry", &soil(0.6));
    assert_eq!(cook().0[5], soft[6]);
    assert_eq!(soft[10], soft[8]);
}

/// A layer without maps lies in beds unless it says 0, one with them only
/// where it says how thick.
#[test]
fn a_layer_says_whether_its_rock_lies_in_beds() {
    let root = crate::temp::TempDir::new("layer-beds");
    crate::init_project(&root);
    let path = root.join("content/terrain/land.ts");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        path,
        "import {file} from '@origingame/engine/author';export default file.terrain({\
        generate:{size:{x:20,y:20},columns:21,rows:21,noise:{maxHeight:1}},tile:20,\
        layers:[{tile:5},{tile:5,bedding:0},{tile:5,bedding:2}]});",
    )
    .unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let id = "base/terrain/land";
    let terrain = bundle.terrain(id, &bundle.read(id).unwrap()).unwrap();
    let beds = |albedo| -> Vec<f32> {
        let layers = terrain
            .layers
            .iter()
            .map(|l| og_render_data::TerrainLayer { albedo, ..l.layer });
        layers.map(|l| l.beds(false)).collect()
    };
    assert_eq!(beds(None), [1.5, 0.0, 2.0]);
    let map = Some(og_render_data::TextureHandle::from_index(0));
    assert_eq!(beds(map), [0.0, 0.0, 2.0]);
}
