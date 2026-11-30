//! `og.procgen`: deterministic procedural generation over the wire (noise,
//! gradients, curl, Worley, Poisson-disk, BSP dungeons, cellular caves,
//! room graphs, AC-4 WFC (simple tiled and overlapping, chunked), eroded
//! heightmaps, procedural plants, and Voronoi mesh fracture). Each call is a
//! pure function of its desc (including its seed), so it needs no world.

use og_api::wire;
use og_core::glam::{DVec3, Vec2, Vec3};
use og_core::noise::{self, Fbm, NoiseKind};
use og_core::procgen::{self, BspDesc, Wfc, WfcTile};
use og_core::rng::Rng;

#[cfg(feature = "offline")]
#[rustfmt::skip]
#[path = "generated/dispatch.rs"]
mod dispatch;
#[cfg(feature = "offline")]
pub use dispatch::{FUNCTIONS, MODULE_SOURCE, invoke};

/// An FbmDesc off the wire, refused outside the ranges its IDL states
/// instead of clamped or answered with NaN.
fn fbm_desc(desc: &[u8], name: &str) -> Result<wire::FbmDesc, String> {
    let d: wire::FbmDesc = wire::decode(Some(desc), name)?;
    check_fbm(&d, name)?;
    Ok(d)
}

fn check_fbm(d: &wire::FbmDesc, name: &str) -> Result<(), String> {
    let range = |field: &str, ok: bool, value: String, want: &str| {
        if ok {
            Ok(())
        } else {
            Err(format!("{name}.{field} is {value}: {want}"))
        }
    };
    let at_least = |v: f32, min: f32| v.is_finite() && v >= min;
    range(
        "octaves",
        (1..=16).contains(&d.octaves),
        d.octaves.to_string(),
        "1 to 16",
    )?;
    range(
        "frequency",
        at_least(d.frequency, 0.0),
        d.frequency.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "lacunarity",
        at_least(d.lacunarity, 1.0),
        d.lacunarity.to_string(),
        "a finite number, at least 1",
    )?;
    range(
        "gain",
        (0.0..=1.0).contains(&d.gain),
        d.gain.to_string(),
        "0 to 1",
    )?;
    range(
        "warp",
        at_least(d.warp, 0.0),
        d.warp.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "warpFrequency",
        at_least(d.warp_frequency, 0.0),
        d.warp_frequency.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "warpOctaves",
        (1..=8).contains(&d.warp_octaves),
        d.warp_octaves.to_string(),
        "1 to 8",
    )
}

fn noise_kind(k: wire::NoiseKind) -> NoiseKind {
    match k {
        wire::NoiseKind::Perlin => NoiseKind::Perlin,
        wire::NoiseKind::Simplex => NoiseKind::Simplex,
        wire::NoiseKind::Worley => NoiseKind::Worley,
        wire::NoiseKind::WorleyEdge => NoiseKind::WorleyEdge,
        wire::NoiseKind::Ridged => NoiseKind::Ridged,
        wire::NoiseKind::Billow => NoiseKind::Billow,
    }
}

/// A checked FbmDesc as og-core's generator.
fn fbm(d: &wire::FbmDesc) -> Fbm {
    Fbm {
        seed: d.seed,
        kind: noise_kind(d.kind),
        octaves: d.octaves,
        frequency: d.frequency,
        lacunarity: d.lacunarity,
        gain: d.gain,
    }
}

/// Evaluates `FbmDesc` with its domain warp (og-core's `Fbm::at_warped`).
fn eval_fbm(d: &wire::FbmDesc, x: f32, y: f32, z: f32) -> f32 {
    fbm(d).at_warped(
        x,
        y,
        z,
        !d.three_d,
        d.warp,
        d.warp_frequency,
        d.warp_octaves,
    )
}

pub fn og_procgen_noise(desc: &[u8], x: f64, y: f64, z: f64) -> Result<f32, String> {
    let d = fbm_desc(desc, "desc")?;
    Ok(eval_fbm(&d, x as f32, y as f32, z as f32))
}

/// Finite-difference step scaled to the noise's highest spatial frequency.
fn grad_step(d: &wire::FbmDesc) -> f32 {
    let mut freq = d.frequency.abs().max(1e-4);
    let lac = d.lacunarity.abs().max(1.0);
    for _ in 1..d.octaves {
        freq *= lac;
    }
    (1e-3 / freq).clamp(1e-5, 1e-2)
}

/// Value and gradient of `eval_fbm`, using analytic Perlin derivatives when
/// unwarped Perlin and central differences otherwise so `kind` and `warp*`
/// are never silently dropped.
fn eval_fbm_grad(d: &wire::FbmDesc, x: f32, y: f32, z: f32) -> [f32; 4] {
    let warped = d.warp > 0.0;
    if !warped && matches!(d.kind, wire::NoiseKind::Perlin) {
        let noise_gen = fbm(d);
        if d.three_d {
            return noise_gen.deriv3(x, y, z);
        }
        let g = noise_gen.deriv2(x, y);
        return [g[0], g[1], g[2], 0.0];
    }
    let h = grad_step(d);
    let inv = 0.5 / h;
    let v = eval_fbm(d, x, y, z);
    let dx = (eval_fbm(d, x + h, y, z) - eval_fbm(d, x - h, y, z)) * inv;
    let dy = (eval_fbm(d, x, y + h, z) - eval_fbm(d, x, y - h, z)) * inv;
    let dz = if d.three_d {
        (eval_fbm(d, x, y, z + h) - eval_fbm(d, x, y, z - h)) * inv
    } else {
        0.0
    };
    [v, dx, dy, dz]
}

pub fn og_procgen_noise_grad(
    desc: &[u8],
    x: f64,
    y: f64,
    z: f64,
) -> Result<wire::NoiseGrad, String> {
    let d = fbm_desc(desc, "desc")?;
    let g = eval_fbm_grad(&d, x as f32, y as f32, z as f32);
    Ok(wire::NoiseGrad {
        value: g[0],
        dx: g[1],
        dy: g[2],
        dz: g[3],
    })
}

pub fn og_procgen_curl_noise(desc: &[u8], x: f64, y: f64, z: f64) -> Result<Vec3, String> {
    let d = fbm_desc(desc, "desc")?;
    let (x, y, z) = (x as f32, y as f32, z as f32);
    if !d.three_d {
        let g = eval_fbm_grad(&d, x, y, z);
        return Ok(Vec3::new(g[2], -g[1], 0.0));
    }
    let a = eval_fbm_grad(&d, x, y, z);
    let b = eval_fbm_grad(
        &wire::FbmDesc {
            seed: d.seed.wrapping_add(0x9e37_79b9),
            ..d
        },
        x,
        y,
        z,
    );
    let c = eval_fbm_grad(
        &wire::FbmDesc {
            seed: d.seed.wrapping_add(0x3c6e_f372),
            ..d
        },
        x,
        y,
        z,
    );
    Ok(Vec3::new(c[2] - b[3], a[3] - c[1], b[1] - a[2]))
}

pub fn og_procgen_worley(
    seed: u32,
    x: f64,
    y: f64,
    z: f64,
    three_d: bool,
    sites: Option<&[u8]>,
) -> Result<Vec2, String> {
    if let Some(sites) = sites {
        let sites: Vec<Vec3> = wire::decode(Some(sites), "sites")?;
        let sites: Vec<_> = sites.iter().map(|p| p.to_array()).collect();
        return noise::worley_sites([x as f32, y as f32, z as f32], &sites, !three_d)
            .map(|s| Vec2::new(s.f1, s.f2))
            .ok_or_else(|| {
                "sites needs at least two points, and the point and sites must be finite"
                    .to_string()
            });
    }
    let s = if three_d {
        noise::worley3(seed, x as f32, y as f32, z as f32)
    } else {
        noise::worley2(seed, x as f32, y as f32)
    };
    Ok(Vec2::new(s.f1, s.f2))
}

pub fn og_procgen_noise_grid(desc: Option<&[u8]>) -> Result<Vec<f32>, String> {
    let d: wire::NoiseGridDesc = wire::decode(desc, "desc")?;
    let (w, h) = (d.width, d.height);
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
        return Err(format!(
            "desc.width x desc.height is {w} x {h}: each must be 1 to 4096"
        ));
    }
    check_fbm(&d.noise, "desc.noise")?;
    if !(d.step.is_finite()
        && d.step >= 0.0
        && d.x.is_finite()
        && d.y.is_finite()
        && d.z.is_finite())
    {
        return Err(
            "desc.x, desc.y and desc.z must be finite and desc.step finite and at least 0".into(),
        );
    }
    let n = &d.noise;
    Ok(fbm(n).grid_warped(
        w,
        h,
        d.x,
        d.y,
        d.step,
        d.z,
        !n.three_d,
        n.warp,
        n.warp_frequency,
        n.warp_octaves,
    ))
}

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

