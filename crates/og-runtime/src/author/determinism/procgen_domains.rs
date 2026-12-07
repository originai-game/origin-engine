//! Procedural generation determinism domains: `worldgen` (`og-worldgen` terrain,
//! `Step::Volumes` cave, and persisted `og.WorldSemantics`) and `shape`
//! (`og-shape` `ModelProgram`, smooth SDF blend, and `ConstraintGraph`).
//!
//! Avoids `HashMap`, platform `libm`, and target pointer-width assumptions so
//! Native and WASM targets produce bit-identical 64-bit FNV-1a digests.

use super::{put, put_f64};
use og_core::hash::StableHasher;
use og_core::math::DVec3;
use std::collections::BTreeMap;

/// Deterministic `og-worldgen` fixed-seed terrain + `Step::Volumes` cave +
/// persisted `og.WorldSemantics` round-trip digest.
pub fn worldgen_hash() -> u64 {
    use og_bundle::format::{
        CookedWorldSemantics, WorldPlotRow, WorldPortalRow, WorldRoadRow, WorldRoadStationRow,
        WorldSemanticsMeta, WorldSemanticsParams, WorldSiteRow, WorldVolumeRow, crossing_kind,
        manifest::split_u64, plot_flag, portal_owner, road_flag, site_kind,
    };
    use og_bundle::og_blob::{Blob, StringPool};
    use og_core::noise::{Fbm, NoiseKind};
    use og_worldgen::graph::NoStore;
    use og_worldgen::terrain::{Mask, NoiseSource, Recipe, Source, Step};
    use og_worldgen::volume::{Cave, Tunnel, Volume, Volumes};

    let mut h = StableHasher::new();

    let recipe = Recipe {
        columns: 25,
        rows: 25,
        size: [48.0, 48.0],
        seed: 42,
        sea: Some(2.5),
        source: Source::Noise(NoiseSource {
            height: [0.0, 18.0],
            octaves: 4,
            frequency: 2.0,
            lacunarity: 2.0,
            gain: 0.5,
            warp: 0.3,
            mask: Mask::Ridge(0.35),
        }),
        control: None,
        holes: None,
        steps: vec![
            Step::Terraces {
                base: 2.5,
                step: 4.0,
                blend: 0.6,
                run: 0.35,
            },
            Step::Volumes(Volumes {
                volumes: vec![
                    Volume::Cave(Cave {
                        min: [-10.0, 2.0, -10.0],
                        max: [10.0, 12.0, 10.0],
                        fbm: Fbm {
                            seed: 99,
                            kind: NoiseKind::Perlin,
                            octaves: 3,
                            frequency: 0.14,
                            lacunarity: 2.0,
                            gain: 0.5,
                        },
                        threshold: 0.18,
                        blend: 0.75,
                    }),
                    Volume::Tunnel(Tunnel {
                        points: vec![[-14.0, 8.0, 0.0], [14.0, 8.0, 0.0]],
                        radius: vec![3.0, 3.0],
                        spline: false,
                        blend: 0.5,
                    }),
                ],
                subdivide: 2,
                step: 1.5,
            }),
        ],
    };

    let generated = recipe
        .run(&mut NoStore, &mut |_, _| {})
        .expect("determinism worldgen recipe runs");
    h.write_u32(generated.heights.len() as u32);
    put(&mut h, &generated.heights);
    if let Some(holes) = &generated.holes {
        h.write_u32(holes.len() as u32);
        h.write(holes);
    }
    h.write_u32(generated.volumes.len() as u32);
    for mesh in &generated.volumes {
        h.write_u32(mesh.positions.len() as u32);
        for p in &mesh.positions {
            put_f64(&mut h, p);
        }
        h.write_u32(mesh.normals.len() as u32);
        for n in &mesh.normals {
            put(&mut h, n);
        }
        h.write_u32(mesh.indices.len() as u32);
        for &idx in &mesh.indices {
            h.write_u32(idx);
        }
    }

    // Persist and round-trip `og.WorldSemantics` derived from the generated terrain & volumes.
    let min_y = generated
        .heights
        .iter()
        .copied()
        .fold(f32::INFINITY, f32::min);
    let max_y = generated
        .heights
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let centre_h = generated.heights[generated.heights.len() / 2];

    let mut pool = StringPool::new();
    let town_ref = pool.push("haven_crossing");
    let camp_ref = pool.push("ridge_outpost");
    let mut volumes = Vec::with_capacity(generated.volume_envelopes.len());
    let mut portals = Vec::with_capacity(generated.volume_envelopes.len());
    for (idx, env) in generated.volume_envelopes.iter().enumerate() {
        let vref = pool.push(&format!("cave_vol_{idx}"));
        volumes.push(WorldVolumeRow {
            id: idx as u32,
            name_offset: vref.offset,
            name_len: vref.len,
            kind: env.kind,
            min_x: env.min[0] as f32,
            min_y: env.min[1] as f32,
            min_z: env.min[2] as f32,
            max_x: env.max[0] as f32,
            max_y: env.max[1] as f32,
            max_z: env.max[2] as f32,
            flags: 0,
        });
        portals.push(WorldPortalRow {
            id: idx as u32,
            owner_kind: portal_owner::CAVE_VOLUME,
            owner_id: idx as u32,
            x: 0.5 * (env.min[0] + env.max[0]) as f32,
            y: env.min[1] as f32,
            z: env.min[2] as f32,
            dir_x: 0.0,
            dir_y: 0.0,
            dir_z: -1.0,
            width: 3.0,
            height: 3.0,
            flags: 0,
        });
    }
    let (seed_lo, seed_hi) = split_u64(42);
    let sem = CookedWorldSemantics {
        meta: WorldSemanticsMeta {
            seed_lo,
            seed_hi,
            world_size_x: 48.0,
            world_size_z: 48.0,
            min_x: -24.0,
            min_y,
            min_z: -24.0,
            max_x: 24.0,
            max_y,
            max_z: 24.0,
            cell_size: 12.0,
            cells_x: 4,
            cells_z: 4,
            site_count: 2,
            road_count: 1,
            road_station_count: 3,
            plot_count: 1,
            portal_count: portals.len() as u32,
            volume_count: volumes.len() as u32,
            biome_cols: 4,
            biome_rows: 4,
            sea_level: 2.5,
            has_sea: 1,
        },
        sites: vec![
            WorldSiteRow {
                id: 0,
                name_offset: town_ref.offset,
                name_len: town_ref.len,
                kind: site_kind::SETTLEMENT,
                x: -12.0,
                y: centre_h,
                z: -8.0,
                radius: 8.0,
                score: 0.92,
            },
            WorldSiteRow {
                id: 1,
                name_offset: camp_ref.offset,
                name_len: camp_ref.len,
                kind: site_kind::OUTPOST,
                x: 12.0,
                y: centre_h,
                z: 10.0,
                radius: 5.0,
                score: 0.74,
            },
        ],
        roads: vec![WorldRoadRow {
            id: 0,
            from_site: 0,
            to_site: 1,
            station_first: 0,
            station_count: 3,
            width: 3.5,
            flags: road_flag::PAVED | road_flag::HAS_BRIDGE,
        }],
        road_stations: vec![
            WorldRoadStationRow {
                x: -12.0,
                y: centre_h,
                z: -8.0,
                distance: 0.0,
                crossing: crossing_kind::GROUND,
            },
            WorldRoadStationRow {
                x: 0.0,
                y: centre_h + 1.0,
                z: 1.0,
                distance: 15.0,
                crossing: crossing_kind::BRIDGE,
            },
            WorldRoadStationRow {
                x: 12.0,
                y: centre_h,
                z: 10.0,
                distance: 30.0,
                crossing: crossing_kind::GROUND,
            },
        ],
        plots: vec![WorldPlotRow {
            id: 0,
            site_id: 0,
            road_id: 0,
            building_entity_offset: 0,
            building_entity_len: 0,
            x0: -14.0,
            z0: -10.0,
            x1: -10.0,
            z1: -10.0,
            x2: -10.0,
            z2: -6.0,
            x3: -14.0,
            z3: -6.0,
            height: centre_h,
            low: centre_h - 0.2,
            high: centre_h + 0.2,
            slope_deg: 2.5,
            flags: plot_flag::LEVELLED,
        }],
        portals,
        volumes,
        biomes: vec![0, 0, 1, 1, 0, 1, 1, 2, 1, 1, 2, 2, 1, 2, 2, 2],
        biome_names: vec!["meadow".into(), "highland".into(), "scree".into()],
        strings: pool.into_bytes(),
    };
    let raw_blob = sem.to_blob(0x0000_0042);
    h.write_u32(raw_blob.len() as u32);
    h.write(&raw_blob);

    let parsed =
        Blob::parse(&raw_blob, "determinism.semantics").expect("parse WorldSemantics blob");
    let decoded = CookedWorldSemantics::from_blob(&parsed).expect("decode WorldSemantics");
    let facts = decoded.query_facts("determinism-world", &WorldSemanticsParams::default());
    h.write_u64(facts.seed);
    h.write_u32(facts.features.len() as u32);
    for feat in &facts.features {
        h.write_str(&feat.id);
        h.write_str(&feat.kind);
        h.write_str(&feat.name);
        put(&mut h, &feat.position);
        put(&mut h, &feat.bounds.min);
        put(&mut h, &feat.bounds.max);
    }
    h.finish()
}

