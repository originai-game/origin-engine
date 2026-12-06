use super::*;

#[test]
fn world_semantics_roundtrip_queries_and_facts() {
    let mut pool = StringPool::new();
    let town_name = pool.push("oakridge");
    let bld_name = pool.push("tavern_01");
    let cave_name = pool.push("echo_cavern");

    let (seed_lo, seed_hi) = manifest::split_u64(0x1122_3344_5566_7788);
    let sem = CookedWorldSemantics {
        meta: WorldSemanticsMeta {
            seed_lo,
            seed_hi,
            world_size_x: 200.0,
            world_size_z: 200.0,
            min_x: -100.0,
            min_y: 0.0,
            min_z: -100.0,
            max_x: 100.0,
            max_y: 50.0,
            max_z: 100.0,
            cell_size: 100.0,
            cells_x: 2,
            cells_z: 2,
            site_count: 1,
            road_count: 1,
            road_station_count: 2,
            plot_count: 1,
            portal_count: 1,
            volume_count: 1,
            biome_cols: 2,
            biome_rows: 2,
            sea_level: 2.0,
            has_sea: 1,
        },
        sites: vec![WorldSiteRow {
            id: 1,
            name_offset: town_name.offset,
            name_len: town_name.len,
            kind: site_kind::SETTLEMENT,
            x: 10.0,
            y: 5.0,
            z: 20.0,
            radius: 25.0,
            score: 0.9,
        }],
        roads: vec![WorldRoadRow {
            id: 7,
            from_site: 1,
            to_site: NONE,
            station_first: 0,
            station_count: 2,
            width: 6.0,
            flags: road_flag::PAVED | road_flag::HAS_BRIDGE,
        }],
        road_stations: vec![
            WorldRoadStationRow {
                x: 10.0,
                y: 5.0,
                z: 20.0,
                distance: 0.0,
                crossing: crossing_kind::GROUND,
            },
            WorldRoadStationRow {
                x: 40.0,
                y: 5.0,
                z: 20.0,
                distance: 30.0,
                crossing: crossing_kind::BRIDGE,
            },
        ],
        plots: vec![WorldPlotRow {
            id: 3,
            site_id: 1,
            road_id: 7,
            building_entity_offset: bld_name.offset,
            building_entity_len: bld_name.len,
            x0: 0.0,
            z0: 0.0,
            x1: 10.0,
            z1: 0.0,
            x2: 10.0,
            z2: 10.0,
            x3: 0.0,
            z3: 10.0,
            height: 5.0,
            low: 4.8,
            high: 5.2,
            slope_deg: 1.5,
            flags: plot_flag::OCCUPIED | plot_flag::LEVELLED,
        }],
        portals: vec![WorldPortalRow {
            id: 11,
            owner_kind: portal_owner::PLOT_BUILDING,
            owner_id: 3,
            x: 5.0,
            y: 5.0,
            z: 0.0,
            dir_x: 0.0,
            dir_y: 0.0,
            dir_z: -1.0,
            width: 2.0,
            height: 2.5,
            flags: 0,
        }],
        volumes: vec![WorldVolumeRow {
            id: 2,
            name_offset: cave_name.offset,
            name_len: cave_name.len,
            kind: volume_kind::CAVE,
            min_x: -50.0,
            min_y: 2.0,
            min_z: -50.0,
            max_x: -30.0,
            max_y: 12.0,
            max_z: -30.0,
            flags: 0,
        }],
        biomes: vec![0, 1, 1, 2],
        biome_names: vec!["meadow".into(), "forest".into(), "alpine".into()],
        strings: pool.into_bytes(),
    };

    let stamp = 0x9988_7766u64;
    let bytes = og_blob::AlignedBytes::from_slice(&sem.to_blob(stamp));
    let blob = Blob::open(
        &bytes,
        "world/test.semantics.ogb",
        &og_blob::Expect {
            type_hash: WorldSemantics::type_hash(),
            stamp: Some(stamp),
        },
    )
    .expect("open WorldSemantics blob");
    let rt = CookedWorldSemantics::from_blob(&blob).expect("decode WorldSemantics");
    assert_eq!(rt.seed(), 0x1122_3344_5566_7788);

    let (site, dist) = rt.nearest_site(13.0, 24.0).expect("nearest_site");
    assert_eq!(rt.str_at(site.name_offset, site.name_len), "oakridge");
    assert!((dist - 5.0).abs() < 1e-4);

    let (road, st, rdist) = rt.nearest_road(40.0, 23.0).expect("nearest_road");
    assert_eq!(road.id, 7);
    assert_eq!(st.crossing, crossing_kind::BRIDGE);
    assert!((rdist - 3.0).abs() < 1e-4);

    assert_eq!(rt.plot_at(5.0, 5.0).map(|p| p.id), Some(3));
    assert!(rt.plot_at(50.0, 50.0).is_none());
    assert_eq!(
        rt.portals(Some(portal_owner::PLOT_BUILDING), Some(3)).len(),
        1
    );
    assert_eq!(rt.biome_at(-50.0, -50.0), Some((0, "meadow")));
    assert_eq!(rt.biome_at(50.0, 50.0), Some((2, "alpine")));

    let facts = rt.query_facts(
        "base/terrain/test",
        &WorldSemanticsParams {
            kind: Some(vec!["town".into(), "bridge".into(), "cave".into()]),
            near: None,
            limit: Some(10),
        },
    );
    assert_eq!(facts.features.len(), 3);
}
