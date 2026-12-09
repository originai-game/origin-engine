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
