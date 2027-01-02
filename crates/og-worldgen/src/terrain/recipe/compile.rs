use super::*;

impl Recipe {
    /// The stage graph: one node per step (materials: one node writing
    /// every control page).
    pub fn graph(&self) -> Result<(Graph, Outputs), String> {
        let mut g = Graph::new();
        let size = self.extent();
        let source = match &self.source {
            Source::Noise(n) => g.add(NoiseStage { noise: *n, size }, &[])?,
            Source::Heights(h) => {
                if h.len() as u64 != u64::from(self.columns) * u64::from(self.rows) {
                    return Err("heights: needs columns × rows samples".into());
                }
                g.add(
                    HeightsStage {
                        heights: h.clone(),
                        size: [self.columns, self.rows],
                    },
                    &[],
                )?
            }
        };
        let original = g.port(source, "heights")?;
        let mut heights = original;
        // The drainage of a heights port, routed once per port: what reads
        // drainage reads the ground it stands on, never a stale route.
        let mut routed: Vec<(Port, [Port; 4])> = Vec::new();
        let mut flow_of = |g: &mut Graph, h: Port| -> Result<[Port; 4], String> {
            if let Some((_, f)) = routed.iter().find(|(p, _)| *p == h) {
                return Ok(*f);
            }
            let at = g.add(FlowStage { sea: self.sea }, &[h])?;
            let f = [
                g.port(at, "downstream")?,
                g.port(at, "order")?,
                g.port(at, "gathered")?,
                g.port(at, "filled")?,
            ];
            routed.push((h, f));
            Ok(f)
        };
        let mut water = None;
        let mut shore = None;
        // The control map under the overlay: given, or the latest materials'.
        let mut control = Vec::new();
        // What roads, plots and edits paint over it, composed in step order:
        // pages of premultiplied layer weights whose sum is how much of the
        // control map under them each sample replaces ([`compose`]).
        let mut overlay: Vec<Port> = Vec::new();
        if let Some(c) = &self.control {
            let page = self.columns as usize * self.rows as usize * 4;
            let pages = c.len() / page;
            if pages == 0 || pages > PAGES.len() || c.len() % page != 0 {
                return Err("control: needs 1 to 4 pages of columns × rows × 4 bytes".into());
            }
            let at = g.add(
                ControlStage {
                    data: c.clone(),
                    pages,
                    size: [self.columns, self.rows],
                },
                &[],
            )?;
            control.extend((0..pages).map(|slot| Port { node: at, slot }));
        }
        let mut holes = match &self.holes {
            Some(h) => {
                let at = g.add(
                    HolesStage {
                        data: h.clone(),
                        size: [self.columns - 1, self.rows - 1],
                    },
                    &[],
                )?;
                Some(g.port(at, "holes")?)
            }
            None => None,
        };
        let mut lengths = Vec::new();
        let mut roads = Vec::new();
        let mut sites = Vec::new();
        let mut plots = Vec::new();
        let mut cliffs = Vec::new();
        let mut volumes = Vec::new();
        let mut caves = Vec::new();
        // Every roads and streets step's weight so far, as one.
        let mut corridor: Option<Port> = None;
        // The ground the latest cliffs step left, the one it found its cliffs
        // on and the samples taken so far.
        let mut cut: Option<[Port; 3]> = None;
        // The latest roads step's blocked field, lines and sites.
        let mut laid: Option<[Port; 3]> = None;
        let mut landmarks = Vec::new();
        // The latest thermal step's scree.
        let mut scree: Option<Port> = None;
        let mut ridges = None;
        // How far each edge step levelled the ground.
        let mut levelled = Vec::new();
        // Every cliffs step's aprons.
        let mut aprons: Vec<Port> = Vec::new();
        // The ground each cliffs step with a mask reads it on.
        let mut masked: Vec<Port> = Vec::new();
        // The slope of the cliffs whose look the materials decide.
        let mut walls: Option<Port> = None;
        // The latest slopes step's bare rock and how coarse its scree lies.
        let mut weathered: Option<[Port; 2]> = None;
        let sea = self.sea;
        let lattice = self.lattice();
        // Edits are metres about the terrain's centre.
        let centre = [
            f64::from(self.columns - 1) * lattice.spacing[0] * 0.5,
            f64::from(self.rows - 1) * lattice.spacing[1] * 0.5,
        ];
        for (k, step) in self.steps.iter().enumerate() {
            let node = match step {
                Step::Erosion(e) => g.add(ErosionStage(Fluvial { sea, ..*e }), &[heights])?,
                Step::Gullies(filter) => {
                    let at = g.add(*filter, &[heights])?;
                    ridges = Some(g.port(at, "ridges")?);
                    at
                }
                Step::Thermal(t) => {
                    let at = g.add(ThermalStage(*t), &[heights])?;
                    scree = Some(g.port(at, "scree")?);
                    at
                }
                Step::Terraces {
                    base,
                    step,
                    blend,
                    run,
                } => g.add(
                    TerracesStage {
                        base: *base,
                        step: *step,
                        blend: *blend,
                        run: *run,
                    },
                    &[heights],
                )?,
                Step::Dunes(d) => {
                    let stage = dunes::DunesStage {
                        dunes: d.clone(),
                        origin: centre,
                    };
                    let at = g.add(stage, &[heights])?;
                    if let Some(l) = d.layer {
                        let sand = g.port(at, "sand")?;
                        overlay = paint_step(&mut g, sand, l, &overlay)?;
                    }
                    at
                }
                Step::Beach(b) => {
                    let stage = beach::BeachStage {
                        beach: b.clone(),
                        sea: sea.ok_or("beach: needs the sea level")?,
                        origin: centre,
                    };
                    let at = g.add(stage, &[heights])?;
                    if let Some(l) = b.layer {
                        let sand = g.port(at, "sand")?;
                        overlay = paint_step(&mut g, sand, l, &overlay)?;
                    }
                    at
                }
                Step::Shore { width } => {
                    let sea = sea.ok_or("shore: needs the sea level")?;
                    g.add(ShoreStage { sea, width: *width }, &[heights])?
                }
                Step::Water(w) => {
                    let at = g.add(
                        WaterStage {
                            sea,
                            water: w.clone(),
                        },
                        &[heights],
                    )?;
                    lengths.push(g.port(at, "length")?);
                    water = Some([
                        g.port(at, "rivers")?,
                        g.port(at, "lakes")?,
                        g.port(at, "lakemap")?,
                    ]);
                    shore = Some(g.port(at, "shore")?);
                    at
                }
                Step::Clamp(range) => g.add(ClampStage(*range), &[heights])?,
                Step::Edge(e) => {
                    let stage = edge::EdgeStage {
                        edge: e.clone(),
                        origin: centre,
                        size,
                    };
                    let at = g.add(stage, &[heights])?;
                    levelled.push(g.port(at, "levelled")?);
                    at
                }
                Step::Volumes(v) => {
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let shift3 = |p: [f64; 3]| [p[0] + half[0], p[1], p[2] + half[1]];
                    let shifted: Vec<crate::volume::Volume> = v
                        .volumes
                        .iter()
                        .map(|vol| match vol {
                            crate::volume::Volume::Tunnel(t) => {
                                let mut t = t.clone();
                                t.points = t.points.into_iter().map(shift3).collect();
                                crate::volume::Volume::Tunnel(t)
                            }
                            crate::volume::Volume::Cave(c) => {
                                let mut c = c.clone();
                                c.min = shift3(c.min);
                                c.max = shift3(c.max);
                                crate::volume::Volume::Cave(c)
                            }
                            crate::volume::Volume::Arch(a) => {
                                let mut a = a.clone();
                                a.from = shift3(a.from);
                                a.to = shift3(a.to);
                                crate::volume::Volume::Arch(a)
                            }
                        })
                        .collect();
                    let stage = crate::volume::Volumes {
                        volumes: shifted,
                        subdivide: v.subdivide,
                        step: v.step,
                    };
                    let at = g.add(stage, &[heights])?;
                    let vol_holes = g.port(at, "holes")?;
                    let vol_mesh = g.port(at, "mesh")?;
                    holes = Some(match holes {
                        Some(prev) => {
                            let merged = g.add(HolesOrStage, &[prev, vol_holes])?;
                            g.port(merged, "holes")?
                        }
                        None => vol_holes,
                    });
                    volumes.push(vol_mesh);
                    continue;
                }
                Step::Caves(plans) => {
                    for p in plans {
                        let middle = og_core::glam::Vec2::from(size) * 0.5;
                        let plan = crate::caves::Plan {
                            mouth: p.mouth.map(|m| m + middle),
                            ..*p
                        };
                        let at = g.add(crate::caves::CaveStage(plan), &[heights])?;
                        let cut = g.port(at, "holes")?;
                        holes = Some(match holes {
                            Some(prev) => {
                                let merged = g.add(HolesOrStage, &[prev, cut])?;
                                g.port(merged, "holes")?
                            }
                            None => cut,
                        });
                        caves.push([
                            g.port(at, "vertices")?,
                            g.port(at, "triangles")?,
                            g.port(at, "meshes")?,
                            g.port(at, "spots")?,
                        ]);
                        heights = g.port(at, "heights")?;
                        let wall = g.port(at, "wall")?;
                        walls = Some(union(&mut g, walls, wall)?);
                    }
                    continue;
                }
                Step::Cliffs(c, mask) => {
                    let mut inputs = vec![heights];
                    let before = cut.filter(|c| c[0] == heights);
                    inputs.extend(before.iter().flat_map(|c| &c[1..]));
                    inputs.extend(shore);
                    inputs.extend(corridor);
                    let stage = CliffsStage {
                        cliffs: *c,
                        mask: mask.clone(),
                        origin: [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5],
                        follows: before.is_some(),
                        later: (self.steps[k + 1..].iter())
                            .map_while(|s| match s {
                                Step::Cliffs(c, mask) => Some((*c, mask.clone())),
                                _ => None,
                            })
                            .collect(),
                        water: shore.is_some(),
                        corridor: corridor.is_some(),
                    };
                    let at = g.add(stage, &inputs)?;
                    let mut taken = Port { node: at, slot: 5 };
                    if let Some([_, _, already]) = before {
                        taken = union(&mut g, Some(already), taken)?;
                    }
                    let found = before.map_or(heights, |c| c[1]);
                    masked.extend(mask.is_some().then_some(found));
                    cut = Some([g.port(at, "heights")?, found, taken]);
                    cliffs.push((
                        [
                            g.port(at, "vertices")?,
                            g.port(at, "triangles")?,
                            g.port(at, "steep")?,
                        ],
                        c.layer,
                        c.bed,
                    ));
                    let w = g.port(at, "apron")?;
                    aprons.push(w);
                    let wall = g.port(at, "wall")?;
                    walls = Some(union(&mut g, walls, wall)?);
                    if let Some(l) = c.apron {
                        overlay = paint_step(&mut g, w, l, &overlay)?;
                    }
                    at
                }
                Step::Slopes(s) => {
                    let taken = cut.map(|c| c[2]);
                    let mut inputs = vec![heights];
                    inputs.extend(taken);
                    inputs.extend(shore);
                    inputs.extend(corridor);
                    let stage = SlopesStage {
                        steep: *s,
                        taken: taken.is_some(),
                        water: shore.is_some(),
                        corridor: corridor.is_some(),
                    };
                    let at = g.add(stage, &inputs)?;
                    weathered = Some([g.port(at, "bare")?, g.port(at, "coarse")?]);
                    at
                }
                Step::Channels(c) => {
                    let at = g.add(
                        ChannelsStage {
                            size,
                            channels: c.clone(),
                        },
                        &[heights],
                    )?;
                    lengths.push(g.port(at, "length")?);
                    at
                }
                Step::Preserve { weights, border } => g.add(
                    PreserveStage {
                        weights: weights.clone(),
                        border: *border,
                    },
                    &[heights, original],
                )?,
                Step::Roads(r) => {
                    let bands = r.section.bands();
                    // Its surfaces over its parts, then its mud and rock.
                    let over: Vec<_> = (r.surfaces.iter().zip(&ROAD_PORTS[8..]))
                        .map(|(s, port)| (*port, Some(s.layer)))
                        .chain([("mud", r.vary.mud_layer), ("rock", r.vary.rock_layer)])
                        .collect();
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let shift = |p: &[f64; 2]| [p[0] + half[0], p[1] + half[1]];
                    let mut r = r.clone();
                    r.points = r.points.iter().map(shift).collect();
                    r.paths = r
                        .paths
                        .iter()
                        .map(|p| p.iter().map(shift).collect())
                        .collect();
                    r.landmarks = r.landmarks.iter().map(|m| m.shifted(half)).collect();
                    landmarks.clone_from(&r.landmarks);
                    r.sea = sea;
                    let wet = r.ford_at > 0.0 || r.deep_at > 0.0;
                    let gathered = if wet {
                        Some(flow_of(&mut g, heights)?[2])
                    } else {
                        None
                    };
                    let standing = water.zip(shore).map(|([_, _, m], s)| [m, s]);
                    let mut inputs = vec![heights];
                    inputs.extend(gathered);
                    inputs.extend(standing.iter().flatten());
                    let at = g.add(
                        RoadsStage {
                            roads: r,
                            half,
                            rivers: gathered.is_some(),
                            standing: standing.is_some(),
                        },
                        &inputs,
                    )?;
                    let w = g.port(at, "weight")?;
                    corridor = Some(union(&mut g, corridor, w)?);
                    roads.push((g.port(at, "lines")?, g.port(at, "heights")?, w));
                    sites.push(g.port(at, "sites")?);
                    let distance = g.port(at, "distance")?;
                    overlay = paint_parts(&mut g, distance, &bands, overlay)?;
                    for (mark, layer) in over {
                        if let Some(layer) = layer {
                            let w = g.port(at, mark)?;
                            overlay = paint_step(&mut g, w, layer, &overlay)?;
                        }
                    }
                    laid = Some([
                        g.port(at, "blocked")?,
                        g.port(at, "lines")?,
                        g.port(at, "sites")?,
                    ]);
                    at
                }
                Step::Plots { plots: p, layer } => {
                    let [b, l, s] = laid.ok_or("plots: list a roads step before them")?;
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let at = g.add(
                        PlotsStage {
                            plots: *p,
                            landmarks: landmarks.clone(),
                            half,
                        },
                        &[heights, b, l, s],
                    )?;
                    let w = g.port(at, "mask")?;
                    plots.push((g.port(at, "plots")?, w));
                    if let Some(l) = layer {
                        overlay = paint_step(&mut g, w, *l, &overlay)?;
                    }
                    at
                }
                Step::Materials(m) => {
                    let pages = m
                        .rules
                        .iter()
                        .map(|r| (r.layer as usize).min(MAX_TERRAIN_LAYERS - 1) / 4 + 1)
                        .max()
                        .unwrap_or(1);
                    control.clear();
                    let stage = MaterialsStage {
                        materials: m.clone(),
                        pages,
                        flow: m.reads_flow(),
                        water: m.reads(Input::Water),
                        talus: m.reads(Input::Talus),
                        ridges: m.reads_gullies(),
                        rock: m.reads(Input::Rock),
                        rubble: m.reads(Input::Rubble),
                        walls: walls.is_some() && m.reads(Input::Slope),
                        longer: size[0].max(size[1]),
                        reach: {
                            let l = self.lattice();
                            let half = |d: f64| {
                                ((f64::from(m.convexity) * 0.5 / d.max(1e-6)).round() as u32).max(1)
                            };
                            if m.reads(Input::Convexity) {
                                half(l.spacing[0]).max(half(l.spacing[1]))
                            } else {
                                1
                            }
                        },
                    };
                    let mut inputs = vec![heights];
                    if stage.flow {
                        let [_, _, a, _] = flow_of(&mut g, heights)?;
                        inputs.push(a);
                    }
                    if stage.water {
                        inputs.push(match shore {
                            Some(p) => p,
                            None => {
                                let at = g.add(DryStage, &[])?;
                                g.port(at, "shore")?
                            }
                        });
                    }
                    if stage.talus {
                        inputs.push(scree.ok_or("materials: talus reads a thermal step's scree")?);
                    }
                    if stage.ridges {
                        inputs.push(
                            ridges
                                .ok_or("materials: ridge and drainage require a gullies stage")?,
                        );
                    }
                    if stage.walls {
                        inputs.extend(walls);
                    }
                    for (reads, slot) in [(stage.rock, 0), (stage.rubble, 1)] {
                        if reads {
                            let made = weathered
                                .ok_or("materials: rock and rubble require a slopes stage")?;
                            inputs.push(made[slot]);
                        }
                    }
                    let at = g.add(stage, &inputs)?;
                    for port in &PAGES[..pages] {
                        control.push(g.port(at, port)?);
                    }
                    continue;
                }
                Step::Edit(layer) => {
                    let stage = EditStage {
                        layer: layer.clone(),
                        origin: centre,
                        pages: [overlay.len(), overlay.len().max(layer.pages())],
                        holes: [holes.is_some(), holes.is_some() || layer.holes()],
                    };
                    let mut inputs = vec![heights];
                    inputs.extend(holes);
                    inputs.extend(&overlay);
                    let (pages, cut) = (stage.pages[1], stage.holes[1]);
                    let at = g.add(stage, &inputs)?;
                    let first = 1 + usize::from(cut);
                    if cut {
                        holes = Some(Port { node: at, slot: 1 });
                    }
                    overlay = (0..pages)
                        .map(|p| Port {
                            node: at,
                            slot: first + p,
                        })
                        .collect();
                    at
                }
                Step::Streets(st) => {
                    let half = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
                    let shift = |p: &[f64; 2]| [p[0] + half[0], p[1] + half[1]];
                    let mut st = st.clone();
                    for s in &mut st.streets {
                        s.points = s.points.iter().map(shift).collect();
                    }
                    st.lots = st
                        .lots
                        .iter()
                        .map(|l| l.iter().map(shift).collect())
                        .collect();
                    // Streets of one section paint its bands; the widest
                    // street's bands stand for the rest.
                    let bands = st
                        .streets
                        .iter()
                        .map(|s| s.section.bands())
                        .max_by(|a, b| {
                            let w = |v: &Vec<(f32, Option<u32>)>| v.last().map_or(0.0, |b| b.0);
                            w(a).total_cmp(&w(b))
                        })
                        .unwrap_or_default();
                    let at = g.add(StreetsStage(st), &[heights])?;
                    let w = g.port(at, "weight")?;
                    corridor = Some(union(&mut g, corridor, w)?);
                    let distance = g.port(at, "distance")?;
                    overlay = paint_parts(&mut g, distance, &bands, overlay)?;
                    at
                }
            };
            heights = g.port(node, "heights")?;
        }
        // The overlay over the control map (none: layer 0 everywhere).
        let base = control.clone();
        if !overlay.is_empty() {
            let pages = [base.len(), overlay.len(), base.len().max(overlay.len())];
            let mut inputs = base.clone();
            inputs.extend(&overlay);
            let at = g.add(ComposeStage { pages }, &inputs)?;
            control = (0..pages[2]).map(|slot| Port { node: at, slot }).collect();
        }
        // The final ground's drainage (computed only when read).
        let gathered = flow_of(&mut g, heights)?[2];
        Ok((
            g,
            Outputs {
                heights,
                control,
                base,
                overlay,
                lengths,
                roads,
                sites,
                plots,
                water,
                cliffs,
                caves,
                shore,
                scree,
                levelled,
                aprons,
                found: masked,
                gathered: Some(gathered),
                holes,
                volumes,
            },
        ))
    }
}