/// A TerrainDesc as og-worldgen's recipe, with the sample arrays given
/// beside it: `heights` is the source when the desc has no noise, and
/// `preserve` the preserve stages' weights. `og cook` builds `file.terrain`
/// through this too, so both hosts run one shape. The recipe is checked.
pub fn terrain_recipe(
    d: &wire::TerrainDesc,
    heights: Option<Vec<f32>>,
    preserve: Option<Vec<f32>>,
) -> Result<og_worldgen::terrain::Recipe, String> {
    use og_worldgen::terrain::{Channel, Mask, NoiseSource, Recipe, Source, Step, Water};
    let source = match (&d.noise, heights) {
        (Some(n), None) => Source::Noise(NoiseSource {
            height: [n.min_height, n.max_height],
            octaves: n.octaves,
            frequency: n.frequency,
            lacunarity: n.lacunarity,
            gain: n.gain,
            warp: n.warp,
            mask: match &n.mask {
                None => Mask::None,
                Some(wire::TerrainMask::Island(m)) => Mask::Island(m.falloff),
                Some(wire::TerrainMask::Ridge(m)) => Mask::Ridge(m.strength),
            },
        }),
        (None, Some(h)) => Source::Heights(h.into()),
        (Some(_), Some(_)) => {
            return Err("desc.noise and heights are both sources; give one".into());
        }
        (None, None) => return Err("give desc.noise or the heights it starts from".into()),
    };
    let weights: std::sync::Arc<[f32]> = preserve.unwrap_or_default().into();
    if !weights.is_empty()
        && !d
            .stages
            .iter()
            .any(|s| matches!(s, wire::TerrainStage::Preserve(_)))
    {
        return Err("preserve weights are given but no stage is a preserve stage".into());
    }
    let steps = d
        .stages
        .iter()
        .map(|s| match s {
            wire::TerrainStage::Erosion(e) => Step::Erosion(fluvial(e)),
            wire::TerrainStage::Thermal(t) => Step::Thermal(thermal(t)),
            wire::TerrainStage::Terraces(t) => Step::Terraces {
                base: t.base,
                step: t.step,
                blend: t.blend,
                run: t.run,
            },
            wire::TerrainStage::Shore(s) => Step::Shore { width: s.width },
            wire::TerrainStage::Water(w) => Step::Water(Water {
                source: w.source,
                width: w.width,
                max_width: w.max_width,
                depth: w.depth,
                max_depth: w.max_depth,
                bank: w.bank,
                freeboard: w.freeboard,
                roughness: w.roughness,
                min_length: w.min_length,
                lake_depth: w.lake_depth,
                lake_area: w.lake_area,
            }),
            wire::TerrainStage::Clamp(c) => Step::Clamp([c.min_height, c.max_height]),
            wire::TerrainStage::Cliffs(c) => Step::Cliffs(og_worldgen::cliffs::Cliffs {
                slope: c.slope,
                height: c.height,
                step: c.step,
                relief: c.relief,
                bed: c.bed,
                hard: c.hard,
                joint: c.joint,
                batter: c.batter,
                talus: c.talus,
                layer: c.layer,
                apron: c.apron,
                seed: d.seed,
            }),
            wire::TerrainStage::Channels(c) => Step::Channels(
                c.lines
                    .iter()
                    .map(|l| Channel {
                        points: l.points.iter().map(|p| [p.x, p.y, p.z]).collect(),
                        width: l.width,
                        depth: l.depth,
                        river: l.river,
                    })
                    .collect(),
            ),
            wire::TerrainStage::Preserve(p) => Step::Preserve {
                weights: weights.clone(),
                border: p.border,
            },
            wire::TerrainStage::Roads(r) => Step::Roads(og_worldgen::road::Roads {
                sites: r.sites.as_ref().map(|t| {
                    let band = |b: &wire::SiteBand| og_worldgen::place::Band {
                        min: b.min,
                        max: b.max,
                        fade: b.fade,
                    };
                    og_worldgen::settle::Sites {
                        count: t.count,
                        spacing: t.spacing,
                        least: t.least,
                        slope: band(&t.slope),
                        flatness: t.flatness,
                        height: band(&t.height),
                        water: band(&t.water),
                    }
                }),
                points: r
                    .points
                    .iter()
                    .map(|p| [f64::from(p.x), f64::from(p.y)])
                    .collect(),
                paths: r
                    .paths
                    .iter()
                    .map(|p| p.iter().map(|q| [f64::from(q.x), f64::from(q.y)]).collect())
                    .collect(),
                network: og_worldgen::road::Network {
                    cost: og_worldgen::road::Cost {
                        step: r.cost.step,
                        reach: r.cost.reach,
                        grade: r.cost.grade,
                        slope: r.cost.climb_cost,
                        turn: r.cost.turn_cost,
                        hairpin: r.cost.hairpin_cost,
                        reuse: r.cost.reuse,
                        ford: r.cost.ford_cost,
                        bridge: r.cost.bridge,
                        bridge_cost: r.cost.bridge_cost,
                    },
                    loops: r.loops,
                    simplify: r.simplify,
                },
                ford_at: r.ford,
                deep_at: r.deep,
                // The recipe's sea level.
                sea: None,
                section: corridor_section(&r.section),
                smooth: r.smooth,
                camber: r.camber,
            }),
            wire::TerrainStage::Plots(p) => Step::Plots {
                plots: og_worldgen::settle::Plots {
                    seed: p.seed,
                    radius: p.radius,
                    width: [p.min_width, p.max_width],
                    depth: [p.min_depth, p.max_depth],
                    setback: p.setback,
                    gap: p.gap,
                    slope: p.slope,
                    level: p.level,
                    bank: p.bank,
                },
                layer: p.layer,
            },
            wire::TerrainStage::Edit(e) => Step::Edit(edit_layer(e)),
            wire::TerrainStage::Materials(m) => Step::Materials(materials(m)),
        })
        .collect();
    let recipe = Recipe {
        columns: d.columns,
        rows: d.rows,
        size: [d.size.x, d.size.y],
        seed: d.seed,
        sea: d.sea,
        source,
        control: None,
        holes: None,
        steps,
    };
    recipe.check()?;
    Ok(recipe)
}

fn fluvial(e: &wire::FluvialErosionDesc) -> og_worldgen::simulate::Fluvial {
    og_worldgen::simulate::Fluvial {
        steps: e.steps,
        erosion: e.erosion,
        deposition: e.deposition,
        uplift: e.uplift,
        diffusion: e.diffusion,
        // The recipe's sea level.
        sea: None,
    }
}

fn thermal(t: &wire::ThermalErosionDesc) -> og_worldgen::simulate::Thermal {
    og_worldgen::simulate::Thermal {
        talus: t.talus,
        iterations: t.iterations,
        rate: t.rate,
        strata: og_worldgen::simulate::Strata {
            thickness: t.strata.thickness,
            hard: t.strata.hard,
            dip: t.strata.dip,
            azimuth: t.strata.azimuth,
            cliff: t.strata.cliff,
        },
    }
}

