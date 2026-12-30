use super::*;
use crate::ground::Ground;

impl Recipe {
    /// Runs the recipe, reading and keeping finished steps in `store`.
    /// `stage` sees the heights after each step that writes them, by its
    /// kind (first the source's), then `materials` with the final heights
    /// once the control map is made.
    pub fn run(
        &self,
        store: &mut dyn Store,
        stage: &mut dyn FnMut(&str, &[f32]),
    ) -> Result<Generated, String> {
        self.check()?;
        let (g, out) = self.graph()?;
        let mut wanted = vec![out.heights];
        wanted.extend(&out.control);
        wanted.extend(out.holes);
        wanted.extend(&out.lengths);
        for (l, h, _) in &out.roads {
            wanted.extend([*l, *h]);
        }
        wanted.extend(&out.sites);
        wanted.extend(out.plots.iter().map(|p| p.0));
        wanted.extend(out.water.iter().flatten());
        wanted.extend(out.cliffs.iter().flat_map(|c| c.0));
        wanted.extend(out.caves.iter().flatten());
        wanted.extend(&out.found);
        wanted.extend(out.shore);
        wanted.extend(out.scree);
        wanted.extend(&out.aprons);
        wanted.extend(&out.volumes);
        let region = self.region();
        let eval = g.eval_observed(
            &self.lattice(),
            region,
            self.seed,
            &wanted,
            store,
            &mut |node, layers| {
                let s = g.stage(node);
                if s.writes().first() == Some(&"heights") {
                    // A step a Local stage reads runs over that stage's
                    // halo too: `stage` sees the recipe's region alone.
                    if let Layer::F32(f) = layers[0].crop(region.halo) {
                        stage(s.kind(), &f.data);
                    }
                }
            },
        )?;
        let mut layers = eval.layers.into_iter();
        let heights = match layers.next() {
            Some(Layer::F32(f)) => f.data,
            _ => return Err("the recipe's heights are not a field".into()),
        };
        let mut control: Option<Vec<u8>> = None;
        for _ in &out.control {
            let Some(Layer::Rgba8(page)) = layers.next() else {
                return Err("a control page is not an RGBA8 field".into());
            };
            control
                .get_or_insert_with(Vec::new)
                .extend(page.data.iter().flatten());
        }
        let holes = match out.holes {
            Some(_) => match layers.next() {
                Some(Layer::U8(h)) => Some(h.data),
                _ => return Err("the recipe's holes are not a u8 field".into()),
            },
            None => None,
        };
        let mut river_length = 0.0f32;
        for _ in &out.lengths {
            river_length += layers.next().ok_or("a river length is missing")?.number()? as f32;
        }
        let lattice = self.lattice();
        let last = Field {
            region: self.region(),
            data: heights.clone(),
        };
        let half = [
            f64::from(self.extent()[0]) * 0.5,
            f64::from(self.extent()[1]) * 0.5,
        ];
        let mut roads = Vec::new();
        let sections = self.steps.iter().enumerate().filter_map(|(k, s)| match s {
            Step::Roads(r) => Some((k, r)),
            _ => None,
        });
        for (_, (step, r)) in out.roads.iter().zip(sections) {
            let (Some(Layer::Table(lines)), Some(Layer::F32(laid))) =
                (layers.next(), layers.next())
            else {
                return Err("a roads stage's lines or heights are missing".into());
            };
            for mut road in crate::terrain::Road::from_table(&lines, &r.section, &r.vary, step) {
                road.carry(
                    half,
                    Ground::new(&lattice, &laid),
                    Ground::new(&lattice, &last),
                );
                roads.push(road);
            }
        }
        let mut sites = Vec::new();
        for _ in &out.sites {
            let Some(Layer::Table(t)) = layers.next() else {
                return Err("a roads stage's sites are missing".into());
            };
            sites.extend(
                t.data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|r| r.map(f32::from_bits)),
            );
        }
        let mut plots = Vec::new();
        for _ in &out.plots {
            let Some(Layer::Table(table)) = layers.next() else {
                return Err("a plots stage's plots are missing".into());
            };
            for mut p in crate::terrain::Plot::from_table(&table) {
                // Its ground as the last step left it.
                let q = p
                    .footprint
                    .map(|[x, z]| [f64::from(x) + half[0], f64::from(z) + half[1]]);
                if let Some((height, low, high, slope)) =
                    crate::settle::measure(&lattice, &last, &q)
                {
                    (p.height, p.low, p.high, p.slope) = (height, low, high, slope);
                }
                plots.push(p);
            }
        }
        let water = match out.water {
            Some(_) => {
                let (r, l, m) = (layers.next(), layers.next(), layers.next());
                match (r, l, m) {
                    (Some(Layer::Table(r)), Some(Layer::Table(l)), Some(Layer::U32(m))) => Some(
                        decode_waters(&r, &l, m.data, &self.lattice(), self.region())?,
                    ),
                    _ => return Err("the water stage's outputs are not its tables".into()),
                }
            }
            None => None,
        };
        let mut cliffs = Vec::new();
        let mut faceless = Vec::new();
        for (stage, (_, layer, bed)) in out.cliffs.iter().enumerate() {
            let mut table = || match layers.next() {
                Some(Layer::Table(t)) => Ok(t),
                _ => Err("a cliffs stage's faces are missing"),
            };
            let (v, t, steep) = (table()?, table()?, table()?);
            if t.data.is_empty() {
                faceless.push([stage as u32, steep.data[0], steep.data[1]]);
            }
            cliffs.extend(
                decode_cliffs(&v, &t)?
                    .into_iter()
                    .map(|f| crate::cliffs::CliffMesh {
                        layer: layer.filter(|_| !f.ground),
                        bed: if f.ground { 0.0 } else { *bed },
                        stage: (!f.ground).then_some(stage),
                        ..f
                    }),
            );
        }
        let mut spots = Vec::new();
        for _ in &out.caves {
            let mut table = || match layers.next() {
                Some(Layer::Table(t)) => Ok(t),
                _ => Err("a cave's tables are missing"),
            };
            let (meshes, of) = crate::caves::decode([table()?, table()?, table()?, table()?]);
            cliffs.extend(meshes);
            spots.push(of);
        }
        let mut found = Vec::new();
        for _ in &out.found {
            let Some(Layer::F32(f)) = layers.next() else {
                return Err("the ground a cliffs stage found is missing".into());
            };
            found.push(f.data);
        }
        let shore = match out.shore {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(f.data),
                _ => return Err("the water stage's shore is not a field".into()),
            },
            None => None,
        };
        let scree = match out.scree {
            Some(_) => match layers.next() {
                Some(Layer::F32(f)) => Some(f.data),
                _ => return Err("the thermal stage's scree is not a field".into()),
            },
            None => None,
        };
        let mut aprons: Option<Vec<f32>> = None;
        for _ in &out.aprons {
            let Some(Layer::F32(f)) = layers.next() else {
                return Err("a cliffs stage's aprons are missing".into());
            };
            match &mut aprons {
                Some(a) => a.iter_mut().zip(&f.data).for_each(|(a, v)| *a = a.max(*v)),
                None => aprons = Some(f.data),
            }
        }
        let mut volumes = Vec::with_capacity(out.volumes.len());
        for _ in &out.volumes {
            let Some(Layer::Mesh(m)) = layers.next() else {
                return Err("a volumes stage's mesh is missing".into());
            };
            // Convert positions from lattice space back to terrain-centred metres.
            let positions = m
                .positions
                .into_iter()
                .map(|p| [p[0] - half[0], p[1], p[2] - half[1]])
                .collect();
            volumes.push(crate::terrain::VolumeMesh {
                positions,
                normals: m.normals,
                indices: m.indices,
            });
        }
        let mut volume_envelopes = Vec::new();
        for step in &self.steps {
            if let Step::Volumes(v) = step {
                for vol in &v.volumes {
                    let kind = match vol {
                        crate::volume::Volume::Tunnel(_) => 0,
                        crate::volume::Volume::Cave(_) => 1,
                        crate::volume::Volume::Arch(_) => 2,
                    };
                    let (min, max) = vol.bounds();
                    volume_envelopes.push(crate::terrain::VolumeEnvelope { kind, min, max });
                }
            }
        }
        if control.is_some() {
            stage("materials", &heights);
        }
        Ok(Generated {
            heights,
            control,
            river_length,
            roads,
            sites,
            plots,
            water,
            cliffs,
            faceless,
            spots,
            found,
            holes,
            shore,
            scree,
            aprons,
            volumes,
            volume_envelopes,
        })
    }
}
