use og_api::wire;
use og_core::glam::Vec2;
use og_core::procgen::{self, BspDesc, Wfc, WfcTile};

pub fn og_procgen_poisson_disk(desc: Option<&[u8]>) -> Result<Vec<Vec2>, String> {
    let d: wire::PoissonDesc = wire::decode(desc, "desc")?;
    let pts = procgen::poisson_disk_in(
        d.seed,
        [d.width, d.height],
        d.radius,
        d.attempts.clamp(1, 256),
        d.max_points.min(1 << 20) as usize,
        d.wrap,
        &procgen::PoissonInput {
            region: d.region.iter().map(|p| p.to_array()).collect(),
            holes: d
                .holes
                .iter()
                .map(|r| r.iter().map(|p| p.to_array()).collect())
                .collect(),
            points: d.points.iter().map(|p| p.to_array()).collect(),
            columns: d.columns,
            rows: d.rows,
            density: d.density,
            radii: d.radii,
        },
    )
    .map_err(|e| e.reason().to_string())?;
    Ok(pts.into_iter().map(Vec2::from_array).collect::<Vec<_>>())
}

fn rect(r: &procgen::CellRect) -> wire::CellRect {
    wire::CellRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

pub fn og_procgen_bsp(desc: Option<&[u8]>) -> Result<wire::BspResult, String> {
    let d: wire::BspDesc = wire::decode(desc, "desc")?;
    let out = procgen::bsp_rooms(&BspDesc {
        seed: d.seed,
        width: d.width,
        height: d.height,
        min_room: d.min_room,
        max_room: d.max_room,
        depth: d.depth,
        padding: d.padding,
        corridor: d.corridor,
        mask: d.mask,
        rooms: d
            .rooms
            .iter()
            .map(|r| procgen::CellRect {
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
            })
            .collect(),
        loops: if d.loops.is_finite() {
            d.loops.clamp(0.0, 1.0)
        } else {
            0.0
        },
    })
    .map_err(|e| e.reason().to_string())?;
    Ok(wire::BspResult {
        rooms: out.rooms.iter().map(rect).collect(),
        corridors: out.corridors.iter().map(rect).collect(),
        edges: out.edges,
        cells: out.cells,
    })
}

pub fn og_procgen_wfc(desc: Option<&[u8]>) -> Result<wire::WfcResult, String> {
    let d: wire::WfcDesc = wire::decode(desc, "desc")?;
    let tiles = d
        .tiles
        .iter()
        .map(|t| WfcTile {
            weight: t.weight,
            sockets: [t.up, t.right, t.down, t.left],
            rotations: t.rotations,
        })
        .collect();
    let fixed = d
        .fixed
        .iter()
        .map(|c| (c.x, c.y, c.tile, c.quarter_turns))
        .collect();
    let out = procgen::wfc(&Wfc {
        seed: d.seed,
        width: d.width,
        height: d.height,
        tiles,
        fixed,
        allowed: d.allowed,
        wrap: d.wrap,
        attempts: d.attempts.clamp(1, 1000),
        chunk: d.chunk,
    })
    .map_err(|e| e.reason().to_string())?;
    Ok(wire::WfcResult {
        tiles: out.tiles,
        rotations: out.rotations.into_iter().map(|r| r as u8).collect(),
        attempt: out.attempt,
    })
}

pub fn og_procgen_caves(desc: Option<&[u8]>) -> Result<wire::CaveResult, String> {
    use og_worldgen::{Region, grid};
    let d: wire::CaveDesc = wire::decode(desc, "desc")?;
    if d.width == 0 || d.height == 0 || u64::from(d.width) * u64::from(d.height) > 1 << 24 {
        return Err(format!(
            "caves: the grid is {} x {}; it must have 1 to 16,777,216 cells",
            d.width, d.height
        ));
    }
    if !(d.fill.is_finite() && (0.0..=1.0).contains(&d.fill)) {
        return Err("caves: fill must be 0 to 1".into());
    }
    let region = Region {
        start: [i64::from(d.x), i64::from(d.y)],
        size: [d.width, d.height],
        halo: 0,
    };
    let cells = grid::caves(
        region,
        &grid::Caves {
            seed: d.seed,
            fill: d.fill,
            steps: d.steps.min(64),
            birth: d.birth,
            survive: d.survive,
        },
    );
    let (regions, sizes) = grid::regions(&cells, 0);
    Ok(wire::CaveResult {
        cells: cells.data,
        regions,
        sizes,
    })
}

pub fn og_procgen_room_graph(desc: Option<&[u8]>) -> Result<wire::RoomGraphResult, String> {
    use og_worldgen::grid;
    let d: wire::RoomGraphDesc = wire::decode(desc, "desc")?;
    let out = grid::room_graph(&grid::RoomGraph {
        seed: d.seed,
        width: d.width,
        height: d.height,
        prefabs: d
            .prefabs
            .into_iter()
            .map(|p| grid::RoomPrefab {
                width: p.width,
                height: p.height,
                cells: p.cells,
                weight: p.weight,
            })
            .collect(),
        nodes: d.nodes.into_iter().map(|n| n.prefabs).collect(),
        edges: d
            .edges
            .iter()
            .map(|e| grid::RoomEdge {
                a: e.a,
                b: e.b,
                lock: e.lock,
            })
            .collect(),
        keys: d.keys.iter().map(|k| (k.key, k.room)).collect(),
        start: d.start,
        gap: [d.gap_min, d.gap_max],
        padding: d.padding,
        attempts: d.attempts.clamp(1, 1000),
    })
    .map_err(|e| e.reason().to_string())?;
    Ok(wire::RoomGraphResult {
        rooms: out
            .rooms
            .iter()
            .map(|r| wire::PlacedRoom {
                prefab: r.prefab,
                x: r.x,
                y: r.y,
                width: r.width,
                height: r.height,
            })
            .collect(),
        cells: out.cells,
        doors: out
            .doors
            .iter()
            .map(|r| wire::RoomDoor {
                edge: r.edge,
                x: r.x,
                y: r.y,
                lock: r.lock,
            })
            .collect(),
        order: out.order,
        solvable: out.solvable,
        attempt: out.attempt,
    })
}

pub fn og_procgen_wfc_overlap(desc: Option<&[u8]>) -> Result<wire::WfcOverlapResult, String> {
    use og_worldgen::grid;
    let d: wire::WfcOverlapDesc = wire::decode(desc, "desc")?;
    let out = grid::overlap(&grid::Overlap {
        seed: d.seed,
        sample: d.sample,
        sample_width: d.sample_width,
        sample_height: d.sample_height,
        n: d.n,
        symmetry: d.symmetry,
        periodic_sample: d.periodic_sample,
        width: d.width,
        height: d.height,
        wrap: d.wrap,
        fixed: d.fixed.iter().map(|c| (c.x, c.y, c.value)).collect(),
        attempts: d.attempts.clamp(1, 1000),
        chunk: d.chunk,
    })
    .map_err(|e| e.reason().to_string())?;
    Ok(wire::WfcOverlapResult {
        values: out.values,
        patterns: out.patterns,
        attempt: out.attempt,
    })
}