/// Deterministic `og-shape` `ModelProgram` + smooth SDF blend + topological
/// `ConstraintGraph` vertex/index/placement digest.
pub fn shape_hash() -> u64 {
    use og_shape::model::{
        AnchorRef, ConstraintGraph, FaceKind, PartBounds3, PartId, PartState, SdfNode,
        SdfPrimitive, SpatialConstraint, extract_sdf_blend, program,
    };

    let mut h = StableHasher::new();

    // 1. ModelProgram replay + posed mesh vertex/index digest.
    let mut session = program::Session::new("determinism_cabinet");
    let body: serde_json::Value = serde_json::from_str(
        &session
            .apply(r#"{"op":"box","name":"body","width":120,"depth":80,"height":100}"#)
            .expect("box"),
    )
    .expect("json");
    session
        .apply(r#"{"op":"fillet","id":0,"radius":5,"edges":"side"}"#)
        .expect("fillet");
    let top: serde_json::Value = serde_json::from_str(
        &session
            .apply(r#"{"op":"face","id":0,"name":"+Z"}"#)
            .expect("face"),
    )
    .expect("json");
    let cap: serde_json::Value = serde_json::from_str(
        &session
            .apply(&format!(
                r#"{{"op":"cylinder","name":"cap","radius":22,"height":18,"on":{top}}}"#
            ))
            .expect("cylinder"),
    )
    .expect("json");
    session
        .apply(&format!(
            r#"{{"op":"joint","child":{cap},"parent":{body},"name":"hatch","on":{top},"axis":"+X","range":[0,1.2]}}"#
        ))
        .expect("joint");
    session
        .apply(r#"{"op":"pose","joint":"hatch","value":0.75}"#)
        .expect("pose");

    let recorded = session.program();
    let replayed = program::run(&recorded).expect("replay model program");
    let built = replayed.build().expect("build model");
    let scene = built.scene();
    h.write_u32(scene.parts.len() as u32);
    for part in &scene.parts {
        h.write_str(&part.name);
        h.write_u32(part.solid.positions.len() as u32);
        for p in &part.solid.positions {
            put_f64(&mut h, &[p.x, p.y, p.z]);
        }
        h.write_u32(part.solid.triangles.len() as u32);
        for tri in &part.solid.triangles {
            for &idx in tri {
                h.write_u32(idx);
            }
        }
    }

    // 2. Smooth SDF blend extraction (union + subtract).
    let torso = SdfNode::Primitive(SdfPrimitive::Box {
        center: DVec3::new(0.0, 0.0, 0.0),
        half_extents: DVec3::new(0.45, 0.35, 0.30),
        radius: 0.08,
    });
    let dome = SdfNode::Primitive(SdfPrimitive::Sphere {
        center: DVec3::new(0.0, 0.35, 0.0),
        radius: 0.32,
    });
    let bore = SdfNode::Primitive(SdfPrimitive::Capsule {
        a: DVec3::new(-0.2, 0.0, -0.5),
        b: DVec3::new(0.2, 0.0, 0.5),
        radius: 0.14,
    });
    let blended = SdfNode::smooth_subtract(SdfNode::smooth_union(torso, dome, 0.14), bore, 0.06);
    let bounds = PartBounds3::new(DVec3::new(-0.6, -0.5, -0.5), DVec3::new(0.6, 0.75, 0.5));
    let sdf_solid = extract_sdf_blend(&blended, bounds, 0.14).expect("extract sdf blend");
    h.write_u32(sdf_solid.positions.len() as u32);
    for p in &sdf_solid.positions {
        put_f64(&mut h, &[p.x, p.y, p.z]);
    }
    h.write_u32(sdf_solid.triangles.len() as u32);
    for tri in &sdf_solid.triangles {
        for &idx in tri {
            h.write_u32(idx);
        }
    }

    // 3. Declarative spatial ConstraintGraph (Snap + Attach + Ring).
    let mut parts = BTreeMap::new();
    let unit_box = PartBounds3::from_center_size(DVec3::ZERO, DVec3::new(1.0, 0.5, 1.0));
    let small_box = PartBounds3::from_center_size(DVec3::ZERO, DVec3::new(0.3, 0.4, 0.3));
    parts.insert(PartId::new("base"), PartState::new("base", unit_box));
    parts.insert(
        PartId::new("pedestal"),
        PartState::new("pedestal", small_box),
    );
    parts.insert(PartId::new("finial"), PartState::new("finial", small_box));
    for name in ["bolt_0", "bolt_1", "bolt_2", "bolt_3"] {
        parts.insert(PartId::new(name), PartState::new(name, small_box));
    }

    let mut graph = ConstraintGraph::new();
    graph.push(SpatialConstraint::Snap {
        target: PartId::new("pedestal"),
        target_anchor: AnchorRef::PartFace {
            part: PartId::new("pedestal"),
            face: FaceKind::NegY,
            u: 0.5,
            v: 0.5,
        },
        source_anchor: AnchorRef::PartFace {
            part: PartId::new("base"),
            face: FaceKind::PosY,
            u: 0.5,
            v: 0.5,
        },
        offset: DVec3::new(0.0, 0.02, 0.0),
    });
    graph.push(SpatialConstraint::Attach {
        child: PartId::new("finial"),
        parent: PartId::new("pedestal"),
        parent_anchor: AnchorRef::PartFace {
            part: PartId::new("pedestal"),
            face: FaceKind::PosY,
            u: 0.5,
            v: 0.5,
        },
        child_anchor: AnchorRef::PartFace {
            part: PartId::new("finial"),
            face: FaceKind::NegY,
            u: 0.5,
            v: 0.5,
        },
        offset: DVec3::ZERO,
    });
    graph.push(SpatialConstraint::Ring {
        parts: vec![
            PartId::new("bolt_0"),
            PartId::new("bolt_1"),
            PartId::new("bolt_2"),
            PartId::new("bolt_3"),
        ],
        center_anchor: AnchorRef::PartFace {
            part: PartId::new("base"),
            face: FaceKind::PosY,
            u: 0.5,
            v: 0.5,
        },
        radius: 0.35,
        start_angle: 0.25,
    });
    let order = graph.solve(&mut parts).expect("solve constraint graph");
    h.write_u32(order.len() as u32);
    for id in &order {
        h.write_str(id.as_str());
        let st = &parts[id];
        put_f64(
            &mut h,
            &[
                st.translation.x,
                st.translation.y,
                st.translation.z,
                st.rotation_y,
            ],
        );
    }

    h.finish()
}
