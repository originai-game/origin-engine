use crate::edit::edit_layer;
use crate::noise::noise_kind;
use crate::spline::{corridor_section, corridor_vary, corridor_wire, vary_wire};
use og_api::wire;
use og_core::glam::{Vec2, Vec3};
use og_core::math::smoothstep;
use og_core::noise::Fbm;
use og_worldgen::ground::Ground;
use og_worldgen::pavement::{Pavement, Road, Stretch, Tiles};
use og_worldgen::{Field, Lattice, Region};

/// `d` as a style shapes it ([`og_core::form::Form`]): a cliff stands in
/// broad worn beds with few cracks, and a hillside is cut by fewer rills.
/// The relief itself is a place's plan and stays as written, so the streams
/// run, the cliffs stand and what a game set down on it fits in every style.
/// Life's form leaves it all as written.
pub fn terrain_styled(mut d: wire::TerrainDesc, form: &og_core::form::Form) -> wire::TerrainDesc {
    if form.is_life() {
        return d;
    }
    let (round, plain) = (form.roundness as f32, form.simplicity as f32);
    let push = |life: f32, pushed: f64| life * form.push(1.0, pushed) as f32;
    for s in &mut d.stages {
        match s {
            wire::TerrainStage::Slopes(s) => s.gully *= 1.0 - 0.8 * plain,
            wire::TerrainStage::Cliffs(c) => {
                c.step *= 1.0 + 1.2 * plain;
                c.bed = push(c.bed, 1.9) * (1.0 + 0.6 * plain);
                c.joint = push(c.joint, 1.7) * (1.0 + 0.8 * plain);
                c.relief = push(c.relief, 1.6);
                c.fracture *= 1.0 - plain;
                c.disorder *= 1.0 - 0.7 * plain;
                c.etch *= 1.0 - plain;
                c.lamina *= 1.0 + 3.0 * plain;
                c.wear += (0.5 - c.wear).max(0.0) * round;
                c.swell += 0.35 * round;
            }
            _ => {}
        }
    }
    d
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
    use og_worldgen::terrain::{Channel, Mask, NoiseSource, Recipe, Source, Step};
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
    // The macro level counts from the world's corner, its tiles from zero.
    let laid = strata(d, corner(d));
    let steps = d
        .stages
        .iter()
        .map(|s| match s {
            wire::TerrainStage::Erosion(e) => Step::Erosion(fluvial(e)),
            wire::TerrainStage::Gullies(t) => Step::Gullies(gullies(t)),
            wire::TerrainStage::Thermal(t) => Step::Thermal(thermal(t, laid)),
            wire::TerrainStage::Terraces(t) => Step::Terraces {
                base: t.base,
                step: t.step,
                blend: t.blend,
                run: t.run,
            },
            wire::TerrainStage::Dunes(u) => Step::Dunes(og_worldgen::terrain::Dunes {
                height: u.height,
                wavelength: u.wavelength,
                azimuth: u.azimuth,
                sand: u.sand,
                seed: d.seed ^ u.seed,
                mask: u.mask.as_ref().map(crate::edit::edit_mask),
                layer: u.layer,
            }),
            wire::TerrainStage::Beach(b) => Step::Beach(og_worldgen::terrain::Beach {
                outline: og_worldgen::edit::Shape::Polygon {
                    points: (b.outline.iter())
                        .map(|p| [f64::from(p.x), f64::from(p.y)])
                        .collect(),
                },
                slope: b.slope,
                berm: b.berm,
                width: b.width,
                depth: b.depth,
                seed: d.seed ^ b.seed,
                layer: b.layer,
            }),
            wire::TerrainStage::Shore(s) => Step::Shore { width: s.width },
            wire::TerrainStage::Water(w) => Step::Water(terrain_water(w)),
            wire::TerrainStage::Clamp(c) => Step::Clamp([c.min_height, c.max_height]),
            wire::TerrainStage::Edge(e) => Step::Edge(edge(e)),
            wire::TerrainStage::Cliffs(c) => Step::Cliffs(
                cliffs(d, c, laid),
                c.mask.as_ref().map(crate::edit::edit_mask),
            ),
            wire::TerrainStage::Caves(c) => Step::Caves(caves(d, c)),
            wire::TerrainStage::Slopes(s) => Step::Slopes(og_worldgen::steep::Steep {
                repose: s.repose,
                gully: s.gully,
                cut: s.cut,
                bed: s.bed,
                ledge: s.ledge,
                strata: laid,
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
                landmarks: r.landmarks.iter().map(landmark).collect(),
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
                        radius: r.cost.radius,
                    },
                    loops: r.loops,
                    simplify: r.simplify,
                },
                ford_at: r.ford,
                deep_at: r.deep,
                // The recipe's sea level.
                sea: None,
                section: corridor_section(&r.section),
                vary: corridor_vary(&r.vary),
                surfaces: r.surfaces.iter().map(surface).collect(),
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

fn landmark(m: &wire::LandmarkDesc) -> og_worldgen::landmark::Landmark {
    let at = |v: &Vec2| [f64::from(v.x), f64::from(v.y)];
    og_worldgen::landmark::Landmark {
        footprint: m.footprint.iter().map(at).collect(),
        clearance: m.clearance,
        entrances: m
            .entrances
            .iter()
            .map(|e| og_worldgen::landmark::Entrance {
                at: at(&e.position),
                facing: at(&e.facing),
            })
            .collect(),
    }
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

fn gullies(t: &wire::GulliesDesc) -> og_worldgen::terrain::Gullies {
    og_worldgen::terrain::Gullies {
        wavelength: t.wavelength,
        strength: t.strength,
        octaves: t.octaves,
        fade: [t.fade_bottom, t.fade_top],
    }
}

/// Where the first of a terrain's tiles stands in the world.
fn corner(d: &wire::TerrainDesc) -> [f64; 2] {
    d.detail.as_ref().map_or([0.0; 2], |t| {
        [
            f64::from(t.first_x) * f64::from(d.size.x) / f64::from(t.tiles_x.max(1)),
            f64::from(t.first_z) * f64::from(d.size.y) / f64::from(t.tiles_z.max(1)),
        ]
    })
}

/// The terrain's bedrock, for a lattice whose zero stands at `origin`.
fn strata(d: &wire::TerrainDesc, origin: [f64; 2]) -> og_worldgen::strata::Strata {
    let s = &d.strata;
    og_worldgen::strata::Strata {
        thickness: s.thickness,
        hard: s.hard,
        dip: s.dip,
        azimuth: s.azimuth,
        cliff: s.cliff,
        fold: s.fold,
        fold_length: s.fold_length,
        faults: s.faults,
        throw: s.throw,
        seed: d.seed,
        origin,
    }
}

fn thermal(
    t: &wire::ThermalErosionDesc,
    strata: og_worldgen::strata::Strata,
) -> og_worldgen::simulate::Thermal {
    og_worldgen::simulate::Thermal {
        talus: t.talus,
        iterations: t.iterations,
        rate: t.rate,
        strata,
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
                            wire::MaterialInput::Ridge => Input::Ridge,
                            wire::MaterialInput::Drainage => Input::Drainage,
                            wire::MaterialInput::Rock => Input::Rock,
                            wire::MaterialInput::Rubble => Input::Rubble,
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
            ..Fbm::default()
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
            wire::TerrainDetailStage::Gullies(t) => DetailStep::Gullies(gullies(t)),
            wire::TerrainDetailStage::Thermal(t) => {
                DetailStep::Thermal(thermal(t, strata(d, corner(d))))
            }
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
            first: [t.first_x, t.first_z],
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
                    ..Fbm::default()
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
    halo: u32,
    out: og_worldgen::terrain::Generated,
    tracks: Option<Vec<u8>>,
    stretches: Vec<wire::RoadStretch>,
) -> Result<wire::HeightmapResult, String> {
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    let across = (columns + 2 * halo) as usize;
    let own = |i: usize, n: u32| (halo as usize..(halo + n) as usize).contains(&i);
    for (i, &h) in out.heights.iter().enumerate() {
        if !h.is_finite() {
            return Err("terrain processing produced non-finite heights; reduce the input magnitude or stage parameters".into());
        }
        if own(i % across, columns) && own(i / across, rows) {
            lo = lo.min(h);
            hi = hi.max(h);
        }
    }
    let settlement = settlement(d, &out);
    Ok(wire::HeightmapResult {
        columns,
        rows,
        halo,
        min_height: lo,
        max_height: hi,
        river_length: out.river_length,
        heights: out.heights,
        tracks: tracks.filter(|_| out.control.is_some()),
        control: out.control,
        settlement,
        holes: out.holes,
        roads: stretches,
    })
}

/// The most samples a tile's halo takes on a side.
const MAX_HALO: u32 = 4096;

/// A tiled terrain made tile by tile: its recipe, and its macro level once a
/// tile needed it.
pub struct TerrainTiles {
    desc: wire::TerrainDesc,
    tiled: og_worldgen::terrain::Tiled,
    halo: u32,
    /// Its inputs, hashed: what its finished tiles are kept by.
    #[cfg(not(target_arch = "wasm32"))]
    key: u64,
    macro_level: std::sync::OnceLock<og_worldgen::terrain::Macro>,
    paved: std::sync::OnceLock<Result<(Pavement, Vec<Stretch>), String>>,
}

impl TerrainTiles {
    /// The tiles of `desc`, each with `halo` samples more on every side.
    pub fn new(
        desc: wire::TerrainDesc,
        heights: Option<Vec<f32>>,
        preserve: Option<Vec<f32>>,
        halo: u32,
    ) -> Result<TerrainTiles, String> {
        if halo > MAX_HALO {
            return Err(format!("halo is {halo}: at most {MAX_HALO}"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let key = {
            let mut h = og_core::hash::StableHasher::new();
            let bytes = wire::encode_value(&desc);
            h.write_u64(bytes.len() as u64);
            h.write(&bytes);
            for field in [&heights, &preserve] {
                h.write_u64(field.as_ref().map_or(u64::MAX, |f| f.len() as u64));
                for v in field.iter().flatten() {
                    h.write_u32(v.to_bits());
                }
            }
            h.write_u32(halo);
            h.finish()
        };
        let recipe = terrain_recipe(&desc, heights, preserve)?;
        let tiled = terrain_tiled(&desc, recipe)?
            .ok_or("desc.detail: og.procgen.terrainTile makes a tile of a tiled terrain")?;
        Ok(TerrainTiles {
            desc,
            tiled,
            halo,
            #[cfg(not(target_arch = "wasm32"))]
            key,
            macro_level: std::sync::OnceLock::new(),
            paved: std::sync::OnceLock::new(),
        })
    }

    /// The address of its -x, -z tile, and its tiles along x and z.
    pub fn tiles(&self) -> ([i32; 2], [u32; 2]) {
        (self.tiled.detail.first, self.tiled.detail.tiles)
    }

    /// Tile `at`, made.
    pub fn tile(&self, at: [i32; 2]) -> Result<wire::HeightmapResult, String> {
        self.make(at, &mut og_worldgen::graph::NoStore)
    }

    /// Tile `at`, read back from `disk` when it was made before: the tile
    /// whole, so its macro level is not needed; else made and kept there,
    /// with the macro level's stages.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn tile_kept(
        &self,
        at: [i32; 2],
        disk: &mut crate::DiskStore,
    ) -> Result<wire::HeightmapResult, String> {
        let mut h = og_core::hash::StableHasher::new();
        h.write_u64(self.key);
        h.write_u32(at[0] as u32);
        h.write_u32(at[1] as u32);
        let key = h.finish();
        if let Some(tile) = disk.tile(key) {
            return Ok(tile);
        }
        let tile = self.make(at, disk)?;
        disk.keep_tile(key, &tile);
        Ok(tile)
    }

    /// Tile `at`, its macro level's stages read from and kept in `store`.
    fn make(
        &self,
        at: [i32; 2],
        store: &mut dyn og_worldgen::graph::Store,
    ) -> Result<wire::HeightmapResult, String> {
        let m = match self.macro_level.get() {
            Some(m) => m,
            None => {
                let m = self.tiled.run_macro(store)?;
                self.macro_level.get_or_init(|| m)
            }
        };
        let (pavement, stretches) =
            (self.paved.get_or_init(|| self.pave(m)).as_ref()).map_err(Clone::clone)?;
        let mine: Vec<&Stretch> = stretches.iter().filter(|s| s.tiles.contains(&at)).collect();
        // A road's edge and a stone bridge reach past the tile, onto its
        // neighbours' ground: made with the tile's, and left out of its answer.
        let lattice = self.tiled.lattice();
        let own = self.tiled.region(at);
        let mut halo = self.halo;
        for s in (mine.iter()).filter(|s| !s.bridge || pavement.roads()[s.road].works.is_some()) {
            let [low, high] = pavement.footing(s);
            for k in 0..2 {
                let last = own.start[k] + i64::from(own.size[k] - 1);
                let under = own.start[k] - (low[k] / lattice.spacing[k]).floor() as i64;
                let over = (high[k] / lattice.spacing[k]).ceil() as i64 - last;
                halo = halo.max(under.max(over).max(0) as u32);
            }
        }
        let mut t = self
            .tiled
            .tile_with_halo(m, at, halo, &mut og_worldgen::graph::NoStore)?;
        let ground = Field {
            region: t.region,
            data: std::mem::take(&mut t.heights),
        };
        let stretches = (mine.iter())
            .map(|s| {
                let stone = stone(&self.desc, &m.roads[s.road]);
                self.stretch(pavement, s, Ground::new(&lattice, &ground), stone)
            })
            .collect::<Result<Vec<_>, String>>()?;
        t.heights = ground.data;
        if halo > self.halo {
            t.heights = cropped(&t.heights, t.region, self.halo);
            t.control = t.control.map(|c| {
                (c.as_chunks::<4>().0.chunks_exact(t.region.len()))
                    .flat_map(|page| cropped(page, t.region, self.halo))
                    .flatten()
                    .collect()
            });
        }
        let side = t.region.size[0];
        let tracks = pavement.tracks(&lattice, own.with_halo(self.halo));
        // Laid about the world's middle, answered from its zero, which stays
        // where it is when the world grows.
        let [x, z] = self.tiled.middle();
        let (mut sites, mut plots) = self.tiled.owned(m, at);
        let mut roads = m.roads.clone();
        for s in &mut sites {
            (s[0], s[1]) = (s[0] + x, s[1] + z);
        }
        for q in plots.iter_mut().flat_map(|p| &mut p.footprint) {
            (q[0], q[1]) = (q[0] + x, q[1] + z);
        }
        for s in roads.iter_mut().flat_map(|r| &mut r.stations) {
            (s[0], s[2]) = (s[0] + x, s[2] + z);
        }
        let out = og_worldgen::terrain::Generated {
            heights: t.heights,
            control: t.control,
            river_length: m.river_length,
            water: m.water.clone(),
            roads,
            sites,
            plots,
            cliffs: Vec::new(),
            faceless: Vec::new(),
            spots: Vec::new(),
            found: Vec::new(),
            holes: None,
            shore: None,
            scree: None,
            aprons: None,
            volumes: Vec::new(),
            volume_envelopes: Vec::new(),
        };
        let tracks = tracks.map(Vec::into_flattened);
        heightmap_result(&self.desc, side, side, self.halo, out, tracks, stretches)
    }
}

/// Laid road `r`, its lattice's zero `off` metres from where it is laid about.
fn paved(r: &og_worldgen::terrain::Road, [x, z]: [f32; 2]) -> Result<Road, String> {
    let stations: Vec<_> = (r.stations.iter())
        .map(|s| [s[0] + x, s[1], s[2] + z, s[3]].map(f64::from))
        .collect();
    let bridges = r.bridges.iter().map(|b| b.map(f64::from)).collect();
    Road::new(&stations, bridges, r.section.clone(), &r.vary, &r.lies)
        .ok_or_else(|| "a road has two stations or more".into())
}

/// Where wheels run on the roads of a terrain made whole and on the
/// `streets` laid into it, RGBA8 for each of its `columns` × `rows` samples
/// ([`Pavement::tracks`]).
pub fn tracks(
    d: &wire::TerrainDesc,
    out: &og_worldgen::terrain::Generated,
    streets: &[og_worldgen::road::Streets],
    [columns, rows]: [u32; 2],
) -> Result<Option<Vec<u8>>, String> {
    let size = [d.size.x, d.size.y];
    let roads = (out.roads.iter())
        .map(|r| paved(r, size.map(|v| v * 0.5)))
        .collect::<Result<_, _>>()?;
    let lattice = Lattice {
        spacing: [
            f64::from(size[0] / (columns - 1) as f32),
            f64::from(size[1] / (rows - 1) as f32),
        ],
    };
    let region = Region {
        start: [0, 0],
        size: [columns, rows],
        halo: 0,
    };
    let mut pavement = Pavement::new(roads);
    if !streets.is_empty() {
        let height = Field {
            region,
            data: out.heights.clone(),
        };
        for s in streets {
            for road in s
                .about(size.map(|v| f64::from(v) * 0.5))
                .laid(&lattice, &height)?
                .roads()
            {
                pavement.add(road.clone());
            }
        }
    }
    let tracks = pavement.tracks(&lattice, region);
    Ok(tracks.map(Vec::into_flattened))
}

impl TerrainTiles {
    /// The macro level's roads, from the world's zero, and their stretches.
    fn pave(&self, m: &og_worldgen::terrain::Macro) -> Result<(Pavement, Vec<Stretch>), String> {
        let [x, z] = self.tiled.middle();
        let roads = (m.roads.iter())
            .map(|r| {
                let mut road = paved(r, [x, z])?;
                if let Some(d) = stone(&self.desc, r) {
                    road.works = Some(crate::stone_works(d, &road)?);
                }
                Ok(road)
            })
            .collect::<Result<_, String>>()?;
        let pavement = Pavement::new(roads);
        let stretches = pavement.stretches(&Tiles {
            side: self.side(),
            first: self.tiled.detail.first,
            count: self.tiled.detail.tiles,
        });
        Ok((pavement, stretches))
    }

    /// Metres a tile's side along x and z.
    fn side(&self) -> [f64; 2] {
        let cells = f64::from(self.tiled.detail.samples - 1);
        self.tiled.lattice().spacing.map(|v| v * cells)
    }

    /// `s` swept over `ground`, a mesh a part, a bridge's stonework under it.
    fn stretch(
        &self,
        pavement: &Pavement,
        s: &Stretch,
        ground: Ground,
        stone: Option<&wire::StoneBridgeDesc>,
    ) -> Result<wire::RoadStretch, String> {
        let side = self.side();
        let [x, z] = [0, 1].map(|k| (f64::from(s.tiles[0][k]) * side[k]) as f32);
        let mut parts: Vec<wire::RoadPart> = Vec::new();
        for (name, mesh) in pavement.sweep(s.road, s.range, ground, &|_| Some([1.0; 2]))? {
            if mesh.indices.is_empty() {
                continue;
            }
            let k = parts
                .iter()
                .position(|p| p.name == name)
                .unwrap_or_else(|| {
                    parts.push(wire::RoadPart {
                        name,
                        mesh: Default::default(),
                        colors: None,
                    });
                    parts.len() - 1
                });
            let to = &mut parts[k].mesh;
            let first = (to.positions.len() / 3) as u32;
            to.positions.extend(
                (mesh.positions.as_chunks::<3>().0.iter()).flat_map(|p| [p[0] - x, p[1], p[2] - z]),
            );
            to.normals.extend(mesh.normals);
            to.uvs.extend(mesh.uvs);
            to.indices.extend(mesh.indices.iter().map(|i| first + i));
        }
        let mut collision = wire::BuildingShape::default();
        for wire::RoadPart { mesh, .. } in &parts {
            let first = (collision.positions.len() / 3) as u32;
            collision.positions.extend(&mesh.positions);
            (collision.indices).extend(mesh.indices.iter().map(|i| first + i));
        }
        if let Some(d) = stone.filter(|_| s.bridge) {
            let origin = [x, z].map(f64::from);
            let laid = crate::stone_bridge(d, &pavement.roads()[s.road], s.range, ground, origin)?;
            let first = (collision.positions.len() / 3) as u32;
            (collision.positions).extend(laid.collision.positions.iter().flatten());
            (collision.indices).extend(laid.collision.indices.iter().map(|i| first + i));
            for (name, m) in [
                ("stone", laid.stones),
                ("break", laid.breaks),
                ("mortar", laid.core),
            ] {
                if m.indices.is_empty() {
                    continue;
                }
                parts.push(wire::RoadPart {
                    name: name.into(),
                    colors: (!m.colors.is_empty()).then(|| m.colors.into_flattened()),
                    mesh: wire::SplineMesh {
                        positions: m.positions.into_flattened(),
                        normals: m.normals.into_flattened(),
                        uvs: m.uvs.into_flattened(),
                        indices: m.indices,
                    },
                });
            }
        }
        Ok(wire::RoadStretch {
            road: s.road as u32,
            from: s.range[0] as f32,
            to: s.range[1] as f32,
            bridge: s.bridge,
            tiles: (s.tiles.iter())
                .map(|&[x, z]| wire::TileAddress { x, z })
                .collect(),
            position: Vec3::new(x, 0.0, z),
            parts,
            collision,
        })
    }
}

/// `samples` over `region`, its halo cut down to `halo`.
fn cropped<T: Copy>(samples: &[T], region: Region, halo: u32) -> Vec<T> {
    let cut = (region.halo - halo) as usize;
    let across = region.columns();
    (cut..region.rows() - cut)
        .flat_map(|r| &samples[r * across + cut..(r + 1) * across - cut])
        .copied()
        .collect()
}

pub fn og_procgen_terrain_tile(
    desc: &[u8],
    x: i32,
    z: i32,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
    halo: Option<u32>,
) -> Result<wire::HeightmapResult, String> {
    use std::cell::RefCell;
    use std::rc::Rc;
    thread_local! {
        // The last four tiled terrains asked for, by their exact wire
        // inputs, so the tiles of one run its macro level once.
        static TERRAINS: RefCell<Vec<(u64, Rc<TerrainTiles>)>> = const { RefCell::new(Vec::new()) };
    }
    let mut h = og_core::hash::StableHasher::new();
    for part in [Some(desc), heights, preserve] {
        h.write_u64(part.map_or(u64::MAX, |b| b.len() as u64));
        h.write(part.unwrap_or_default());
    }
    let halo = halo.unwrap_or(0);
    h.write_u32(halo);
    let key = h.finish();
    let known = TERRAINS.with_borrow_mut(|c| {
        let at = c.iter().position(|(k, _)| *k == key)?;
        let entry = c.remove(at);
        c.push(entry);
        c.last().map(|(_, t)| t.clone())
    });
    let terrain = match known {
        Some(t) => t,
        None => {
            let t = Rc::new(TerrainTiles::new(
                wire::decode(Some(desc), "desc")?,
                wire::decode(heights, "heights")?,
                wire::decode(preserve, "preserve")?,
                halo,
            )?);
            TERRAINS.with_borrow_mut(|c| {
                if c.len() >= 4 {
                    c.remove(0);
                }
                c.push((key, t.clone()));
            });
            t
        }
    };
    terrain.tile([x, z])
}

pub fn og_procgen_heightmap(
    desc: Option<&[u8]>,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<wire::HeightmapResult, String> {
    let d: wire::TerrainDesc = wire::decode(desc, "desc")?;
    heightmap(&d, heights, preserve)
}

pub(crate) fn heightmap(
    d: &wire::TerrainDesc,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<wire::HeightmapResult, String> {
    let (out, columns, rows) = generate(d, heights, preserve)?;
    let tracks = tracks(d, &out, &[], [columns, rows])?;
    heightmap_result(d, columns, rows, 0, out, tracks, Vec::new())
}

fn generate(
    d: &wire::TerrainDesc,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<(og_worldgen::terrain::Generated, u32, u32), String> {
    let heights: Option<Vec<f32>> = wire::decode(heights, "heights")?;
    let preserve: Option<Vec<f32>> = wire::decode(preserve, "preserve")?;
    let recipe = terrain_recipe(d, heights, preserve)?;
    let store = &mut og_worldgen::graph::NoStore;
    let (mut out, columns, rows) = match terrain_tiled(d, recipe.clone())? {
        Some(t) => (t.run(store, &mut |_, _| {})?, t.columns(), t.rows()),
        None => (recipe.run(store, &mut |_, _| {})?, d.columns, d.rows),
    };
    let rock = sills(
        d,
        out.water.as_ref(),
        columns,
        &out.found,
        &mut out.heights,
        out.aprons.as_deref_mut(),
    )?;
    out.cliffs.extend(rock);
    age_cliffs(d, &mut out.cliffs)?;
    tint_cliffs(d, &mut out.cliffs)?;
    Ok((out, columns, rows))
}

pub fn og_procgen_basin(
    desc: Option<&[u8]>,
    heights: Option<&[u8]>,
    preserve: Option<&[u8]>,
) -> Result<wire::BasinResult, String> {
    let d = wire::decode(desc, "desc")?;
    let (mut out, columns, rows) = generate(&d, heights, preserve)?;
    let cliffs = out
        .cliffs
        .drain(..)
        .map(|c| wire::BasinCliff {
            aging: aging(&d, &c),
            tint: (!c.tint.is_empty()).then(|| c.tint.into_flattened()),
            layer: c.layer,
            bed: c.bed,
            rise: (c.rise > 0.0).then_some(c.rise),
            mesh: wire::SplineMesh {
                positions: c.positions.into_flattened(),
                normals: c.normals.into_flattened(),
                uvs: c.uvs.into_flattened(),
                indices: c.indices,
            },
        })
        .collect();
    let water = out.water.take().unwrap_or_default();
    let lakes = water
        .lakes
        .iter()
        .enumerate()
        .map(|(k, l)| {
            let (positions, indices) = water.lake_mesh(k);
            wire::BasinLake {
                level: l.level,
                area: l.area,
                depth: l.depth,
                positions: positions.into_flattened(),
                indices,
            }
        })
        .collect();
    let rivers = water
        .rivers
        .into_iter()
        .map(|r| {
            let falls = r
                .stations
                .windows(2)
                .enumerate()
                .filter_map(|(i, p)| {
                    let a = &p[0];
                    let b = &p[1];
                    let run = Vec2::new(a.x - b.x, a.z - b.z).length();
                    og_worldgen::terrain::is_fall(a.level - b.level, run).then_some(i as u32)
                })
                .collect();
            wire::BasinRiver {
                stations: r
                    .stations
                    .into_iter()
                    .flat_map(|p| {
                        [
                            p.x,
                            p.level,
                            p.z,
                            p.width,
                            p.depth,
                            p.speed,
                            p.white,
                            p.bank(),
                            p.flow,
                        ]
                    })
                    .collect(),
                falls,
                lake: r.from,
            }
        })
        .collect();
    let tracks = tracks(&d, &out, &[], [columns, rows])?;
    Ok(wire::BasinResult {
        cliffs,
        water: wire::BasinWater {
            size: d.size,
            sea: d.sea,
            rivers,
            lakes,
        },
        lake_map: water.lake_map,
        shore: out.shore.take(),
        scree: out.scree.take(),
        apron: out.aprons.take(),
        terrain: heightmap_result(&d, columns, rows, 0, out, tracks, Vec::new())?,
    })
}

/// How the roads stage that laid `r` lays its bridges in stone.
fn stone<'a>(
    d: &'a wire::TerrainDesc,
    r: &og_worldgen::terrain::Road,
) -> Option<&'a wire::StoneBridgeDesc> {
    match d.stages.get(r.step) {
        Some(wire::TerrainStage::Roads(r)) => r.stone_bridge.as_ref(),
        _ => None,
    }
}

fn surface(s: &wire::RoadSurfaceDesc) -> og_worldgen::surface::Surface {
    use og_worldgen::surface::{Near, Surface};
    Surface {
        layer: s.layer,
        parts: s.parts.clone(),
        from: s.from,
        to: s.to,
        near: match s.near {
            wire::RoadSurfaceNear::Any => Near::Any,
            wire::RoadSurfaceNear::Bridge => Near::Bridge,
            wire::RoadSurfaceNear::Ford => Near::Ford,
            wire::RoadSurfaceNear::End => Near::End,
        },
        within: s.within,
        climb: s.climb,
        share: s.share,
        length: s.length,
        fade: s.fade,
    }
}

/// A laid road on the wire.
fn terrain_road(d: &wire::TerrainDesc, r: &og_worldgen::terrain::Road) -> wire::TerrainRoad {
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
        vary: vary_wire(&r.vary),
        lies: r.lies.iter().map(|l| Vec2::new(l[0], l[1])).collect(),
        beside: r.lies.iter().map(|l| Vec2::new(l[2], l[3])).collect(),
        stone_bridge: stone(d, r).cloned(),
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
        roads: out.roads.iter().map(|r| terrain_road(d, r)).collect(),
    }
}

/// The cliffs stage a face is of.
fn cliffs_stage(d: &wire::TerrainDesc, stage: Option<usize>) -> Option<&wire::CliffsDesc> {
    (d.stages.iter())
        .filter_map(|s| match s {
            wire::TerrainStage::Cliffs(c) => Some(c),
            _ => None,
        })
        .nth(stage?)
}

/// The weathering of the cliffs stage a face is of, if it says any.
fn weathered(d: &wire::TerrainDesc, stage: Option<usize>) -> Option<&wire::CliffWeatheringDesc> {
    cliffs_stage(d, stage)?.weathering.as_ref()
}

/// Colours the `faces` by the rocks their stages say their beds are of.
pub fn tint_cliffs(
    d: &wire::TerrainDesc,
    faces: &mut [og_worldgen::cliffs::CliffMesh],
) -> Result<(), String> {
    let unit = |h: u64| og_core::hash::unit24_of64(og_core::hash::mix64(h));
    let salt = og_core::hash::mix64(u64::from(d.seed) ^ 0x70c5);
    for m in faces {
        let Some(rocks) = cliffs_stage(d, m.stage).and_then(|c| c.rocks.as_ref()) else {
            continue;
        };
        let all: f32 = rocks.iter().map(|r| r.share).sum();
        let sound = |r: &wire::CliffRockDesc| {
            let c = [r.color.r, r.color.g, r.color.b];
            c.iter().all(|v| (0.0..=1.99).contains(v)) && (0.0..=1e3).contains(&r.share)
        };
        if rocks.len() > 16 || !rocks.iter().all(sound) || all <= 0.0 {
            return Err(
                "cliffs: rocks are 1 to 16, their colors 0 to 1.99, their shares 0 to 1000 and not all 0"
                    .into(),
            );
        }
        let of = |bed: i32| {
            // Beds are laid down in runs of one rock with others between them.
            let own = salt ^ u64::from(bed.cast_unsigned());
            let run = salt.rotate_left(17) ^ u64::from(bed.div_euclid(4).cast_unsigned());
            let pick = if unit(own ^ 1 << 40) < 0.45 { own } else { run };
            let mut left = unit(pick ^ 2 << 40) * all;
            let rock = rocks.iter().find(|r| {
                left -= r.share;
                left < 0.0
            });
            let c = &rock.or(rocks.last()).expect("checked above").color;
            // No two beds are quite alike.
            let tone = 128.0 * (0.86 + 0.28 * unit(own ^ 3 << 40));
            [c.r, c.g, c.b].map(|v| (v * tone).round().min(255.0) as u8)
        };
        m.tint = m.beds.iter().map(|&bed| of(bed)).collect();
    }
    Ok(())
}

/// Ages the `faces` whose stages say how.
pub fn age_cliffs(
    d: &wire::TerrainDesc,
    faces: &mut [og_worldgen::cliffs::CliffMesh],
) -> Result<(), String> {
    use og_worldgen::cliffs::ageing::{Ageing, age};
    let each: Vec<usize> = (0..faces.len()).collect();
    let aged = og_lanes::map(og_lanes::Site::Worldgen, &each, 1, |&k| {
        let m = &faces[k];
        let Some(w) = weathered(d, m.stage) else {
            return Ok(Vec::new());
        };
        for (name, value, low, high) in [
            ("years", w.years, 0.0, 1e4),
            ("latitude", w.latitude, -90.0, 90.0),
            ("azimuth", w.azimuth, -1e4, 1e4),
            ("rain", w.rain, 0.0, 1.0),
            ("slant.x", w.slant.x, -20.0, 20.0),
            ("slant.y", w.slant.y, -20.0, 20.0),
            ("seep", w.seep, 0.0, 1.0),
            ("fadeYears", w.fade_years, 0.0, 1e9),
            ("stainYears", w.stain_years, 0.0, 1e9),
            ("mossYears", w.moss_years, 0.0, 1e9),
            ("mossCover", w.moss_cover, 0.0, 1.0),
            ("patch", w.patch, 0.01, 1e3),
            ("patchiness", w.patchiness, 0.0, 1.0),
        ] {
            if !(low..=high).contains(&value) {
                return Err(format!(
                    "cliffs: weathering.{name} is {value}; it goes from {low} to {high}"
                ));
            }
        }
        age(
            m,
            faces.get(k + 1).filter(|g| g.ground),
            &Ageing {
                seep: w.seep,
                weathering: og_worldgen::weathering::Weathering {
                    seed: d.seed,
                    years: w.years,
                    latitude: w.latitude,
                    azimuth: w.azimuth,
                    rain: w.rain,
                    slant: w.slant,
                    ground: 0.0,
                    splash: 0.0,
                    fade: w.fade_years,
                    rust: 0.0,
                    stain: w.stain_years,
                    moss: w.moss_years,
                    moss_cover: w.moss_cover,
                    // Its material cuts the patches.
                    patch: 1.0,
                    patchiness: 0.0,
                },
            },
        )
        .ok_or_else(|| "cliffs: a face is too large to weather".to_string())
    });
    for (m, aged) in faces.iter_mut().zip(aged) {
        m.aged = aged?;
    }
    Ok(())
}

/// How the face `m` has aged and how that looks.
pub fn aging(
    d: &wire::TerrainDesc,
    m: &og_worldgen::cliffs::CliffMesh,
) -> Option<wire::CliffAging> {
    let w = weathered(d, m.stage).filter(|_| !m.aged.is_empty())?;
    Some(wire::CliffAging {
        amounts: m.aged.as_flattened().to_vec(),
        patch: w.patch,
        patchiness: w.patchiness,
        fade: w.fade.clone(),
        stain: w.stain.clone(),
        moss: w.moss.clone(),
    })
}

fn edge(e: &wire::TerrainEdgeDesc) -> og_worldgen::terrain::Edge {
    use og_core::bounds::Form;
    og_worldgen::terrain::Edge {
        form: match e.shape {
            wire::BoundsShape::Box => Form::Box,
            wire::BoundsShape::Ellipse => Form::Ellipse,
            wire::BoundsShape::Polygon => Form::Polygon,
        },
        min: e.min.map(|v| [v.x, v.y]),
        max: e.max.map(|v| [v.x, v.y]),
        corners: e.corners.iter().flat_map(|c| [c.x, c.y]).collect(),
        height: e.height,
        keep: e.keep,
        width: e.width,
        wander: e.wander,
        wavelength: e.wavelength,
    }
}

/// A cliffs stage's rock and how it stands, in beds as they are `laid`.
fn cliffs(
    d: &wire::TerrainDesc,
    c: &wire::CliffsDesc,
    laid: og_worldgen::strata::Strata,
) -> og_worldgen::cliffs::Cliffs {
    og_worldgen::cliffs::Cliffs {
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
        ledges: c.ledges.as_ref().map(|l| og_worldgen::cliffs::Ledges {
            slope: l.slope,
            rise: l.rise,
            fallen: l.fallen,
            reach: l.reach,
            fill: l.fill,
        }),
        rock: og_worldgen::cliffs::Rock {
            fracture: c.fracture,
            disorder: c.disorder,
            wear: c.wear,
            lamina: c.lamina,
            etch: c.etch,
            swell: c.swell,
            contrast: c.contrast,
        },
        strata: laid,
        seed: d.seed,
    }
}

/// The layer the materials paint a rock wall with: of those that reach ground
/// this steep for its slope, the one of most weight.
fn wall_layer(d: &wire::TerrainDesc) -> Option<u32> {
    const WALL: f32 = 75.0;
    let rules = (d.stages.iter().rev()).find_map(|s| match s {
        wire::TerrainStage::Materials(m) => Some(&m.rules),
        _ => None,
    })?;
    let holds = |b: &wire::MaterialBand| {
        !matches!(b.input, wire::MaterialInput::Slope) || (b.min..=b.max).contains(&WALL)
    };
    (rules.iter())
        .filter(|r| r.weight > 0.0 && r.bands.iter().all(holds))
        .max_by(|a, b| a.weight.total_cmp(&b.weight))
        .map(|r| r.layer)
}

/// A water stage as `og-worldgen` takes it.
pub fn terrain_water(w: &wire::TerrainWaterDesc) -> og_worldgen::terrain::Water {
    og_worldgen::terrain::Water {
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
        falls: (w.falls.iter())
            .map(|f| og_worldgen::terrain::Fall {
                at: [f.at.x, f.at.y],
                width: f.width,
            })
            .collect(),
    }
}

/// A caves stage's caves.
fn caves(d: &wire::TerrainDesc, c: &wire::TerrainCavesDesc) -> Vec<og_worldgen::caves::Plan> {
    let one = [wire::TerrainCave::default()];
    let all = if c.caves.is_empty() {
        &one[..]
    } else {
        &c.caves[..]
    };
    (all.iter().enumerate())
        .map(|(k, c)| {
            // Beds and dripstone by the rock.
            let (bed, relief, drip): (f32, f32, f32) = match c.rock {
                wire::CaveRock::Limestone => (0.75, 0.42, 1.25 * c.damp),
                wire::CaveRock::Sandstone => (1.5, 0.3, 0.0),
            };
            og_worldgen::caves::Plan {
                seed: d.seed ^ (k as u32) << 20,
                mouth: c.mouth.as_ref().map(|m| Vec2::new(m.x, m.y)),
                heading: c.heading,
                width: c.width,
                height: c.height,
                rooms: c.rooms,
                room: c.room,
                fall: c.fall,
                bed,
                relief,
                drip: drip.min(1.0),
                shafts: c.shafts,
                rock: c.layer.or_else(|| wall_layer(d)),
                floor: c.floor.or(c.layer).or_else(|| wall_layer(d)),
            }
        })
        .collect()
}

/// The bedrock under a generated terrain's rivers' steps and falls, for
/// its water stage's `rock` layer: one line of keystones across each drop
/// of the course (in the lattice's frame, as the cliffs' faces).
///
/// A step-pool channel's steps are its keystones: boulders and bedrock
/// ribs wedged across the channel that the water spills over, some standing
/// proud of it (Chin 1989; Church & Zimmermann 2007). Each riser of the
/// course that drops [`SILL_DROP`] or more at a slope of [`SILL_SLOPE`] or
/// steeper gets a line of fractured blocks with their downstream faces at
/// its lip, their tops jittered about the bed from half the water's depth
/// under it to almost its depth over it, embedded past the bed of the pool
/// below. A fall's lip (`og_worldgen::terrain::is_fall`: half a metre or
/// more, steeper than 45°) exposes a jointed headwall with a split crest, and
/// `heights` step down behind its rock on the banks, or their ramp from one
/// sample to the next would stand out through it. The headwall is of the rock
/// of the first cliffs stage whose mask holds its lip by half, read as that
/// stage read it: on `found`, the ground each one with a mask found. Its
/// talus joins `aprons`.
pub fn sills(
    d: &og_api::wire::TerrainDesc,
    waters: Option<&og_worldgen::terrain::Waters>,
    columns: u32,
    found: &[Vec<f32>],
    heights: &mut [f32],
    mut aprons: Option<&mut [f32]>,
) -> Result<Vec<og_worldgen::cliffs::CliffMesh>, String> {
    use og_core::glam::{DVec3, Mat3, Quat, Vec2, Vec3};
    let layer = d.stages.iter().find_map(|s| match s {
        og_api::wire::TerrainStage::Water(w) => w.rock,
        _ => None,
    });
    let (Some(layer), Some(waters)) = (layer, waters) else {
        return Ok(Vec::new());
    };
    if layer as usize >= og_render_data::MAX_TERRAIN_LAYERS {
        return Err(format!("water: rock is a layer, 0 to 15; got {layer}"));
    }
    let unit = |h: u64| og_core::hash::unit24_of64(og_core::hash::mix64(h));
    let sample = crate::riparian::sampler(columns, d.size);
    let mut out = Vec::new();
    let rows = heights.len() as u32 / columns;
    let cell = Vec2::new(
        d.size.x / (columns - 1) as f32,
        d.size.y / (rows - 1) as f32,
    );
    let lattice = og_worldgen::Lattice {
        spacing: cell.to_array().map(f64::from),
    };
    let region = og_worldgen::Region {
        start: [0, 0],
        size: [columns, rows],
        halo: 0,
    };
    let middle = [d.size.x, d.size.y].map(|v| 0.5 * f64::from(v));
    let laid = strata(d, corner(d));
    // The rock of a terrain without cliffs.
    let plain = wire::CliffsDesc {
        relief: 0.52,
        bed: 0.58,
        hard: 0.72,
        joint: 1.15,
        ..Default::default()
    };
    let plain = cliffs(d, &plain, laid);
    let mut found = found.iter();
    let rocks = (d.stages.iter())
        .filter_map(|s| match s {
            wire::TerrainStage::Cliffs(c) => Some(c),
            _ => None,
        })
        .map(|c| {
            let Some(mask) = &c.mask else {
                return Ok((cliffs(d, c, laid), None));
            };
            let data = found.next().ok_or("a cliffs stage's ground is missing")?;
            let ground = og_worldgen::Field {
                region,
                data: data.clone(),
            };
            let mask = crate::edit::edit_mask(mask);
            Ok((
                cliffs(d, c, laid),
                Some(mask.over(&lattice, middle, &ground)),
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let rock_at = |q: Vec2| {
        let at = (q / cell).round().max(Vec2::ZERO).as_uvec2();
        let [c, r] = [at.x.min(columns - 1), at.y.min(rows - 1)].map(|v| v as usize);
        (rocks.iter().enumerate())
            .find(|(_, (_, mask))| mask.as_ref().is_none_or(|m| m.at(c, r) >= 0.5))
            .map_or((plain, None), |(stage, of)| (of.0, Some(stage)))
    };
    let mut under: Vec<(Vec3, usize, usize)> = Vec::new();
    let mut feet = Vec::new();
    for (r, line) in waters.rivers.iter().enumerate() {
        for (i, w) in line.stations.windows(2).enumerate() {
            let (a, b) = (&w[0], &w[1]);
            let drop = a.level - b.level;
            let t = Vec2::new(b.x - a.x, b.z - a.z);
            let run = t.length();
            let fall = og_worldgen::terrain::is_fall(drop, run);
            if fall {
                let salt = og_core::hash::mix64((r as u64) << 32 | i as u64);
                let (of, stage) = rock_at(Vec2::new(a.x, a.z));
                let (mesh, rock) = og_worldgen::cliffs::headwall(
                    a,
                    b,
                    layer,
                    &of,
                    stage.is_some(),
                    d.seed ^ salt as u32,
                    cell.max_element(),
                    |q| sample(q, heights).0,
                );
                feet.push((out.len(), of.talus, r));
                out.push(og_worldgen::cliffs::CliffMesh { stage, ..mesh });
                under.extend(rock.into_iter().map(|q| (q, i, r)));
                continue;
            }
            if drop < SILL_DROP || drop < SILL_SLOPE * run {
                continue;
            }
            let t = t.normalize_or(Vec2::X);
            let turn = Quat::from_mat3(&Mat3::from_cols(
                Vec3::new(t.y, 0., -t.x),
                Vec3::Y,
                Vec3::new(t.x, 0., t.y),
            ));
            let across = Vec2::new(-t.y, t.x);
            let bed = a.level - a.depth;
            let bottom = b.level - b.depth - 0.3;
            let reach = 0.5 * a.width + 0.6;
            let key = |k: u64, n: u64| {
                (r as u64) << 40 ^ (i as u64) << 16 ^ k << 4 ^ n ^ u64::from(d.seed) << 48
            };
            // Blocks a little wider than the drop is tall, half a metre at
            // the least and two and a half at the most.
            let span = (1.2 * drop + 0.5).clamp(0.6, 2.5);
            let n = ((2.0 * reach / span).ceil() as usize).max(1);
            let span = 2.0 * reach / n as f32;
            for k in 0..n as u64 {
                let j = |m: u64| unit(key(k, m));
                let top = bed + a.depth * (-0.5 + 1.4 * j(1));
                let tall = (top - bottom).max(0.2);
                let long = (0.8 * tall).clamp(0.5, 2.5) * (0.8 + 0.4 * j(2));
                let wide = span * (1.05 + 0.25 * j(3));
                let off = (k as f32 + 0.5) * span - reach + (j(4) - 0.5) * 0.2 * span;
                let rock = og_shape::generators::rock::Rock {
                    size: DVec3::new(f64::from(wide), f64::from(tall) * 1.15, f64::from(long)),
                    seed: (key(k, 5) ^ key(k, 5) >> 32) as u32,
                    facets: 12,
                    anisotropy: 0.55,
                    dip: f64::from(j(6) - 0.5) * 0.25,
                    strike: f64::from(j(7)) * std::f64::consts::TAU,
                    ledges: 1,
                    chips: 6,
                    detail: 2,
                    ..Default::default()
                };
                let mesh = og_shape::generators::rock::rock(&rock)?;
                // Its local x across the channel and z down it, its
                // downstream face at the lip, its base under the pool's bed.
                let at = Vec2::new(a.x, a.z) + across * off - t * (0.5 * long - 0.05);
                let shift = Vec3::new(at.x, bottom, at.y);
                out.push(og_worldgen::cliffs::CliffMesh {
                    positions: mesh
                        .positions
                        .iter()
                        .map(|p| (turn * Vec3::from(*p) + shift).to_array())
                        .collect(),
                    normals: mesh
                        .normals
                        .iter()
                        .map(|n| (turn * Vec3::from(*n)).to_array())
                        .collect(),
                    uvs: mesh.uvs.clone(),
                    indices: mesh.indices.clone(),
                    layer: Some(layer),
                    bed: 0.4,
                    ..Default::default()
                });
            }
        }
    }
    // Where the ground stands out through that rock, the highest samples it
    // is drawn between go down to it, one after another.
    for (q, i, r) in under {
        let w = &waters.rivers[r].stations[i..];
        let (a, flow) = (&w[0], Vec2::new(w[1].x - w[0].x, w[1].z - w[0].z));
        let at = Vec2::new(q.x, q.z);
        let [c, z] = (at / cell).to_array().map(|v| v.max(0.) as u32);
        let (c, z) = (c.min(columns - 2), z.min(rows - 2));
        let mut corners = [(c, z), (c + 1, z), (c, z + 1), (c + 1, z + 1)].to_vec();
        // The bed above the lip stays the water's.
        corners.retain(|&(c, z)| {
            let from = Vec2::new(c as f32, z as f32) * cell - Vec2::new(a.x, a.z);
            from.dot(flow) >= 0. || from.perp_dot(flow).abs() >= 0.5 * a.width * flow.length()
        });
        let index = |&(c, z): &(u32, u32)| (z * columns + c) as usize;
        corners.sort_by(|a, b| heights[index(a)].total_cmp(&heights[index(b)]));
        while let Some(k) = corners.pop() {
            if sample(at, heights).0 <= q.y {
                break;
            }
            let k = index(&k);
            heights[k] = heights[k].min(q.y);
        }
    }
    // What a fall's wall sheds lies on its banks as it does under a cliff,
    // but the banks keep their shape and the river carries off its own share.
    if let Some(aprons) = &mut aprons {
        for (wall, talus, r) in feet.into_iter().filter(|f| f.1 > 0.) {
            let mut tops = std::collections::BTreeMap::<(u32, u32), f32>::new();
            for &[x, y, z] in &out[wall].positions {
                let at = (Vec2::new(x, z) / cell).round().max(Vec2::ZERO);
                let at = ((at.x as u32).min(columns - 1), (at.y as u32).min(rows - 1));
                let top = tops.entry(at).or_insert(y);
                *top = top.max(y);
            }
            let river: Vec<_> = (waters.rivers[r].stations.iter())
                .map(|p| (Vec2::new(p.x, p.z), 0.5 * p.width))
                .collect();
            let repose = og_worldgen::cliffs::TALUS.to_radians();
            let (sin, cos) = og_core::math::sin_cos(repose);
            let foot = |top: f32, ground: f32| talus * (top - ground) * cos / sin;
            let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
            for (&(c, z), &top) in &tops {
                let [across, down] = (Vec2::splat(foot(top, low)) / cell)
                    .ceil()
                    .to_array()
                    .map(|v| v.max(0.) as u32);
                for j in z.saturating_sub(down)..=(z + down).min(rows - 1) {
                    for i in c.saturating_sub(across)..=(c + across).min(columns - 1) {
                        let k = (j * columns + i) as usize;
                        // Not on the hill the wall holds up.
                        if top - heights[k] < 1. {
                            continue;
                        }
                        let at = Vec2::new(i as f32, j as f32) * cell;
                        let far =
                            (Vec2::new(i.abs_diff(c) as f32, j.abs_diff(z) as f32) * cell).length();
                        let share = 1. - smoothstep(0.55, 1., far / foot(top, heights[k]));
                        if share <= aprons[k] {
                            continue;
                        }
                        let dry = river
                            .windows(2)
                            .map(|w| {
                                let along = w[1].0 - w[0].0;
                                let t = ((at - w[0].0).dot(along)
                                    / along.length_squared().max(1e-6))
                                .clamp(0., 1.);
                                (at - w[0].0 - along * t).length() - w[0].1.max(w[1].1)
                            })
                            .fold(f32::INFINITY, f32::min);
                        aprons[k] = aprons[k].max(share * smoothstep(0., 0.6, dry));
                    }
                }
            }
        }
    }
    Ok(out)
}

/// The least drop, and the least slope, of a course's riser that gets
/// keystones: a tenth of a metre at 1 in 4 (a step-pool's riser runs
/// 1.5 times its height, `og_worldgen`'s `step_pools`).
const SILL_DROP: f32 = 0.1;
const SILL_SLOPE: f32 = 0.25;

/// How a terrain layer's ground gives, and how what is pressed is drawn: what
/// `d` says, and for the rest what ground it is.
pub fn soft_ground(
    ground: Option<wire::TerrainGround>,
    d: &wire::TerrainSoftDesc,
) -> (og_render_data::SoftGround, og_render_data::PressedLook) {
    use wire::TerrainGround as Ground;
    // Depth, firmness, rim, print, clods, slope, dark, gloss, dust.
    let own = match ground {
        Some(Ground::Snow) => [0.24, 230.0, 0.3, 1.0, 0.03, 65.0, 0.1, 0.12, 1.0],
        Some(Ground::Mud) => [0.18, 260.0, 0.5, 0.4, 0.12, 65.0, 0.4, 0.85, 0.0],
        Some(Ground::Sand) => [0.1, 200.0, 0.35, 0.15, 0.01, 34.0, 0.08, 0.0, 0.7],
        Some(Ground::Dirt) => [0.08, 330.0, 0.7, 0.06, 0.05, 65.0, 0.14, 0.0, 1.0],
        None => [0.0, 150.0, 0.3, 1.0, 0.04, 65.0, 0.25, 0.0, 0.0],
    };
    let [depth, firmness, rim, print, clods, slope, dark, gloss, dust] = own;
    let soft = og_render_data::SoftGround {
        depth: d.depth.unwrap_or(depth).clamp(0.0, 2.0),
        firmness: d.firmness.unwrap_or(firmness).max(0.1),
        rim: d.rim.unwrap_or(rim).clamp(0.0, 2.0),
        recovery: d.recovery.unwrap_or(0.0).max(0.0),
        print: d.print.unwrap_or(print).clamp(0.0, 1.0),
        clods: d.clods.unwrap_or(clods).clamp(0.0, 0.25),
        slope: d.slope.unwrap_or(slope).clamp(15.0, 80.0),
        dust: d.dust.unwrap_or(dust).clamp(0.0, 1.0),
        powder: matches!(ground, Some(Ground::Snow)),
    };
    let pressed = og_render_data::PressedLook {
        dark: d.dark.unwrap_or(dark).clamp(-1.0, 1.0),
        gloss: d.gloss.unwrap_or(gloss).clamp(0.0, 1.0),
    };
    (soft, pressed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_worldgen::terrain::{Bank, Reach, RiverPoint, Waters};

    /// A fall's wall is of the rock of the first cliffs stage whose mask holds
    /// its lip, and of the default rock without one.
    #[test]
    fn a_falls_wall_is_of_the_rock_its_cliffs_stage_describes() {
        // A river that falls 5 m at x = 14 of 24, in a terrain 0.5 m a sample.
        let columns = 49;
        let heights: Vec<f32> = (0..columns * columns)
            .map(|i| if i % columns > 28 { 0.0 } else { 6.0 })
            .collect();
        let above = RiverPoint {
            x: 14.0,
            z: 12.0,
            level: 5.0,
            width: 2.0,
            depth: 0.5,
            banks: [Bank {
                run: 3.0,
                rise: 1.0,
            }; 2],
            ..Default::default()
        };
        let below = RiverPoint {
            x: 16.0,
            level: 0.0,
            ..above
        };
        let waters = Waters {
            rivers: vec![Reach {
                stations: vec![above, below],
                ..Default::default()
            }],
            ..Default::default()
        };
        // The ground its cliffs stages found: a ramp down across the lip.
        let found: Vec<f32> = (0..columns * columns)
            .map(|i| (17.0 - 0.5 * (i % columns) as f32).clamp(0.0, 6.0))
            .collect();
        let wall = |stages: Vec<wire::CliffsDesc>| {
            let masked = stages.iter().filter(|c| c.mask.is_some()).count();
            let found = vec![found.clone(); masked];
            let water = wire::TerrainWaterDesc {
                rock: Some(3),
                ..Default::default()
            };
            let d = wire::TerrainDesc {
                size: Vec2::splat(24.0),
                stages: std::iter::once(wire::TerrainStage::Water(water))
                    .chain(stages.into_iter().map(wire::TerrainStage::Cliffs))
                    .collect(),
                ..Default::default()
            };
            let mut walls = sills(
                &d,
                Some(&waters),
                columns,
                &found,
                &mut heights.clone(),
                None,
            )
            .unwrap();
            // Its rock alone, whichever stage gave it.
            walls.iter_mut().for_each(|m| m.stage = None);
            walls
        };
        // The rock of a terrain without cliffs, but for its etch.
        let etched = |etch: f32, x: Option<f32>| wire::CliffsDesc {
            relief: 0.52,
            bed: 0.58,
            hard: 0.72,
            joint: 1.15,
            // Higher than the fall, so none stands beside it.
            height: 8.0,
            etch,
            // Within 3 m of a place on the river, from the terrain's middle.
            mask: x.map(|x| wire::EditMaskDesc {
                areas: vec![wire::EditShape {
                    centre: Vec2::new(x, 0.0),
                    radius: 3.0,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let plain = wall(vec![]);
        let deep = wall(vec![etched(0.8, None)]);
        assert_eq!(plain.len(), 1);
        assert!(plain != deep, "the author's number does not reach the wall");
        assert!(wall(vec![etched(0.3, None)]) == plain);
        // The lip lies 2 m from the middle, so a mask 9 m off leaves it out.
        assert!(wall(vec![etched(0.0, Some(-9.0)), etched(0.8, None)]) == deep);
        assert!(wall(vec![etched(0.0, Some(-9.0))]) == plain);
        assert!(wall(vec![etched(0.8, Some(2.0)), etched(0.0, None)]) == deep);
        // The stage found a slope of 45 degrees where it cut the scarp, so a
        // mask up to 70 holds the lip and one from 70 does not.
        let sloped = |min: f32, max: f32| wire::CliffsDesc {
            mask: Some(wire::EditMaskDesc {
                min_slope: min,
                max_slope: max,
                ..Default::default()
            }),
            ..etched(0.8, None)
        };
        assert!(wall(vec![sloped(0.0, 70.0)]) == deep);
        assert!(wall(vec![sloped(70.0, 90.0)]) == plain);
    }
}