fn materials(m: &wire::MaterialsDesc) -> og_worldgen::terrain::Materials {
    use og_worldgen::terrain::{Band, Breakup, Input, MaterialRule, Materials, Moisture};
    Materials {
        moisture: Moisture {
            flow: m.moisture.flow,
            scale: m.moisture.scale,
            noise: m.moisture.noise,
            frequency: m.moisture.frequency,
            lacunarity: m.moisture.lacunarity,
            gain: m.moisture.gain,
        },
        convexity: m.convexity,
        exposure: [m.exposure.x, m.exposure.y, m.exposure.z],
        breakup: Breakup {
            wavelength: m.breakup.wavelength,
            octaves: m.breakup.octaves,
        },
        rules: m
            .rules
            .iter()
            .map(|r| MaterialRule {
                layer: r.layer,
                weight: r.weight,
                bands: r
                    .bands
                    .iter()
                    .map(|b| Band {
                        input: match b.input {
                            wire::MaterialInput::Height => Input::Height,
                            wire::MaterialInput::Slope => Input::Slope,
                            wire::MaterialInput::Convexity => Input::Convexity,
                            wire::MaterialInput::Wetness => Input::Wetness,
                            wire::MaterialInput::Moisture => Input::Moisture,
                            wire::MaterialInput::Flow => Input::Flow,
                            wire::MaterialInput::Exposure => Input::Exposure,
                            wire::MaterialInput::Noise => Input::Noise,
                            wire::MaterialInput::Water => Input::Water,
                            wire::MaterialInput::Talus => Input::Talus,
                        },
                        range: [b.min, b.max],
                        fade: b.fade,
                        breakup: b.breakup,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The tiled world of a desc with `detail`, over its macro level
/// (`terrain_recipe`'s); `None` without detail.
pub fn terrain_tiled(
    d: &wire::TerrainDesc,
    macro_level: og_worldgen::terrain::Recipe,
) -> Result<Option<og_worldgen::terrain::Tiled>, String> {
    use og_worldgen::terrain::{Detail, DetailBreakup, DetailNoise, DetailStep, Tiled};
    let Some(t) = &d.detail else {
        return Ok(None);
    };
    let noise = t.noise.as_ref().map(|n| DetailNoise {
        fbm: Fbm {
            // Its own stream of the terrain's seed.
            seed: d.seed ^ 0x6465_7461,
            kind: noise_kind(n.kind),
            octaves: n.octaves,
            frequency: 1.0 / n.wavelength.max(1e-6),
            lacunarity: n.lacunarity,
            gain: n.gain,
        },
        amplitude: n.amplitude,
        warp: n.warp,
        altitude: [n.fade_bottom, n.fade_top],
        floor: n.floor,
    });
    let steps = t
        .stages
        .iter()
        .map(|s| match s {
            wire::TerrainDetailStage::Erosion(e) => DetailStep::Erosion(fluvial(e)),
            wire::TerrainDetailStage::Thermal(t) => DetailStep::Thermal(thermal(t)),
            wire::TerrainDetailStage::Terraces(t) => DetailStep::Terraces {
                base: t.base,
                step: t.step,
                blend: t.blend,
                run: t.run,
            },
            wire::TerrainDetailStage::Shore(s) => DetailStep::Shore { width: s.width },
            wire::TerrainDetailStage::Clamp(c) => DetailStep::Clamp([c.min_height, c.max_height]),
            wire::TerrainDetailStage::Materials(m) => DetailStep::Materials(materials(m)),
        })
        .collect();
    let tiled = Tiled {
        macro_level,
        detail: Detail {
            tiles: [t.tiles_x, t.tiles_z],
            samples: t.samples,
            noise,
            steps,
            breakup: t.breakup.as_ref().map(|b| DetailBreakup {
                fbm: Fbm {
                    // Its own stream of the terrain's seed.
                    seed: d.seed ^ 0x6272_6b75,
                    kind: noise_kind(b.kind),
                    octaves: b.octaves,
                    frequency: 1.0 / b.wavelength.max(1e-6),
                    lacunarity: b.lacunarity,
                    gain: b.gain,
                },
                amplitude: b.amplitude,
                soil: b.soil,
                slope: [b.slope_min, b.slope_max],
                scour: b.scour,
            }),
        },
    };
    tiled.check()?;
    Ok(Some(tiled))
}

fn heightmap_result(
    d: &wire::TerrainDesc,
    columns: u32,
    rows: u32,
    out: og_worldgen::terrain::Generated,
) -> Result<wire::HeightmapResult, String> {
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for &h in &out.heights {
        if !h.is_finite() {
            return Err("terrain processing produced non-finite heights; reduce the input magnitude or stage parameters".into());
        }
        lo = lo.min(h);
        hi = hi.max(h);
    }
    let settlement = settlement(d, &out);
    Ok(wire::HeightmapResult {
        columns,
        rows,
        min_height: lo,
        max_height: hi,
        river_length: out.river_length,
        heights: out.heights,
        control: out.control,
        settlement,
        holes: out.holes,
    })
}

pub fn og_procgen_terrain_tile(
    desc: &[u8],
    x: u32,
    z: u32,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<wire::HeightmapResult, String> {
    use og_worldgen::graph::NoStore;
    let d: wire::TerrainDesc = wire::decode(Some(desc), "desc")?;
    let heights: Option<Vec<f32>> = wire::decode(heights, "heights")?;
    let preserve: Option<Vec<f32>> = wire::decode(preserve, "preserve")?;
    let recipe = terrain_recipe(&d, heights, preserve)?;
    let tiled = terrain_tiled(&d, recipe)?
        .ok_or("desc.detail: og.procgen.terrainTile makes a tile of a tiled terrain")?;
    let m = tiled.run_macro(&mut NoStore)?;
    let t = tiled.tile(&m, [x, z], &mut NoStore)?;
    let side = t.region.size[0];
    let (sites, plots) = tiled.owned(&m, [x, z]);
    let out = og_worldgen::terrain::Generated {
        heights: t.heights,
        control: t.control,
        river_length: m.river_length,
        water: m.water,
        roads: m.roads,
        sites,
        plots,
        cliffs: Vec::new(),
        holes: None,
        shore: None,
        scree: None,
        aprons: None,
    };
    heightmap_result(&d, side, side, out)
}

/// An EditShape as og-worldgen's, its points moved by `offset` metres (the
/// authored frame's origin in the frame the kernel runs in).
pub fn edit_shape(s: &wire::EditShape, offset: [f64; 2]) -> og_worldgen::edit::Shape {
    use og_worldgen::edit::Shape;
    let p = |v: &Vec2| [f64::from(v.x) + offset[0], f64::from(v.y) + offset[1]];
    match s.kind {
        wire::EditShapeKind::Circle => Shape::Circle {
            centre: p(&s.centre),
            radius: f64::from(s.radius),
        },
        wire::EditShapeKind::Polygon => Shape::Polygon {
            points: s.points.iter().map(p).collect(),
        },
        wire::EditShapeKind::Path => Shape::Path {
            points: s.points.iter().map(p).collect(),
            width: f64::from(s.width),
        },
    }
}

/// A TerrainEditDesc as og-worldgen's edit layer (checked by the recipe).
pub fn edit_layer(d: &wire::TerrainEditDesc) -> og_worldgen::edit::EditLayer {
    use og_worldgen::edit::{Area, Blend, EditLayer, Mask, Op, Side, Stamp};
    use og_worldgen::place::Band;
    let area = |s: &wire::EditShape, falloff: f32| Area {
        shape: edit_shape(s, [0.0, 0.0]),
        falloff: f64::from(falloff),
    };
    let mask = match &d.mask {
        None => Mask::default(),
        Some(m) => Mask {
            areas: m.areas.iter().map(|s| area(s, m.falloff)).collect(),
            invert: m.invert,
            height: Band {
                min: m.min_height,
                max: m.max_height,
                fade: m.height_fade,
            },
            slope: Band {
                min: m.min_slope,
                max: m.max_slope,
                fade: m.slope_fade,
            },
        },
    };
    let ops = d
        .edits
        .iter()
        .map(|e| match e {
            wire::TerrainEditOp::Raise(r) => Op::Raise {
                area: area(&r.area, r.falloff),
                amount: r.amount,
            },
            wire::TerrainEditOp::Flatten(f) => Op::Flatten {
                area: area(&f.area, f.falloff),
                height: f.height,
                strength: f.strength,
                side: match f.side {
                    wire::EditFlattenSide::Both => Side::Both,
                    wire::EditFlattenSide::Up => Side::Up,
                    wire::EditFlattenSide::Down => Side::Down,
                },
            },
            wire::TerrainEditOp::Smooth(s) => Op::Smooth {
                area: area(&s.area, s.falloff),
                radius: s.radius,
                strength: s.strength,
            },
            wire::TerrainEditOp::Stamp(s) => Op::Stamp(Stamp {
                centre: [f64::from(s.centre.x), f64::from(s.centre.y)],
                size: [f64::from(s.size.x), f64::from(s.size.y)],
                rotation: s.rotation,
                columns: s.columns,
                rows: s.rows,
                heights: s.heights.clone().into(),
                height: s.height,
                scale: s.scale,
                blend: match s.blend {
                    wire::EditStampBlend::Add => Blend::Add,
                    wire::EditStampBlend::Raise => Blend::Raise,
                    wire::EditStampBlend::Lower => Blend::Lower,
                    wire::EditStampBlend::Replace => Blend::Replace,
                },
                falloff: f64::from(s.falloff),
                strength: s.strength,
            }),
            wire::TerrainEditOp::Paint(p) => Op::Paint {
                area: area(&p.area, p.falloff),
                layer: p.layer,
                strength: p.strength,
            },
            wire::TerrainEditOp::Hole(c) => Op::Hole {
                area: area(&c.area, c.falloff),
            },
            wire::TerrainEditOp::Fill(c) => Op::Fill {
                area: area(&c.area, c.falloff),
            },
        })
        .collect();
    EditLayer { mask, ops }
}

/// PlaceEdits as og-worldgen's, positions moved by `offset` metres (the
/// authored frame's origin in the lattice's world frame).
pub fn place_edits(
    edits: &[wire::PlaceEdit],
    offset: [f64; 2],
) -> Result<Vec<og_worldgen::place::Edit>, String> {
    use og_worldgen::place::{Edit, Pin};
    let kinds = |k: &[u32], i: usize| {
        k.iter()
            .map(|&k| u16::try_from(k).map_err(|_| format!("edits[{i}]: kind {k} is past 65535")))
            .collect::<Result<Vec<u16>, String>>()
    };
    edits
        .iter()
        .enumerate()
        .map(|(i, e)| {
            Ok(match e {
                wire::PlaceEdit::Exclude(a) => Edit::Exclude {
                    area: edit_shape(&a.area, offset),
                    kinds: kinds(&a.kinds, i)?,
                },
                wire::PlaceEdit::Include(a) => Edit::Include {
                    area: edit_shape(&a.area, offset),
                    kinds: kinds(&a.kinds, i)?,
                },
                wire::PlaceEdit::Pin(p) => Edit::Pin {
                    pins: p
                        .pins
                        .iter()
                        .map(|q| {
                            Ok(Pin {
                                at: [
                                    f64::from(q.position.x) + offset[0],
                                    f64::from(q.position.y),
                                    f64::from(q.position.z) + offset[1],
                                ],
                                quaternion: q.quaternion.to_array(),
                                scale: q.scale,
                                kind: u16::try_from(q.kind).map_err(|_| {
                                    format!("edits[{i}]: kind {} is past 65535", q.kind)
                                })?,
                                tags: q.tags,
                            })
                        })
                        .collect::<Result<_, String>>()?,
                    area: p.area.as_ref().map(|a| edit_shape(a, offset)),
                    clear: f64::from(p.clear),
                    kinds: kinds(&p.kinds, i)?,
                },
            })
        })
        .collect()
}

pub fn og_procgen_heightmap(
    desc: Option<&[u8]>,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<wire::HeightmapResult, String> {
    let d: wire::TerrainDesc = wire::decode(desc, "desc")?;
    let heights: Option<Vec<f32>> = wire::decode(heights, "heights")?;
    let preserve: Option<Vec<f32>> = wire::decode(preserve, "preserve")?;
    let recipe = terrain_recipe(&d, heights, preserve)?;
    let store = &mut og_worldgen::graph::NoStore;
    let (out, columns, rows) = match terrain_tiled(&d, recipe.clone())? {
        Some(t) => (t.run(store, &mut |_, _| {})?, t.columns(), t.rows()),
        None => (recipe.run(store, &mut |_, _| {})?, d.columns, d.rows),
    };
    heightmap_result(&d, columns, rows, out)
}

pub fn og_procgen_terrain_volume(desc: Option<&[u8]>) -> Result<wire::TerrainVolumeResult, String> {
    use og_worldgen::volume::{self, Arch, Cave, Tunnel, Volume};
    use og_worldgen::{Field, Lattice, Region};
    let d: wire::TerrainVolumeDesc = wire::decode(desc, "desc")?;
    if d.columns < 2 || d.rows < 2 || d.columns > 4097 || d.rows > 4097 {
        return Err(format!(
            "columns x rows is {} x {}: each must be 2 to 4097",
            d.columns, d.rows
        ));
    }
    if !(d.size.x.is_finite() && d.size.x > 0.0 && d.size.y.is_finite() && d.size.y > 0.0) {
        return Err("desc.size components must be finite and > 0".into());
    }
    if d.heights.len() as u64 != u64::from(d.columns) * u64::from(d.rows)
        || d.heights.iter().any(|h| !h.is_finite())
    {
        return Err("desc.heights must contain columns × rows finite metre samples".into());
    }
    if !(d.step.is_finite() && (0.01..=100.0).contains(&d.step)) {
        return Err("desc.step must be 0.01 to 100 metres".into());
    }
    // The terrain's samples on a lattice whose index 0 is its -x, -z
    // corner: terrain-local metres are lattice metres minus half the size.
    let lattice = Lattice {
        spacing: [
            f64::from(d.size.x) / f64::from(d.columns - 1),
            f64::from(d.size.y) / f64::from(d.rows - 1),
        ],
    };
    let half = [f64::from(d.size.x) * 0.5, f64::from(d.size.y) * 0.5];
    let to_lattice = |p: &og_core::glam::Vec3| {
        [
            f64::from(p.x) + half[0],
            f64::from(p.y),
            f64::from(p.z) + half[1],
        ]
    };
    let region = Region {
        start: [0, 0],
        size: [d.columns, d.rows],
        halo: 0,
    };
    let heights = Field {
        region,
        data: d.heights,
    };
    let mut volumes = Vec::with_capacity(d.volumes.len());
    for (i, v) in d.volumes.iter().enumerate() {
        let finite = v.points.iter().all(|p| p.is_finite())
            && v.radius.iter().all(|r| r.is_finite())
            && v.min.is_finite()
            && v.max.is_finite()
            && v.height.is_finite()
            && v.threshold.is_finite()
            && v.blend.is_finite()
            && v.blend >= 0.0;
        if !finite {
            return Err(format!(
                "desc.volumes[{i}] has a non-finite or negative value"
            ));
        }
        if v.radius.iter().any(|r| *r <= 0.0) {
            return Err(format!("desc.volumes[{i}].radius must be above 0"));
        }
        volumes.push(match v.kind {
            wire::TerrainVolumeKind::Tunnel => {
                if v.points.is_empty() || v.radius.is_empty() {
                    return Err(format!(
                        "desc.volumes[{i}]: a tunnel needs at least one point and one radius"
                    ));
                }
                Volume::Tunnel(Tunnel {
                    points: v.points.iter().map(to_lattice).collect(),
                    radius: v.radius.clone(),
                    spline: v.spline,
                    blend: v.blend,
                })
            }
            wire::TerrainVolumeKind::Arch => {
                let ([from, to], [radius, ..]) = (v.points.as_slice(), v.radius.as_slice()) else {
                    return Err(format!(
                        "desc.volumes[{i}]: an arch needs exactly two points (its feet) and a radius"
                    ));
                };
                Volume::Arch(Arch {
                    from: to_lattice(from),
                    to: to_lattice(to),
                    height: v.height.max(0.0),
                    radius: *radius,
                    blend: v.blend,
                })
            }
            wire::TerrainVolumeKind::Cave => {
                if !(v.min.x < v.max.x && v.min.y < v.max.y && v.min.z < v.max.z) {
                    return Err(format!(
                        "desc.volumes[{i}]: a cave's min must be below its max on every axis"
                    ));
                }
                if !(v.noise.frequency.is_finite()
                    && v.noise.frequency > 0.0
                    && v.noise.lacunarity.is_finite()
                    && v.noise.gain.is_finite())
                {
                    return Err(format!(
                        "desc.volumes[{i}].noise needs a finite frequency above 0, lacunarity and gain"
                    ));
                }
                Volume::Cave(Cave {
                    min: to_lattice(&v.min),
                    max: to_lattice(&v.max),
                    fbm: fbm(&v.noise),
                    threshold: v.threshold,
                    blend: v.blend,
                })
            }
        });
    }
    let cells = (d.columns as usize - 1) * (d.rows as usize - 1);
    let Some(surface) = volume::carve(
        &lattice,
        &heights,
        &volumes,
        d.subdivide.clamp(1, 8),
        f64::from(d.step),
        region,
    )?
    else {
        return Ok(wire::TerrainVolumeResult {
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
            holes: vec![0; cells],
            cut: 0,
        });
    };
    // The surface's cells into the whole terrain's hole mask.
    let mut holes = vec![0u8; cells];
    let r = surface.holes.region;
    let mut cut = 0;
    for y in 0..r.rows() {
        for x in 0..r.columns() {
            if surface.holes.at(x, y) != 0 {
                let [c, row] = r.index(x, y);
                holes[row as usize * (d.columns as usize - 1) + c as usize] = 1;
                cut += 1;
            }
        }
    }
    let mut positions = Vec::with_capacity(surface.positions.len() * 3);
    for p in &surface.positions {
        positions.extend([
            (p[0] - half[0]) as f32,
            p[1] as f32,
            (p[2] - half[1]) as f32,
        ]);
    }
    Ok(wire::TerrainVolumeResult {
        positions,
        normals: surface.normals.into_iter().flatten().collect(),
        indices: surface.indices,
        holes,
        cut,
    })
}

fn flatten_plant_part(mesh: &og_shape::generators::Mesh, wind: &[[f32; 8]]) -> wire::PlantMeshPart {
    let mut positions = Vec::with_capacity(mesh.positions.len() * 3);
    for p in &mesh.positions {
        positions.extend_from_slice(p);
    }
    let mut normals = Vec::with_capacity(mesh.normals.len() * 3);
    for n in &mesh.normals {
        normals.extend_from_slice(n);
    }
    let mut uvs = Vec::with_capacity(mesh.uvs.len() * 2);
    for uv in &mesh.uvs {
        uvs.extend_from_slice(uv);
    }
    let mut colors = Vec::with_capacity(mesh.colors.len() * 4);
    for c in &mesh.colors {
        colors.extend_from_slice(c);
    }
    let mut wind_pivot = Vec::with_capacity(wind.len() * 4);
    let mut wind_leaf = Vec::with_capacity(wind.len() * 4);
    for w in wind {
        wind_pivot.extend_from_slice(&w[0..4]);
        wind_leaf.extend_from_slice(&w[4..8]);
    }
    wire::PlantMeshPart {
        positions,
        normals,
        uvs,
        colors,
        indices: mesh.indices.clone(),
        wind_pivot,
        wind_leaf,
    }
}

fn foliage_mesh(
    desc: Option<wire::BufferGeometryDesc>,
) -> Result<Option<og_shape::generators::Mesh>, String> {
    desc.map(|d| {
        let m = og_render_data::geometry::buffer_geometry(
            &og_render_data::geometry::BufferAttributes {
                positions: &d.positions,
                normals: d.normals.as_deref(),
                uvs: d.uvs.as_deref(),
                colors: d.colors.as_deref(),
                tangents: d.tangents.as_deref(),
                indices: d.indices.as_deref(),
                crease: d.crease,
            },
        )?;
        if m.indices.is_empty() {
            return Err("foliage mesh needs at least one triangle".into());
        }
        Ok(og_shape::generators::Mesh {
            positions: m.vertices.iter().map(|v| v.position).collect(),
            normals: m.vertices.iter().map(|v| v.normal).collect(),
            uvs: m.vertices.iter().map(|v| v.uv).collect(),
            colors: m.vertices.iter().map(|v| v.color).collect(),
            tangents: Vec::new(),
            indices: m.indices,
        })
    })
    .transpose()
}

pub fn og_procgen_plant(desc: Option<&[u8]>) -> Result<wire::PlantMeshResult, String> {
    use og_shape::generators::plant::{
        Branch, Flowers, Growth, LEVELS, LeafShape, Leaves, Level, Plant, plant,
    };
    let d: wire::PlantDesc = wire::decode(desc, "desc")?;
    let mut spec = Plant {
        seed: d.seed,
        path: d.path.iter().map(|p| p.as_dvec3()).collect(),
        branches: d
            .branches
            .into_iter()
            .map(|b| Branch {
                parent: b.parent,
                path: b.path.iter().map(|p| p.as_dvec3()).collect(),
                radii: b.radii.into_iter().map(f64::from).collect(),
                segments: b.segments,
            })
            .collect(),
        bounds: d.bounds.map(|b| [b.min.as_dvec3(), b.max.as_dvec3()]),
        leaf_mesh: foliage_mesh(d.leaf_mesh)?,
        flower_mesh: foliage_mesh(d.flower_mesh)?,
        growth: match d.growth {
            wire::PlantGrowth::Deciduous => Growth::Deciduous,
            wire::PlantGrowth::Evergreen => Growth::Evergreen,
        },
        levels: d.levels.min((LEVELS - 1) as u32),
        force_direction: DVec3::new(
            f64::from(d.force_direction.x),
            f64::from(d.force_direction.y),
            f64::from(d.force_direction.z),
        ),
        force_strength: f64::from(d.force_strength),
        leaves: d.leaves.map(|l| Leaves {
            shape: match l.shape {
                wire::PlantLeafShape::Blade => LeafShape::Blade,
                wire::PlantLeafShape::Card => LeafShape::Card,
                wire::PlantLeafShape::Cross => LeafShape::Cross,
                wire::PlantLeafShape::Needles => LeafShape::Needles,
                wire::PlantLeafShape::Tuft => LeafShape::Tuft,
            },
            count: l.count.min(256),
            start: f64::from(l.start).clamp(0.0, 1.0),
            end: f64::from(l.end).clamp(0.0, 1.0),
            angle: f64::from(l.angle).clamp(0.0, 175.0),
            facing: f64::from(l.facing).clamp(0.0, 1.0),
            rows: l.rows.min(16),
            size: f64::from(l.size).max(0.001),
            width: f64::from(l.width).clamp(0.05, 4.0),
            size_variance: f64::from(l.size_variance).clamp(0.0, 1.0),
            color: [l.color.r, l.color.g, l.color.b],
            color2: [l.color2.r, l.color2.g, l.color2.b],
            color_variation: l.color_variation.clamp(0.0, 1.0),
        }),
        flowers: d.flowers.map(|f| Flowers {
            share: f64::from(f.share).clamp(0.0, 1.0),
            count: f.count.min(64),
            petals: f.petals.clamp(3, 24),
            size: f64::from(f.size).max(0.001),
            width: f64::from(f.width).clamp(0.05, 4.0),
            cup: f64::from(f.cup).clamp(0.0, 85.0),
            color: [f.color.r, f.color.g, f.color.b],
            color2: [f.color2.r, f.color2.g, f.color2.b],
            center_color: [f.center_color.r, f.center_color.g, f.center_color.b],
        }),
        ..Plant::default()
    };
    for (i, l) in d.levels_spec.iter().take(LEVELS).enumerate() {
        spec.level[i] = Level {
            length: f64::from(l.length).max(0.0),
            radius: f64::from(l.radius).max(0.0),
            sections: l.sections.clamp(1, 32),
            segments: l.segments.clamp(3, 32),
            taper: f64::from(l.taper).clamp(0.0, 1.0),
            gnarliness: f64::from(l.gnarliness).clamp(0.0, 2.0),
            twist: f64::from(l.twist),
            children: l.children.min(64),
            angle: f64::from(l.angle).clamp(0.0, 175.0),
            start: f64::from(l.start).clamp(0.0, 1.0),
        };
    }
    let out = plant(&spec, 1.0)?;
    let leaves = |m: &og_shape::generators::PlantMesh| {
        (!m.leaves.positions.is_empty()).then(|| flatten_plant_part(&m.leaves, &m.leaf_wind))
    };
    let levels = og_shape::generators::plant_chain(&spec, 1.0, &out)?
        .iter()
        .map(|l| wire::PlantMeshLevel {
            wood: flatten_plant_part(&l.wood, &l.wood_wind),
            leaves: leaves(l),
        })
        .collect();
    Ok(wire::PlantMeshResult {
        wood: flatten_plant_part(&out.wood, &out.wood_wind),
        leaves: leaves(&out),
        branches: out.branches as u32,
        leaf_count: out.leaf_count as u32,
        flower_count: out.flower_count as u32,
        levels,
    })
}

pub fn og_procgen_fracture(desc: Option<&[u8]>) -> Result<wire::FractureResult, String> {
    use og_shape::boolean::fracture::{bounds, seeds, voronoi};
    use og_shape::generators::Mesh;
    let d: wire::FractureDesc = wire::decode(desc, "desc")?;
    if d.positions.len() < 9 || !d.positions.len().is_multiple_of(3) {
        return Err("desc.positions must hold at least 3 vertices (x y z floats)".into());
    }
    if d.indices.len() < 3 || !d.indices.len().is_multiple_of(3) {
        return Err("desc.indices must hold at least one triangle (multiple of 3)".into());
    }
    if d.positions.iter().any(|x| !x.is_finite()) {
        return Err("desc.positions contains a non-finite coordinate".into());
    }
    let vert_count = d.positions.len() / 3;
    if d.indices.iter().any(|&i| i as usize >= vert_count) {
        return Err("desc.indices contains an out-of-range vertex index".into());
    }
    if !d.sites.is_empty() && !(2..=128).contains(&d.sites.len()) {
        return Err("desc.sites needs 2..128 cell centres".into());
    }
    let chunks = if d.sites.is_empty() {
        d.chunks.clamp(2, 128) as usize
    } else {
        d.sites.len()
    };
    let metric = DVec3::new(
        f64::from(d.metric.x).abs().max(1e-4),
        f64::from(d.metric.y).abs().max(1e-4),
        f64::from(d.metric.z).abs().max(1e-4),
    );
    let uv_scale = if d.uv_scale.is_finite() {
        f64::from(d.uv_scale).max(1e-3)
    } else {
        1.0
    };
    let positions: Vec<[f32; 3]> = d.positions.as_chunks::<3>().0.to_vec();
    let mesh = Mesh {
        normals: vec![[0.0, 1.0, 0.0]; positions.len()],
        uvs: vec![[0.0, 0.0]; positions.len()],
        colors: Vec::new(),
        tangents: Vec::new(),
        positions,
        indices: d.indices,
    };
    let (lo, hi) = bounds(&mesh);
    let extent = hi - lo;
    let diag = extent.length().max(1e-4);
    let mut rng = Rng::new(d.seed);
    let impact = d
        .impact
        .map(|v| DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z)));
    let impact_r = if d.impact_radius.is_finite() && d.impact_radius > 0.0 {
        f64::from(d.impact_radius)
    } else {
        diag * 0.5
    };
    let seeds = if d.sites.is_empty() {
        seeds(
            &mesh,
            chunks as u32,
            &mut rng,
            None,
            impact.map(|p| (p, impact_r)),
        )
    } else {
        d.sites.iter().map(|p| p.as_dvec3()).collect()
    };
    if seeds.len() < 2 {
        return Err(
            "fewer than 2 seeds fell inside the model: is it closed and facing out?".into(),
        );
    }
    let material = vec![0u32; mesh.triangle_count()];
    let out = voronoi(&mesh, &material, &seeds, metric, uv_scale)?;
    let pieces = out
        .pieces
        .into_iter()
        .map(|p| {
            let mut pos = Vec::with_capacity(p.mesh.positions.len() * 3);
            for v in &p.mesh.positions {
                pos.extend_from_slice(v);
            }
            let mut nrm = Vec::with_capacity(p.mesh.normals.len() * 3);
            for v in &p.mesh.normals {
                nrm.extend_from_slice(v);
            }
            let mut uvs = Vec::with_capacity(p.mesh.uvs.len() * 2);
            for v in &p.mesh.uvs {
                uvs.extend_from_slice(v);
            }
            wire::FracturePiece {
                cell: p.cell,
                positions: pos,
                normals: nrm,
                uvs,
                indices: p.mesh.indices,
                volume: p.volume as f32,
                centroid: Vec3::new(
                    p.centroid.x as f32,
                    p.centroid.y as f32,
                    p.centroid.z as f32,
                ),
            }
        })
        .collect();
    let bonds = out
        .bonds
        .into_iter()
        .map(|b| wire::FractureBond {
            a: b.a,
            b: b.b,
            centroid: Vec3::new(
                b.centroid.x as f32,
                b.centroid.y as f32,
                b.centroid.z as f32,
            ),
            normal: Vec3::new(b.normal.x as f32, b.normal.y as f32, b.normal.z as f32),
            area: b.area as f32,
        })
        .collect();
    Ok(wire::FractureResult { pieces, bonds })
}

pub fn og_procgen_place(desc: Option<&[u8]>) -> Result<wire::PlaceResult, String> {
    use og_worldgen::place::{self, Band, Cluster, Exclusion, Ground, Layer};
    use og_worldgen::{Field, Lattice, Region};
    let d: wire::PlaceDesc = wire::decode(desc, "desc")?;
    let index = |v: f64, name: &str| {
        (v.is_finite() && v.fract() == 0.0 && v.abs() <= 9.0e15)
            .then_some(v as i64)
            .ok_or_else(|| format!("{name} must be a whole lattice index, got {v}"))
    };
    let region = Region {
        start: [index(d.start_x, "startX")?, index(d.start_z, "startZ")?],
        size: [d.columns, d.rows],
        halo: d.halo.min(4096),
    };
    let lattice = Lattice {
        spacing: [d.spacing_x, d.spacing_z],
    };
    let samples = region.len();
    if !d.heights.is_empty() && d.heights.len() != samples {
        return Err(format!(
            "heights holds {} samples; the region and its halo are {samples}",
            d.heights.len()
        ));
    }
    if !d.fields.len().is_multiple_of(samples) {
        return Err(format!(
            "fields holds {} values, not a whole number of {samples}-sample fields",
            d.fields.len()
        ));
    }
    let field = |data: &[f32]| Field {
        region,
        data: data.to_vec(),
    };
    let height = (!d.heights.is_empty()).then(|| field(&d.heights));
    let mut fields: Vec<Field<f32>> = d.fields.chunks_exact(samples).map(field).collect();
    let given = fields.len();
    let mut layers = Vec::with_capacity(d.layers.len());
    for (i, l) in d.layers.iter().enumerate() {
        let named = |f: u32| {
            ((f as usize) < given)
                .then_some(f as usize)
                .ok_or_else(|| format!("layer {i}: field {f} is not among the {given} fields"))
        };
        let density = if l.density.is_empty() {
            None
        } else {
            let terms = l
                .density
                .iter()
                .map(|b| {
                    Ok((
                        &fields[named(b.field)?],
                        Band {
                            min: b.min,
                            max: b.max,
                            fade: b.fade,
                        },
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let made = place::density(region, &terms)?;
            fields.push(made);
            Some(fields.len() - 1)
        };
        let exclude = l
            .exclude
            .iter()
            .map(|e| {
                let points = || {
                    e.points
                        .iter()
                        .map(|p| [f64::from(p.x), f64::from(p.y)])
                        .collect()
                };
                Ok(match e.kind {
                    wire::PlaceExclusionKind::Mask => Exclusion::Mask {
                        field: named(e.field)?,
                        threshold: e.threshold,
                    },
                    wire::PlaceExclusionKind::Circle => {
                        let c = e
                            .points
                            .first()
                            .ok_or_else(|| format!("layer {i}: a circle needs its centre"))?;
                        Exclusion::Circle {
                            centre: [f64::from(c.x), f64::from(c.y)],
                            radius: f64::from(e.size),
                        }
                    }
                    wire::PlaceExclusionKind::Polygon => Exclusion::Polygon { points: points() },
                    wire::PlaceExclusionKind::Path => Exclusion::Path {
                        points: points(),
                        width: f64::from(e.size),
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        layers.push(Layer {
            kind: u16::try_from(l.kind)
                .map_err(|_| format!("layer {i}: kind {} is past 65535", l.kind))?,
            tags: l.tags,
            seed: l.seed,
            density,
            radius: [
                l.radius,
                if l.max_radius > 0.0 {
                    l.max_radius
                } else {
                    l.radius
                },
            ],
            radius_field: l.radius_field.map(named).transpose()?,
            scale_field: l.scale_field.map(named).transpose()?,
            rounds: l.rounds,
            priority: l.priority,
            footprint: l.footprint,
            cluster: (l.cluster_threshold > 0.0).then_some(Cluster {
                scale: l.cluster_scale,
                threshold: l.cluster_threshold,
            }),
            exclude,
            align: l.align,
            scale: [l.min_scale, l.max_scale],
            scale_skew: l.scale_skew,
            jitter: l.scale_jitter,
            tilt: l.tilt.to_radians(),
            sink: l.sink,
        });
    }
    let refs: Vec<&Field<f32>> = fields.iter().collect();
    let ground = Ground {
        lattice,
        region,
        height: height.as_ref(),
        fields: &refs,
    };
    let placed = place::edit(
        &ground,
        place::place(&ground, &layers)?,
        &place_edits(&d.edits, [0.0, 0.0])?,
    )?;
    let origin = lattice.position(region.start);
    let set = place::pack(&placed, [origin[0], 0.0, origin[1]]);
    Ok(wire::PlaceResult {
        count: set.instances.len() as u32,
        instances: set.encode()[28..].to_vec(),
        reach: place::reach(&layers),
    })
}

/// og.procgen's CorridorSection as og-worldgen's (a district's streets
/// and a scatter's road meshes read the same).
pub fn corridor_section(s: &wire::CorridorSection) -> og_worldgen::corridor::Section {
    use og_worldgen::corridor::{On, Part, Section, Under};
    Section {
        parts: s
            .parts
            .iter()
            .map(|p| Part {
                name: p.name.clone(),
                width: p.width,
                top: [p.top.x, p.top.y],
                layer: p.layer,
                on: match p.on {
                    wire::CorridorOn::All => On::All,
                    wire::CorridorOn::Ground => On::Ground,
                    wire::CorridorOn::Bridge => On::Bridge,
                },
            })
            .collect(),
        clearance: s.clearance,
        under: match s.under {
            wire::CorridorUnder::Level => Under::Level,
            wire::CorridorUnder::Shaped => Under::Shaped,
        },
        cut: s.cut_slope,
        fill: s.fill_slope,
        reach: s.reach,
        round: s.round,
        lower: s.lower,
        raise: s.raise,
    }
}

/// og-worldgen's corridor section on the wire.
fn corridor_wire(s: &og_worldgen::corridor::Section) -> wire::CorridorSection {
    use og_worldgen::corridor::{On, Under};
    wire::CorridorSection {
        parts: s
            .parts
            .iter()
            .map(|p| wire::CorridorPart {
                name: p.name.clone(),
                width: p.width,
                top: Vec2::new(p.top[0], p.top[1]),
                layer: p.layer,
                on: match p.on {
                    On::All => wire::CorridorOn::All,
                    On::Ground => wire::CorridorOn::Ground,
                    On::Bridge => wire::CorridorOn::Bridge,
                },
            })
            .collect(),
        clearance: s.clearance,
        under: match s.under {
            Under::Level => wire::CorridorUnder::Level,
            Under::Shaped => wire::CorridorUnder::Shaped,
        },
        cut_slope: s.cut,
        fill_slope: s.fill,
        reach: s.reach,
        round: s.round,
        lower: s.lower,
        raise: s.raise,
    }
}

/// A spline's ground: its lattice and heights.
type SplineGround = (og_worldgen::Lattice, og_worldgen::Field<f32>);

/// A SplineDesc off the wire: the line over its ground, and the ground.
fn spline(
    d: &wire::SplineDesc,
) -> Result<(og_worldgen::spline::Line, Option<SplineGround>), String> {
    use og_timeline::{Path, PathDesc, PathKind};
    use og_worldgen::ground::Ground;
    use og_worldgen::spline::{Height, Line, Profile};
    use og_worldgen::{Field, Lattice, Region};
    let path = Path::new(PathDesc {
        points: d.curve.points.clone(),
        closed: d.curve.closed,
        kind: match d.curve.kind {
            wire::PathKind::CatmullRom => PathKind::CatmullRom,
            wire::PathKind::Bezier => PathKind::Bezier,
            wire::PathKind::Linear => PathKind::Linear,
        },
        tension: d.curve.tension,
    })?;
    let ground = match &d.ground {
        None => None,
        Some(g) => {
            let index = |v: f64, name: &str| {
                (v.is_finite() && v.fract() == 0.0 && v.abs() <= 9.0e15)
                    .then_some(v as i64)
                    .ok_or_else(|| format!("ground.{name} must be a whole lattice index, got {v}"))
            };
            if !(g.spacing_x.is_finite()
                && g.spacing_x > 0.0
                && g.spacing_z.is_finite()
                && g.spacing_z > 0.0)
            {
                return Err("ground.spacingX and spacingZ must be finite and above 0".into());
            }
            if !(2..=8193).contains(&g.columns) || !(2..=8193).contains(&g.rows) {
                return Err(format!(
                    "ground is {} × {} samples: each side must be 2 to 8193",
                    g.columns, g.rows
                ));
            }
            let region = Region {
                start: [index(g.start_x, "startX")?, index(g.start_z, "startZ")?],
                size: [g.columns, g.rows],
                halo: 0,
            };
            if g.heights.len() != region.len() || g.heights.iter().any(|h| !h.is_finite()) {
                return Err(format!(
                    "ground.heights holds {} values; columns × rows is {} finite metres",
                    g.heights.len(),
                    region.len()
                ));
            }
            Some((
                Lattice {
                    spacing: [g.spacing_x, g.spacing_z],
                },
                Field {
                    region,
                    data: g.heights.clone(),
                },
            ))
        }
    };
    let profile = Profile {
        height: match d.profile.height {
            wire::SplineHeight::Spline => Height::Spline,
            wire::SplineHeight::Ground => Height::Ground,
        },
        smooth: d.profile.smooth,
        grade: d.profile.grade,
        lift: d.profile.lift,
        camber: d.profile.camber,
    };
    let spans = ranges(&d.spans, "spans")?;
    let line = Line::new(
        &path,
        &profile,
        ground
            .as_ref()
            .map(|(lattice, height)| Ground::new(lattice, height)),
        f64::from(d.step),
        &spans,
    )?;
    Ok((line, ground))
}

fn ranges(v: &[Vec2], name: &str) -> Result<Vec<[f64; 2]>, String> {
    v.iter()
        .map(|r| {
            (r.is_finite())
                .then_some([f64::from(r.x), f64::from(r.y)])
                .ok_or_else(|| format!("{name} must be finite"))
        })
        .collect()
}

pub fn og_procgen_spline_conform(
    desc: Option<&[u8]>,
    section: Option<&[u8]>,
) -> Result<wire::SplineConformResult, String> {
    let d: wire::SplineDesc = wire::decode(desc, "desc")?;
    let s: wire::CorridorSection = wire::decode(section, "section")?;
    let (line, ground) = spline(&d)?;
    let (lattice, mut heights) = ground.ok_or("a conform needs the desc's ground")?;
    let mut weight = og_worldgen::Field {
        region: heights.region,
        data: vec![0.0f32; heights.data.len()],
    };
    og_worldgen::corridor::conform(
        &lattice,
        &mut heights,
        Some(&mut weight),
        None,
        &line,
        &corridor_section(&s),
        &ranges(&d.spans, "spans")?,
    )?;
    Ok(wire::SplineConformResult {
        heights: heights.data,
        weight: weight.data,
    })
}

/// og.procgen.splineAlong's desc as og-worldgen's (the cook's road copies
/// read the same).
pub fn spline_along(a: &wire::SplineAlongDesc) -> Result<og_worldgen::spline::Along, String> {
    use og_worldgen::spline::{Along, Facing};
    Ok(Along {
        kind: u16::try_from(a.kind).map_err(|_| format!("kind {} is past 65535", a.kind))?,
        tags: a.tags,
        seed: a.seed,
        spacing: a.spacing,
        from: a.from,
        to: a.to,
        offsets: a.offsets.clone(),
        jitter: a.jitter,
        lateral: a.lateral_jitter,
        chance: a.chance,
        facing: match a.facing {
            wire::SplineFacing::Along => Facing::Along,
            wire::SplineFacing::Outward => Facing::Outward,
            wire::SplineFacing::Inward => Facing::Inward,
            wire::SplineFacing::Random => Facing::Random,
        },
        lean: a.lean,
        scale: [a.min_scale, a.max_scale],
        stretch: a.stretch,
        on_ground: a.on_ground,
        skip: ranges(&a.skip, "skip")?,
    })
}

pub fn og_procgen_spline_along(
    desc: Option<&[u8]>,
    along: Option<&[u8]>,
) -> Result<wire::PlaceResult, String> {
    use og_worldgen::ground::Ground;
    use og_worldgen::spline;
    let d: wire::SplineDesc = wire::decode(desc, "desc")?;
    let a: wire::SplineAlongDesc = wire::decode(along, "along")?;
    let (line, ground) = spline(&d)?;
    let laid = spline::along(
        &line,
        &spline_along(&a)?,
        ground
            .as_ref()
            .map(|(lattice, height)| Ground::new(lattice, height)),
    )?;
    let origin = ground
        .as_ref()
        .map_or([0.0, 0.0], |(lattice, h)| lattice.position(h.region.start));
    let set = spline::pack(&laid, [origin[0], 0.0, origin[1]]);
    Ok(wire::PlaceResult {
        count: set.instances.len() as u32,
        instances: set.encode()[28..].to_vec(),
        reach: 0.0,
    })
}

pub fn og_procgen_spline_ribbon(
    desc: Option<&[u8]>,
    ribbon: Option<&[u8]>,
) -> Result<wire::SplineMesh, String> {
    use og_worldgen::ground::Ground;
    use og_worldgen::spline::{self, Ribbon};
    let d: wire::SplineDesc = wire::decode(desc, "desc")?;
    let r: wire::SplineRibbonDesc = wire::decode(ribbon, "ribbon")?;
    let (line, ground) = spline(&d)?;
    let mesh = spline::ribbon(
        &line,
        &Ribbon {
            profile: r.profile.iter().map(|p| [p.x, p.y]).collect(),
            u: r.u.clone(),
            u_scale: r.u_scale,
            v_scale: r.v_scale,
            from: r.from,
            to: r.to,
            drape: r.drape,
            grounded: Vec::new(),
            lift: r.lift,
            follow: ranges(&r.follow, "follow")?,
            widths: ranges(&r.widths, "widths")?,
            v: ranges(&r.v, "v")?,
        },
        ground
            .as_ref()
            .map(|(lattice, height)| Ground::new(lattice, height)),
    )?;
    Ok(wire::SplineMesh {
        positions: mesh.positions,
        normals: mesh.normals,
        uvs: mesh.uvs,
        indices: mesh.indices,
    })
}

/// A laid road on the wire.
fn terrain_road(r: &og_worldgen::terrain::Road) -> wire::TerrainRoad {
    let range = |v: &[[f32; 2]]| v.iter().map(|&[a, b]| Vec2::new(a, b)).collect();
    wire::TerrainRoad {
        stations: r
            .stations
            .iter()
            .map(|s| Vec3::new(s[0], s[1], s[2]))
            .collect(),
        distances: r.stations.iter().map(|s| s[3]).collect(),
        bridges: range(&r.bridges),
        fords: range(&r.fords),
        section: corridor_wire(&r.section),
    }
}

/// A laid plot on the wire.
fn terrain_plot(p: &og_worldgen::terrain::Plot) -> wire::TerrainPlot {
    wire::TerrainPlot {
        footprint: p.footprint.iter().map(|q| Vec2::new(q[0], q[1])).collect(),
        height: p.height,
        min_height: p.low,
        max_height: p.high,
        slope: p.slope,
        site: p.site,
        road: p.road,
    }
}

/// What a generated terrain's roads and plots stages laid, in its frame.
pub fn settlement(
    d: &wire::TerrainDesc,
    out: &og_worldgen::terrain::Generated,
) -> wire::TerrainSettlement {
    wire::TerrainSettlement {
        size: d.size,
        sea: d.sea,
        sites: out
            .sites
            .iter()
            .map(|s| wire::TerrainSite {
                position: Vec2::new(s[0], s[1]),
                score: s[2],
            })
            .collect(),
        plots: out.plots.iter().map(terrain_plot).collect(),
        roads: out.roads.iter().map(terrain_road).collect(),
    }
}

fn role_of(r: wire::BuildingRole) -> og_shape::generators::building::Role {
    use og_shape::generators::building::Role;
    match r {
        wire::BuildingRole::Hall => Role::Hall,
        wire::BuildingRole::Living => Role::Living,
        wire::BuildingRole::Kitchen => Role::Kitchen,
        wire::BuildingRole::Bedroom => Role::Bedroom,
        wire::BuildingRole::Store => Role::Store,
        wire::BuildingRole::Stair => Role::Stair,
    }
}

fn furniture(f: &wire::BuildingFurniture) -> og_shape::generators::building::Furniture {
    og_shape::generators::building::Furniture {
        pieces: f.pieces.iter().map(|p| (p.kind, p.weight)).collect(),
        width: f.width,
        depth: f.depth,
        height: f.height,
    }
}

/// The generator's building from its IDL desc (`og.procgen.building`'s and a
/// cooked `file.buildings`' shared reading).
pub fn building_of(
    d: &wire::BuildingDesc,
) -> Result<og_shape::generators::building::Building, String> {
    use og_core::glam::DVec2;
    use og_shape::generators::building as b;
    let index = |v: u32, n: usize, what: &str| {
        ((v as usize) < n)
            .then_some(v as usize)
            .ok_or_else(|| format!("{what} {v} names none of {n}"))
    };
    let size = |s: &wire::BuildingSize| match s {
        wire::BuildingSize::Abs => b::Size::Abs,
        wire::BuildingSize::Fill => b::Size::Fill,
        wire::BuildingSize::Repeat => b::Size::Repeat,
    };
    let ground = d.ground.as_ref().map(|g| b::Ground {
        spacing: DVec2::new(g.spacing_x, g.spacing_z),
        start: DVec2::new(g.start_x, g.start_z),
        columns: g.columns as usize,
        rows: g.rows as usize,
        heights: g.heights.clone(),
    });
    let facades = d
        .facades
        .iter()
        .map(|f| {
            f.parts
                .iter()
                .map(|p| b::FacadePart {
                    size: size(&p.size),
                    length: p.length,
                    opening: p.opening.map(|o| o as usize),
                })
                .collect()
        })
        .collect();
    let interior = match &d.interior {
        None => None,
        Some(i) => Some(b::Interior {
            rooms: i.rooms.clone(),
            partition: i.partition,
            door: index(i.door, d.openings.len(), "interior.door: opening")?,
            loops: i.loops,
            stairs: i.stairs.as_ref().map(|s| b::Stairs {
                room: s.room as usize,
                width: s.width,
                riser: s.riser,
                tread: s.tread,
            }),
            furnish: i
                .furnish
                .iter()
                .map(|f| b::Furnish {
                    roles: f.roles.iter().map(|r| role_of(*r)).collect(),
                    from: f.from,
                    to: f.to,
                    at: match f.at {
                        wire::BuildingFurnishAt::Wall => b::FurnishAt::Wall,
                        wire::BuildingFurnishAt::Corner => b::FurnishAt::Corner,
                        wire::BuildingFurnishAt::Middle => b::FurnishAt::Middle,
                    },
                    main: furniture(&f.main),
                    satellites: f
                        .satellites
                        .iter()
                        .map(|s| b::Satellite {
                            piece: furniture(&s.piece),
                            side: match s.side {
                                wire::BuildingGroupSide::Front => b::Side::Front,
                                wire::BuildingGroupSide::Back => b::Side::Back,
                                wire::BuildingGroupSide::Left => b::Side::Left,
                                wire::BuildingGroupSide::Right => b::Side::Right,
                            },
                            facing: match s.facing {
                                wire::BuildingGroupFacing::Toward => b::Facing::Toward,
                                wire::BuildingGroupFacing::Along => b::Facing::Along,
                            },
                            offset: s.offset,
                            gap: s.gap,
                        })
                        .collect(),
                    count: f.count,
                    clear: f.clear,
                })
                .collect(),
        }),
    };
    Ok(b::Building {
        footprint: d
            .footprint
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect(),
        plot: d
            .plot
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect(),
        seed: u64::from(d.seed),
        ground,
        foundation: b::Foundation {
            level: match d.foundation.level {
                wire::BuildingLevel::Lowest => b::Level::Lowest,
                wire::BuildingLevel::Highest => b::Level::Highest,
                wire::BuildingLevel::Mean => b::Level::Mean,
                wire::BuildingLevel::Fixed => b::Level::Fixed,
            },
            height: d.foundation.height,
            plinth: d.foundation.plinth,
            depth: d.foundation.depth,
        },
        storeys: d
            .storeys
            .iter()
            .map(|s| b::Storey {
                height: s.height,
                inset: s.inset,
                slab: s.slab,
            })
            .collect(),
        wall: d.wall,
        openings: d
            .openings
            .iter()
            .map(|o| b::Opening {
                width: o.width,
                height: o.height,
                sill: o.sill,
                kind: o.kind,
                depth: o.depth,
                dressing: o.dressing.as_ref().map(|d| {
                    let t = |t: &Option<wire::BuildingTrim>| {
                        t.as_ref().map(|t| b::Trim {
                            height: t.height,
                            projection: t.projection,
                            overhang: t.overhang,
                        })
                    };
                    b::Dressing {
                        frame: d.frame,
                        frame_depth: d.frame_depth,
                        inset: d.inset,
                        fill: match d.fill {
                            wire::BuildingFill::None => b::Fill::None,
                            wire::BuildingFill::Glass => b::Fill::Glass,
                            wire::BuildingFill::Leaf => b::Fill::Leaf,
                        },
                        bars: [d.mullions, d.transoms],
                        bar: d.bar,
                        sill: t(&d.sill),
                        lintel: t(&d.lintel),
                        canopy: t(&d.canopy),
                    }
                }),
            })
            .collect(),
        facades,
        uses: d
            .uses
            .iter()
            .map(|u| b::FacadeUse {
                facade: u.facade as usize,
                from: u.from,
                to: u.to,
                sides: match u.sides {
                    wire::BuildingSides::All => b::Sides::All,
                    wire::BuildingSides::Front => b::Sides::Front,
                    wire::BuildingSides::Back => b::Sides::Back,
                    wire::BuildingSides::Sides => b::Sides::Sides,
                },
            })
            .collect(),
        roof: b::Roof {
            kind: match d.roof.kind {
                wire::BuildingRoofKind::Flat => b::RoofKind::Flat,
                wire::BuildingRoofKind::Gable => b::RoofKind::Gable,
                wire::BuildingRoofKind::Hip => b::RoofKind::Hip,
                wire::BuildingRoofKind::Gambrel => b::RoofKind::Gambrel,
                wire::BuildingRoofKind::Mansard => b::RoofKind::Mansard,
                wire::BuildingRoofKind::Shed => b::RoofKind::Shed,
            },
            angle: d.roof.angle,
            upper: d.roof.upper,
            rise: d.roof.rise,
            overhang: d.roof.overhang,
            thickness: d.roof.thickness,
            parapet: d.roof.parapet,
            coping: d.roof.coping,
        },
        interior,
        steps: b::Steps {
            riser: d.steps.riser,
            tread: d.steps.tread,
            margin: d.steps.margin,
        },
        corner: d.corner,
        courses: d
            .courses
            .iter()
            .map(|c| b::Course {
                label: c.label.clone(),
                from: c.from,
                to: c.to,
                bottom: c.bottom,
                height: c.height,
                projection: c.projection,
            })
            .collect(),
        quoins: d.quoins.as_ref().map(|q| b::Quoins {
            long: q.long,
            short: q.short,
            height: q.height,
            gap: q.gap,
            projection: q.projection,
        }),
    })
}

pub fn og_procgen_building(desc: Option<&[u8]>) -> Result<wire::BuildingResult, String> {
    use og_shape::generators::building as b;
    let d: wire::BuildingDesc = wire::decode(desc, "desc")?;
    let built = b::build(&building_of(&d)?)?;
    let flat3 = |v: &[[f32; 3]]| v.iter().flatten().copied().collect::<Vec<f32>>();
    let shape = |m: &og_shape::generators::Mesh| wire::BuildingShape {
        positions: flat3(&m.positions),
        indices: m.indices.clone(),
    };
    let v3 = |p: DVec3| p.as_vec3();
    Ok(wire::BuildingResult {
        parts: built
            .parts
            .iter()
            .map(|(label, m)| wire::BuildingPart {
                label: label.clone(),
                mesh: wire::SplineMesh {
                    positions: flat3(&m.positions),
                    normals: flat3(&m.normals),
                    uvs: m.uvs.iter().flatten().copied().collect(),
                    indices: m.indices.clone(),
                },
            })
            .collect(),
        collision: shape(&built.collision),
        walkable: shape(&built.walkable),
        pieces: built
            .pieces
            .iter()
            .map(|p| wire::BuildingPiece {
                kind: p.kind,
                position: v3(p.position),
                yaw: p.yaw,
                width: p.width,
                height: p.height,
                storey: p.storey,
            })
            .collect(),
        rooms: built
            .rooms
            .iter()
            .map(|r| wire::BuildingRoom {
                storey: r.storey,
                room: r.room,
                role: match r.role {
                    b::Role::Hall => wire::BuildingRole::Hall,
                    b::Role::Living => wire::BuildingRole::Living,
                    b::Role::Kitchen => wire::BuildingRole::Kitchen,
                    b::Role::Bedroom => wire::BuildingRole::Bedroom,
                    b::Role::Store => wire::BuildingRole::Store,
                    b::Role::Stair => wire::BuildingRole::Stair,
                },
                floor: r.floor,
                polygon: r.polygon.iter().map(|q| q.as_vec2()).collect(),
            })
            .collect(),
        doors: built
            .doors
            .iter()
            .map(|r| wire::BuildingDoor {
                storey: r.storey,
                a: r.rooms[0],
                b: r.rooms[1],
                position: v3(r.position),
                width: r.width,
            })
            .collect(),
        leaves: built
            .leaves
            .iter()
            .map(|l| wire::BuildingLeaf {
                storey: l.storey,
                a: l.rooms[0],
                b: l.rooms[1],
                position: v3(l.position),
                yaw: l.yaw,
                width: l.width,
                height: l.height,
                thickness: l.thickness,
                mesh: wire::SplineMesh {
                    positions: flat3(&l.mesh.positions),
                    normals: flat3(&l.mesh.normals),
                    uvs: l.mesh.uvs.iter().flatten().copied().collect(),
                    indices: l.mesh.indices.clone(),
                },
            })
            .collect(),
        floor: built.floor,
        top: built.top,
    })
}

pub fn og_procgen_modular(desc: Option<&[u8]>) -> Result<wire::ModularResult, String> {
    use og_shape::generators::building::modular as m;
    let d: wire::ModularDesc = wire::decode(desc, "desc")?;
    let at = |a: &wire::ModularAt| match a {
        wire::ModularAt::Floor => m::At::Floor,
        wire::ModularAt::Ceiling => m::At::Ceiling,
        wire::ModularAt::Wall => m::At::Wall,
        wire::ModularAt::CornerIn => m::At::CornerIn,
        wire::ModularAt::CornerOut => m::At::CornerOut,
        wire::ModularAt::Threshold => m::At::Threshold,
        wire::ModularAt::Stairs => m::At::Stairs,
    };
    let laid = m::lay(&m::Grid {
        seed: d.seed as u64,
        width: d.width,
        depth: d.depth,
        levels: d.levels,
        cells: d.cells.iter().map(|&v| v as u32).collect(),
        turns: d.turns,
        size: d.size,
        storey: d.storey,
        space: d.space,
        stairs: d.stairs,
        rules: d
            .rules
            .iter()
            .map(|r| m::Rule {
                at: at(&r.at),
                inside: r.inside.clone(),
                outside: r.outside.clone(),
                pieces: r
                    .pieces
                    .iter()
                    .map(|p| m::Pick {
                        kind: p.kind,
                        weight: p.weight,
                    })
                    .collect(),
            })
            .collect(),
        shell: d.shell.as_ref().map(|s| m::Shell {
            slab: s.slab,
            riser: s.riser,
        }),
    })?;
    let flat3 = |v: &[[f32; 3]]| v.iter().flatten().copied().collect::<Vec<f32>>();
    let shape = |m: &og_shape::generators::Mesh| wire::BuildingShape {
        positions: flat3(&m.positions),
        indices: m.indices.clone(),
    };
    Ok(wire::ModularResult {
        pieces: laid
            .pieces
            .iter()
            .map(|p| wire::ModularPiece {
                kind: p.kind,
                at: match p.at {
                    m::At::Floor => wire::ModularAt::Floor,
                    m::At::Ceiling => wire::ModularAt::Ceiling,
                    m::At::Wall => wire::ModularAt::Wall,
                    m::At::CornerIn => wire::ModularAt::CornerIn,
                    m::At::CornerOut => wire::ModularAt::CornerOut,
                    m::At::Threshold => wire::ModularAt::Threshold,
                    m::At::Stairs => wire::ModularAt::Stairs,
                },
                position: p.position.as_vec3(),
                yaw: -(p.turns as f64) * std::f64::consts::FRAC_PI_2,
                turns: p.turns as u32,
                level: p.level,
                x: p.cell[0],
                z: p.cell[1],
            })
            .collect(),
        parts: laid
            .parts
            .iter()
            .map(|(label, m)| wire::BuildingPart {
                label: label.clone(),
                mesh: wire::SplineMesh {
                    positions: flat3(&m.positions),
                    normals: flat3(&m.normals),
                    uvs: m.uvs.iter().flatten().copied().collect(),
                    indices: m.indices.clone(),
                },
            })
            .collect(),
        collision: shape(&laid.collision),
        walkable: shape(&laid.walkable),
    })
}

/// og.render.rockGeometry's desc as og-shape's [`og_shape::generators::Rock`]
/// (the runtime and the cook build rocks from the same numbers).
pub fn rock(d: &wire::RockGeometryDesc) -> og_shape::generators::Rock {
    og_shape::generators::Rock {
        size: d.size.as_dvec3(),
        seed: d.seed,
        facets: d.facets,
        anisotropy: f64::from(d.anisotropy),
        dip: f64::from(d.dip),
        strike: f64::from(d.strike),
        ledges: d.ledges,
        ledge_depth: f64::from(d.ledge_depth),
        chips: d.chips,
        chip_size: f64::from(d.chip_size),
        relief: f64::from(d.relief),
        detail: d.detail,
        crease: f64::from(d.crease),
    }
}
