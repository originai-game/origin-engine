//! A scatter's copies: its points and the copies its layers place by rules
//! (og-worldgen's place stages, the kernel of og.procgen.place) over the
//! projected terrain's cooked surface or a flat area. Drawn and colliding
//! kinds cook to one instance set (`<id>#instances`, 32 bytes a copy) that
//! an entity per kind draws (og.GroundCover) and collides with
//! (og.Collider); an entity kind's copies are scene entities. A `gpu`
//! layer cooks instead to a density map over the terrain (`<id>#density-<n>`)
//! that an og.GroundCover places from on the GPU near the camera.
use super::individuals::{self, Sets};
use super::{Document, Source};
use crate::cook::{
    source_content::Graph,
    source_schemas::desc::Desc,
    source_schemas::procedural::{
        ScatterCollider, ScatterField, ScatterInput, ScatterLayer, ScatterRole, ScatterShape,
        ScatterStand, ScatterTarget,
    },
    systems::{district, terrain},
};
use glam::{Quat, Vec2, Vec3};
use og_api::wire;
use og_render_data::instances::{Instance, InstanceSet};
use og_worldgen::place::{self, Band, Cluster, Exclusion, Ground, Layer};
use og_worldgen::tracks::Rut;
use og_worldgen::{Field, Lattice, Region};
use serde_json::json;

/// The derived output that holds a scatter's instance set.
pub(crate) const INSTANCES: &str = "instances";

/// The derived output that holds GPU layer `n`'s density map.
pub(crate) fn density_output(n: usize) -> String {
    format!("density-{n}")
}

/// A layer placed on the GPU (`gpu`): its density map over the terrain's
/// samples, row 0 along -z as its control map, 255 where it keeps
/// `density` copies per square metre.
pub(crate) struct GpuLayer {
    /// Its index among the scatter's layers.
    pub index: usize,
    pub kind: u32,
    pub columns: u32,
    pub rows: u32,
    pub map: Vec<u8>,
    pub density: f32,
    pub seed: u32,
    pub scale: [f32; 2],
    pub scale_skew: f32,
    /// Its per-axis scale jitter, its most lean (radians), its sink
    /// and its girth (place::Layer's).
    pub jitter: f32,
    pub tilt: f32,
    pub sink: f32,
    pub girth: f32,
    pub align: f32,
    pub footprint: f32,
    pub priority: u32,
}

/// A layer's keep, measured once per `rounds` and widest radius over its
/// least (`spread`): copies per square metre at a least radius of 1 m by
/// [`place::intensity`], against the chance at a radius of 1 (denser near
/// 0, where it is steepest) and against the radius at a chance of 1.
/// Taken as the product of the two, the copies a GPU layer's map asks
/// for were within 1.3 % of the CPU's over a 384 to 512 m slope-banded
/// field (radii 1, 2 or 2 to 4 m, 4 or 8 rounds, clusters or none), 1.2 to
/// 5.5 % RMS per 32 m block.
struct Keep {
    chance: Vec<(f32, f64)>,
    radius: Vec<(f32, f64)>,
}

fn keep(rounds: u32, spread: f32) -> Result<std::sync::Arc<Keep>, String> {
    use std::sync::{Arc, Mutex, OnceLock};
    const MAX_CACHED_KEEPS: usize = 64;
    type Cache = Mutex<std::collections::HashMap<(u32, u32), Arc<Keep>>>;
    static KEEPS: OnceLock<Cache> = OnceLock::new();
    let key = (rounds, spread.to_bits());
    if let Some(k) = KEEPS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
    {
        return Ok(k.clone());
    }
    let chances = [
        0.0,
        1.0 / 64.0,
        1.0 / 32.0,
        1.0 / 16.0,
        0.125,
        0.25,
        0.5,
        0.75,
        1.0,
    ];
    let chance = chances
        .iter()
        .map(|&c| {
            Ok((
                c,
                if c == 0.0 {
                    0.0
                } else {
                    place::intensity(rounds, 1.0, c)?
                },
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let radius = (0..if spread > 1.0 { 5 } else { 1 })
        .map(|k| {
            let r = 1.0 + (spread - 1.0) * k as f32 / 4.0;
            Ok((r, place::intensity(rounds, r, 1.0)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let k = Arc::new(Keep { chance, radius });
    {
        let mut guard = KEEPS
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if !guard.contains_key(&key) && guard.len() >= MAX_CACHED_KEEPS {
            guard.clear();
        }
        guard.insert(key, k.clone());
    }
    Ok(k)
}

/// `curve` at `x`, linear between its knots, held past its ends.
fn lerp_at(curve: &[(f32, f64)], x: f32) -> f64 {
    let k = curve
        .iter()
        .position(|p| p.0 >= x)
        .unwrap_or(curve.len() - 1);
    if k == 0 {
        return curve[0].1;
    }
    let ((x0, v0), (x1, v1)) = (curve[k - 1], curve[k]);
    v0 + (v1 - v0) * f64::from(((x - x0) / (x1 - x0).max(1e-9)).clamp(0.0, 1.0))
}

/// Where a scatter's copies are, before they are written.
pub(crate) struct Placement {
    /// The drawn and colliding kinds' copies, in the terrain's (or the
    /// area's) frame, its origin the centre.
    pub set: InstanceSet,
    /// The entity kinds' copies: kind, position, rotation, scale.
    pub entities: Vec<(u32, Vec3, Quat, Vec3)>,
    /// Points (by their index among all points) outside the projected
    /// terrain, and in its holes.
    pub outside: Vec<usize>,
    pub holes: Vec<usize>,
    /// The layers placed on the GPU, by their density maps.
    pub gpu: Vec<GpuLayer>,
}

/// The flat or projected ground layers are placed over, its samples on a
/// lattice from the ground's (-x, -z) corner, `half` metres from its centre.
struct Ground2 {
    lattice: Lattice,
    region: Region,
    half: [f64; 2],
    height: Field<f32>,
    /// Degrees from level at each sample.
    slope: Field<f32>,
    /// Metres each sample stands above the mean of the 3 × 3 around it.
    convexity: Field<f32>,
    /// A generated terrain's metres to water, metres of scree and talus
    /// aprons (0 to 1), with the stages that make them.
    water: Option<Field<f32>>,
    scree: Option<Field<f32>>,
    apron: Option<Field<f32>>,
    /// Each terrain layer's control weight (0 to 1), when it has a control map.
    weights: Vec<Field<f32>>,
    /// 1 inside the terrain's plots, 0 elsewhere, when it has a plots stage.
    plots: Option<Field<f32>>,
    /// Metres past the edge of the nearest road, when its stages laid one and
    /// a layer reads it.
    road: Option<Field<f32>>,
    /// The same roads' wheel ruts, when a layer reads them.
    ruts: Option<super::roads::Ruts>,
    holes: Option<(u32, Vec<u8>)>,
    /// True when projected onto a tiled generated terrain (`generate.tiles`).
    tiled: bool,
}

impl Ground2 {
    fn of(field: &terrain::Field) -> Ground2 {
        let (columns, rows) = (field.columns, field.rows);
        let spacing = [
            f64::from(field.size[0]) / f64::from(columns - 1).max(1.0),
            f64::from(field.size[1]) / f64::from(rows - 1).max(1.0),
        ];
        let region = Region {
            start: [0, 0],
            size: [columns, rows],
            halo: 0,
        };
        let height = Field {
            region,
            data: field.heights.clone(),
        };
        let weights = field.control.as_ref().map_or(Vec::new(), |control| {
            let pages = control.pages() as usize;
            let (w, h) = (control.width as usize, control.height as usize);
            (0..pages * 4)
                .map(|layer| {
                    let (page, channel) = (layer / 4, layer % 4);
                    Field::from_fn(region, |c, r| {
                        let x = (c * (w - 1)) / (columns as usize - 1).max(1);
                        let z = (r * (h - 1)) / (rows as usize - 1).max(1);
                        f32::from(control.rgba[((page * h + z) * w + x) * 4 + channel]) / 255.0
                    })
                })
                .collect()
        });
        let half = [
            spacing[0] * f64::from(columns - 1) * 0.5,
            spacing[1] * f64::from(rows - 1) * 0.5,
        ];
        // Each sample inside a plot's footprint (counter-clockwise, so
        // left of every edge), about the terrain's centre.
        let plots = field.settled.as_ref().map(|t| {
            let quads: Vec<Vec<[f64; 2]>> = t
                .plots
                .iter()
                .map(|p| {
                    p.footprint
                        .iter()
                        .map(|q| [f64::from(q.x) + half[0], f64::from(q.y) + half[1]])
                        .collect()
                })
                .collect();
            let mut mask = Field::from_fn(region, |_, _| 0.0f32);
            for q in &quads {
                let lo = q
                    .iter()
                    .fold([f64::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
                let hi = q
                    .iter()
                    .fold([f64::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
                let c0 = (lo[0] / spacing[0]).ceil().max(0.0) as usize;
                let r0 = (lo[1] / spacing[1]).ceil().max(0.0) as usize;
                let c1 =
                    ((hi[0] / spacing[0]).floor().max(-1.0) as i64).min(i64::from(columns) - 1);
                let r1 = ((hi[1] / spacing[1]).floor().max(-1.0) as i64).min(i64::from(rows) - 1);
                for r in r0 as i64..=r1 {
                    for c in c0 as i64..=c1 {
                        let p = [c as f64 * spacing[0], r as f64 * spacing[1]];
                        let inside = (0..q.len()).all(|i| {
                            let (a, b) = (q[i], q[(i + 1) % q.len()]);
                            (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= 0.0
                        });
                        if inside {
                            mask.data[r as usize * columns as usize + c as usize] = 1.0;
                        }
                    }
                }
            }
            mask
        });
        let mut ground = Ground2::with(
            spacing,
            region,
            height,
            weights,
            field.holes.clone().map(|h| (columns - 1, h)),
        );
        ground.plots = plots;
        let sampled = |f: &Option<Vec<f32>>| {
            f.as_ref()
                .filter(|f| f.len() == region.len())
                .map(|data| Field {
                    region,
                    data: data.clone(),
                })
        };
        ground.water = sampled(&field.shore);
        ground.scree = sampled(&field.scree);
        ground.apron = sampled(&field.aprons);
        ground.tiled = field.tiled;
        ground
    }

    fn flat(area: [f32; 2], spacing: f32) -> Ground2 {
        let n = |a: f32| ((f64::from(a) / f64::from(spacing)).ceil() as u32).max(1) + 1;
        let (columns, rows) = (n(area[0]), n(area[1]));
        let spacing = [
            f64::from(area[0]) / f64::from(columns - 1),
            f64::from(area[1]) / f64::from(rows - 1),
        ];
        let region = Region {
            start: [0, 0],
            size: [columns, rows],
            halo: 0,
        };
        Ground2::with(
            spacing,
            region,
            Field::from_fn(region, |_, _| 0.0),
            Vec::new(),
            None,
        )
    }

    fn with(
        spacing: [f64; 2],
        region: Region,
        height: Field<f32>,
        weights: Vec<Field<f32>>,
        holes: Option<(u32, Vec<u8>)>,
    ) -> Ground2 {
        let (columns, rows) = (region.columns(), region.rows());
        let slope = Field::from_fn(region, |c, r| {
            let at = |c: usize, r: usize| height.at(c, r);
            let (c0, c1) = (c.saturating_sub(1), (c + 1).min(columns - 1));
            let (r0, r1) = (r.saturating_sub(1), (r + 1).min(rows - 1));
            let dx = (at(c1, r) - at(c0, r)) / ((c1 - c0).max(1) as f64 * spacing[0]) as f32;
            let dz = (at(c, r1) - at(c, r0)) / ((r1 - r0).max(1) as f64 * spacing[1]) as f32;
            (dx * dx + dz * dz).sqrt().atan().to_degrees()
        });
        let cell = [spacing[0] as f32, spacing[1] as f32];
        let convexity = og_worldgen::terrain::convexity(&height, cell, 0.0);
        Ground2 {
            lattice: Lattice { spacing },
            region,
            half: [
                spacing[0] * (columns - 1) as f64 * 0.5,
                spacing[1] * (rows - 1) as f64 * 0.5,
            ],
            height,
            slope,
            convexity,
            water: None,
            scree: None,
            apron: None,
            weights,
            plots: None,
            road: None,
            ruts: None,
            holes,
            tiled: false,
        }
    }

    fn field(&self, f: &ScatterField) -> Result<&Field<f32>, String> {
        let layer = match f {
            ScatterField::Height => return Ok(&self.height),
            ScatterField::Slope => return Ok(&self.slope),
            ScatterField::Convexity => return Ok(&self.convexity),
            ScatterField::Plots => {
                return self.plots.as_ref().ok_or_else(|| {
                    "scatter: field plots needs a projected terrain with a plots stage".to_string()
                });
            }
            ScatterField::Road => {
                return self.road.as_ref().ok_or_else(|| {
                    "scatter: field road needs a projected generated terrain whose roads stage laid a road"
                        .to_string()
                });
            }
            ScatterField::Rut => {
                return self.ruts.as_ref().map(|(_, field)| field).ok_or_else(|| {
                    "scatter: field rut needs a projected generated terrain whose roads stage laid a road"
                        .to_string()
                });
            }
            ScatterField::Water => {
                return self.water.as_ref().ok_or_else(|| {
                    "scatter: field water needs a projected generated terrain with a water stage"
                        .to_string()
                });
            }
            ScatterField::Scree => {
                return self.scree.as_ref().ok_or_else(|| {
                    "scatter: field scree needs a projected generated terrain with a thermal stage"
                        .to_string()
                });
            }
            ScatterField::Apron => {
                return self.apron.as_ref().ok_or_else(|| {
                    if self.tiled {
                        "scatter: field apron is not available on a tiled terrain (tiled terrains do not support cliffs stages)"
                            .to_string()
                    } else {
                        "scatter: field apron needs a projected generated terrain with a cliffs stage"
                            .to_string()
                    }
                });
            }
            ScatterField::Layer0 => 0,
            ScatterField::Layer1 => 1,
            ScatterField::Layer2 => 2,
            ScatterField::Layer3 => 3,
            ScatterField::Layer4 => 4,
            ScatterField::Layer5 => 5,
            ScatterField::Layer6 => 6,
            ScatterField::Layer7 => 7,
            ScatterField::Layer8 => 8,
            ScatterField::Layer9 => 9,
            ScatterField::Layer10 => 10,
            ScatterField::Layer11 => 11,
            ScatterField::Layer12 => 12,
            ScatterField::Layer13 => 13,
            ScatterField::Layer14 => 14,
            ScatterField::Layer15 => 15,
        };
        self.weights.get(layer).ok_or_else(|| {
            format!("scatter: field layer{layer} needs a projected terrain whose control map has that layer")
        })
    }

    /// Whether world-space `(x, z)` about the lattice corner is in a hole.
    fn in_hole(&self, x: f64, z: f64) -> bool {
        let Some((cells, holes)) = &self.holes else {
            return false;
        };
        let c = ((x / self.lattice.spacing[0]).floor() as i64).clamp(0, *cells as i64 - 1);
        let r = (z / self.lattice.spacing[1]).floor() as i64;
        let r = r.clamp(0, (holes.len() / *cells as usize) as i64 - 1);
        holes[(r * *cells as i64 + c) as usize] != 0
    }
}

/// The place stage's layers, the fields the cook made for them and the
/// ground fields they name.
type Layers<'g> = (Vec<Layer>, Vec<Field<f32>>, Vec<&'g Field<f32>>);

/// Every field `l` names.
fn reads(l: &ScatterLayer) -> impl Iterator<Item = &ScatterField> {
    (l.density.iter().flatten().map(|b| &b.1.field))
        .chain(
            l.exclude
                .iter()
                .flatten()
                .filter_map(|e| e.1.field.as_ref()),
        )
        .chain(&l.radius_field)
        .chain(&l.scale_field)
}

/// Above 0.5 where `field` is under `within` and 0.5 where it is that, on a
/// straight scale over all it holds: between samples it is read as the field
/// is.
fn at_most(field: &Field<f32>, within: f32) -> Field<f32> {
    let most = (field.data.iter()).fold(f32::MIN_POSITIVE, |m, v| m.max((v - within).abs()));
    Field {
        region: field.region,
        data: (field.data.iter())
            .map(|v| 0.5 + 0.5 * (within - v) / most)
            .collect(),
    }
}

/// What lies within `within` metres of `ruts`: each a length of the bed, and
/// of the ground either side of it.
fn within_ruts(ruts: &[Rut], within: f32) -> Vec<Exclusion> {
    /// Steps a length, so a copy is held only against those about it.
    const STEPS: usize = 32;
    let mut out = Vec::new();
    if within < 0.0 {
        return out;
    }
    for rut in ruts {
        let last = rut.inner.len() - 1;
        for from in (0..last).step_by(STEPS) {
            let [inner, outer] =
                [&rut.inner, &rut.outer].map(|edge| &edge[from..=(from + STEPS).min(last)]);
            out.push(Exclusion::Polygon {
                points: inner.iter().chain(outer.iter().rev()).copied().collect(),
            });
            if within > 0.0 {
                out.extend([inner, outer].map(|edge| Exclusion::Path {
                    points: edge.to_vec(),
                    width: 2.0 * f64::from(within),
                }));
            }
        }
    }
    out
}

/// `layers` as the place stage takes them, with the fields they read.
fn layers<'g>(
    ground: &'g Ground2,
    layers: &[Desc<wire::PlaceLayer, ScatterLayer>],
) -> Result<Layers<'g>, String> {
    let mut made: Vec<Field<f32>> = Vec::new();
    let mut named: Vec<&'g Field<f32>> = Vec::new();
    let index_of = |f: &ScatterField, named: &mut Vec<&'g Field<f32>>| -> Result<usize, String> {
        let field = ground.field(f)?;
        Ok(match named.iter().position(|n| std::ptr::eq(*n, field)) {
            Some(i) => i,
            None => {
                named.push(field);
                named.len() - 1
            }
        })
    };
    let mut out = Vec::new();
    // Densities and masks are made after every named field, so their indices
    // follow.
    let mut densities = Vec::new();
    let mut masks = Vec::new();
    for (i, Desc(l, cook)) in layers.iter().enumerate() {
        let kind =
            u16::try_from(l.kind).map_err(|_| format!("scatter layer {i}: kind past 65535"))?;
        let mut terms = Vec::new();
        for Desc(b, field) in cook.density.iter().flatten() {
            terms.push((
                index_of(&field.field, &mut named)?,
                Band {
                    min: b.min,
                    max: b.max,
                    fade: b.fade,
                },
            ));
        }
        densities.push(terms);
        let mut exclude = Vec::new();
        for (j, Desc(e, field)) in cook.exclude.iter().flatten().enumerate() {
            let pt = |p: &Vec2| {
                [
                    f64::from(p.x) + ground.half[0],
                    f64::from(p.y) + ground.half[1],
                ]
            };
            if let Some(within) = field.within {
                let of = field
                    .field
                    .as_ref()
                    .filter(|_| e.kind == wire::PlaceExclusionKind::Mask && within.is_finite())
                    .ok_or_else(|| {
                        format!("scatter layer {i}: exclusion {j}: within, a finite number, is for a mask and its field")
                    })?;
                let index = index_of(of, &mut named)?;
                match (&ground.ruts, of) {
                    (Some((ruts, _)), ScatterField::Rut) if cook.gpu != Some(true) => {
                        exclude.extend(within_ruts(ruts, within));
                    }
                    _ => masks.push((i, index, within)),
                }
                continue;
            }
            exclude.push(match e.kind {
                wire::PlaceExclusionKind::Mask => Exclusion::Mask {
                    field: index_of(
                        field.field.as_ref().ok_or_else(|| {
                            format!("scatter layer {i}: exclusion {j}, a mask, names its field")
                        })?,
                        &mut named,
                    )?,
                    threshold: e.threshold,
                },
                wire::PlaceExclusionKind::Circle => Exclusion::Circle {
                    centre: pt(e.points.first().ok_or_else(|| {
                        format!("scatter layer {i}: exclusion {j}, a circle, needs its centre")
                    })?),
                    radius: f64::from(e.size),
                },
                wire::PlaceExclusionKind::Polygon => Exclusion::Polygon {
                    points: e.points.iter().map(pt).collect(),
                },
                wire::PlaceExclusionKind::Path => Exclusion::Path {
                    points: e.points.iter().map(pt).collect(),
                    width: f64::from(e.size),
                },
            });
        }
        let radius_field = cook
            .radius_field
            .as_ref()
            .map(|f| index_of(f, &mut named))
            .transpose()?;
        let scale_field = cook
            .scale_field
            .as_ref()
            .map(|f| index_of(f, &mut named))
            .transpose()?;
        out.push(Layer {
            kind,
            tags: l.tags,
            seed: l.seed,
            density: None,
            radius: [
                l.radius,
                if l.max_radius > 0.0 {
                    l.max_radius
                } else {
                    l.radius
                },
            ],
            radius_field,
            scale_field,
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
            girth: l.girth,
        });
    }
    for (l, terms) in out.iter_mut().zip(densities) {
        if terms.is_empty() {
            continue;
        }
        let terms: Vec<(&Field<f32>, Band)> = terms.iter().map(|(f, b)| (named[*f], *b)).collect();
        made.push(place::density(ground.region, &terms)?);
        l.density = Some(named.len() + made.len() - 1);
    }
    for (layer, field, within) in masks {
        made.push(at_most(named[field], within));
        out[layer].exclude.push(Exclusion::Mask {
            field: named.len() + made.len() - 1,
            // The kernel's rounding between equal samples is no way off it.
            threshold: 0.5 - 4.0 / 65_536.0,
        });
    }
    Ok((out, made, named))
}

/// How well each place suits each species of `s`: what a layer of its bands
/// and exclusions keeps there.
fn habitats(s: &ScatterStand) -> Vec<Desc<wire::PlaceLayer, ScatterLayer>> {
    (s.species.iter())
        .map(|Desc(_, cook)| {
            Desc(
                wire::PlaceLayer::default(),
                ScatterLayer {
                    density: cook.habitat.clone(),
                    radius_field: None,
                    scale_field: None,
                    exclude: cook.exclude.clone(),
                    gpu: None,
                },
            )
        })
        .collect()
}

/// The plants of `s` over `ground`, its species where `habitats` lets them.
fn stand(
    ground: &Ground2,
    s: &ScatterStand,
    habitats: &[Desc<wire::PlaceLayer, ScatterLayer>],
) -> Result<Vec<place::Placed>, String> {
    let default = wire::SuccessionDesc::default();
    let desc = wire::SuccessionDesc {
        species: s.species.iter().map(|s| s.0.clone()).collect(),
        disturbances: (s.disturbances.iter().flatten())
            .map(|d| d.0.clone())
            .collect(),
        seed: s.seed.unwrap_or(default.seed),
        years: s.years.unwrap_or(default.years),
        step: s.step.unwrap_or(default.step),
        decay: s.decay.unwrap_or(default.decay),
        ..default
    };
    let (mut species, disturbances, run) = og_generation::succession(&desc, ground.half)?;
    let (rules, made, named) = layers(ground, habitats)?;
    let fields: Vec<&Field<f32>> = named.into_iter().chain(made.iter()).collect();
    let g = Ground {
        lattice: ground.lattice,
        region: ground.region,
        height: Some(&ground.height),
        fields: &fields,
    };
    let kernel = place::Kernel::new(&g, &rules)?;
    let [sx, sz] = ground.lattice.spacing;
    let habitats: Vec<Field<f32>> = (0..rules.len())
        .map(|k| {
            Field::from_fn(ground.region, |c, r| {
                kernel.chance(k, c as f64 * sx, r as f64 * sz)
            })
        })
        .collect();
    for (k, s) in species.iter_mut().enumerate() {
        s.habitat = Some(k);
    }
    let g = Ground {
        fields: &habitats.iter().collect::<Vec<_>>(),
        ..g
    };
    let plants = og_worldgen::succession::grow(&g, &species, &disturbances, &run)?;
    // Between two samples a seed or a trunk can still fall inside an
    // exclusion.
    Ok(plants
        .into_iter()
        .filter(|p| {
            p.over()
                .all(|[x, z]| kernel.chance(p.species as usize, x, z) > 0.0)
        })
        .map(|p| p.placed)
        .collect())
}

/// Where `s`'s copies are (see [`Placement`]).
pub(crate) fn placement(s: &Source, graph: &Graph) -> Result<Placement, String> {
    let input: ScatterInput = s.input()?;
    let roles: Vec<ScatterRole> = input
        .kinds
        .iter()
        .map(|k| k.role.unwrap_or(ScatterRole::Draw))
        .collect();
    let surface = input
        .project
        .as_ref()
        .map(|r| terrain::get(s, &graph.outputs[&r.id].asset)?.surface())
        .transpose()?;
    let kind_of = |k: u32, what: &str| {
        roles.get(k as usize).ok_or_else(|| {
            format!(
                "scatter {what}: kind {k} is not among the {} kinds",
                roles.len()
            )
        })
    };
    let mut out = Placement {
        set: InstanceSet::default(),
        entities: Vec::new(),
        outside: Vec::new(),
        holes: Vec::new(),
        gpu: Vec::new(),
    };
    // Given points, dropped onto the terrain.
    let align = input.align.unwrap_or(false);
    if align && surface.is_none() {
        return Err("scatter align needs project".into());
    }
    let relief = surface.map(crate::cook::systems::terrain::Relief::of);
    let mut index = 0;
    for (g, points) in input.points.iter().flatten().enumerate() {
        let role = kind_of(points.kind, "points")?;
        let count = points.positions.len() / 3;
        if !points.positions.len().is_multiple_of(3)
            || points
                .quaternions
                .as_ref()
                .is_some_and(|q| q.len() != count * 4)
            || points.scales.as_ref().is_some_and(|q| q.len() != count * 3)
            || points
                .positions
                .iter()
                .chain(points.quaternions.iter().flatten())
                .chain(points.scales.iter().flatten())
                .any(|v| !v.is_finite())
        {
            return Err(format!(
                "scatter points {g}: needs finite xyz positions, optional xyzw quaternions and xyz scales, one each per point"
            ));
        }
        for (i, p) in points.positions.as_chunks::<3>().0.iter().enumerate() {
            let at = index;
            index += 1;
            let mut p = Vec3::from_array(*p);
            let mut q = points
                .quaternions
                .as_ref()
                .map_or(Quat::IDENTITY, |v| Quat::from_slice(&v[i * 4..i * 4 + 4]));
            if q.length_squared() < 1e-12 {
                return Err(format!("scatter points {g}, point {i}: zero quaternion"));
            }
            q = q.normalize();
            if let Some(relief) = &relief {
                let xz = glam::DVec2::new(f64::from(p.x), f64::from(p.z));
                let Some(g) = relief.on(xz) else {
                    if relief.inside(xz) {
                        out.holes.push(at);
                    } else {
                        out.outside.push(at);
                    }
                    continue;
                };
                p.y += g.height;
                if align {
                    q = Quat::from_rotation_arc(Vec3::Y, Vec3::from_array(g.normal())) * q;
                }
            }
            let scale = points
                .scales
                .as_ref()
                .map_or(Vec3::ONE, |v| Vec3::from_slice(&v[i * 3..i * 3 + 3]));
            if *role == ScatterRole::Entity {
                out.entities.push((points.kind, p, q, scale));
            } else {
                out.set
                    .instances
                    .push(Instance::new(p, q, scale, points.kind as u16, 0));
            }
        }
    }
    // Copies placed by rules.
    let rules = input.layers.as_deref().unwrap_or_default();
    let stands = input.stands.as_deref().unwrap_or_default();
    let grown = !rules.is_empty() || !stands.is_empty();
    if !grown && input.edits.as_ref().is_some_and(|e| !e.is_empty()) {
        return Err("scatter edits act on the copies layers and stands place; give one (copies at given places are points)".into());
    }
    if grown {
        let habitats: Vec<_> = stands.iter().map(habitats).collect();
        let ground = match (surface, input.area) {
            (Some(f), _) => {
                let mut ground = Ground2::of(f);
                let read = |f| {
                    (rules.iter().chain(habitats.iter().flatten()))
                        .any(|l| reads(&l.1).any(|r| *r == f))
                };
                if read(ScatterField::Road) {
                    ground.road = super::roads::beside(f)?;
                }
                if read(ScatterField::Rut) {
                    ground.ruts = super::roads::ruts(f)?;
                }
                ground
            }
            (None, Some(area)) if area.iter().all(|a| a.is_finite() && *a > 0.0) => {
                Ground2::flat(area, input.spacing.unwrap_or(1.0))
            }
            _ => return Err("scatter layers and stands need project or an area above 0".into()),
        };
        for (i, Desc(l, cook)) in rules.iter().enumerate() {
            let role = kind_of(l.kind, "layer")?;
            if cook.gpu == Some(true) && (*role != ScatterRole::Draw || surface.is_none()) {
                return Err(format!(
                    "scatter layer {i}: a gpu layer places a draw kind over project"
                ));
            }
        }
        let (mut layers, made, named) = layers(&ground, rules)?;
        let mut fields: Vec<&Field<f32>> = named.into_iter().chain(made.iter()).collect();
        let on_gpu = |i: usize| rules[i].1.gpu == Some(true);
        let edits = og_generation::place_edits(
            &input
                .edits
                .iter()
                .flatten()
                .map(|e| e.0.clone())
                .collect::<Vec<_>>(),
            ground.half,
        )?;
        for (i, e) in edits.iter().enumerate() {
            if let place::Edit::Pin { pins, .. } = e {
                for p in pins {
                    kind_of(u32::from(p.kind), &format!("edits[{i}] pin"))?;
                }
            }
        }
        // The GPU layers' maps before the instance layers clear them; an
        // instance layer placed after a GPU layer keeps clear of where it
        // can place, by the larger footprint.
        let maps = {
            let g = Ground {
                lattice: ground.lattice,
                region: ground.region,
                height: Some(&ground.height),
                fields: &fields,
            };
            (0..layers.len())
                .filter(|&i| on_gpu(i))
                .map(|i| Ok((i, gpu_map(&g, &ground, &layers[i], &edits)?)))
                .collect::<Result<Vec<_>, String>>()?
        };
        let before = |a: usize, b: usize| {
            (layers[a].priority, std::cmp::Reverse(a)) > (layers[b].priority, std::cmp::Reverse(b))
        };
        let mut clear = Vec::new();
        for i in (0..layers.len()).filter(|&i| !on_gpu(i)) {
            let near: Vec<(&[u8], f32)> = maps
                .iter()
                .filter(|(j, _)| before(*j, i))
                .map(|(j, m)| (&m.0[..], layers[*j].footprint.max(layers[i].footprint)))
                .filter(|(_, d)| *d > 0.0)
                .collect();
            if !near.is_empty() {
                clear.push((i, clear_of(&ground, &near)));
            }
        }
        for (i, f) in &clear {
            layers[*i].exclude.push(Exclusion::Mask {
                field: fields.len(),
                threshold: f32::MIN_POSITIVE,
            });
            fields.push(f);
        }
        let g = Ground {
            lattice: ground.lattice,
            region: ground.region,
            height: Some(&ground.height),
            fields: &fields,
        };
        let cpu: Vec<Layer> = (0..layers.len())
            .filter(|&i| !on_gpu(i))
            .map(|i| layers[i].clone())
            .collect();
        let mut placed = place::place(&g, &cpu)?;
        for (i, (s, habitats)) in stands.iter().zip(&habitats).enumerate() {
            let grown =
                stand(&ground, s, habitats).map_err(|e| format!("scatter stand {i}: {e}"))?;
            for p in &grown {
                kind_of(u32::from(p.kind), &format!("stand {i}"))?;
            }
            placed.extend(grown);
        }
        let placed = place::edit(&g, placed, &edits)?;
        for (i, map) in maps {
            out.gpu
                .push(gpu_layer(&ground, i, &layers[i], map, &cpu, &placed)?);
        }
        for p in placed {
            if ground.in_hole(p.at[0], p.at[2]) {
                continue;
            }
            let at = Vec3::new(
                (p.at[0] - ground.half[0]) as f32,
                p.at[1] as f32,
                (p.at[2] - ground.half[1]) as f32,
            );
            let q = Quat::from_array(p.rotation);
            if roles[p.kind as usize] == ScatterRole::Entity {
                out.entities
                    .push((u32::from(p.kind), at, q, Vec3::from_array(p.scale)));
            } else {
                out.set.instances.push(Instance::new(
                    at,
                    q,
                    Vec3::from_array(p.scale),
                    p.kind,
                    p.tags,
                ));
            }
        }
    }
    // An entity kind's copies are scene entities (a lamp prefab with its
    // light), the rest the instance set's.
    let mut lay = |laid: Vec<og_worldgen::spline::Laid>| {
        for l in laid {
            let at = Vec3::new(l.at[0] as f32, l.at[1] as f32, l.at[2] as f32);
            if roles[usize::from(l.kind)] == ScatterRole::Entity {
                out.entities
                    .push((u32::from(l.kind), at, l.rotation, l.scale));
            } else {
                out.set
                    .instances
                    .push(Instance::new(at, l.rotation, l.scale, l.kind, l.tags));
            }
        }
    };
    // Copies along the projected terrain's roads.
    if let Some(roads) = &input.roads {
        let f = surface.ok_or("scatter roads need project")?;
        lay(super::roads::along(f, roads, &|k| {
            kind_of(k, "roads.along").map(|_| ())
        })?);
    }
    // And along its plots' edges.
    if let Some(plots) = &input.plots {
        let f = surface.ok_or("scatter plots need project")?;
        lay(super::plots::along(f, plots, &|k| {
            kind_of(k, "plots.along").map(|_| ())
        })?);
    }
    Ok(out)
}

/// Layer `l`'s density map over `ground`'s samples: at each, the copies
/// per square metre the CPU would place there (its [`place::Kernel::chance`]
/// and [`place::Kernel::radius_at`] through [`keep`]) as a share of the most (the
/// second value, at a chance of 1 and the least radius); 0 where one of
/// `edits` erases its kind.
fn gpu_map(
    g: &Ground,
    ground: &Ground2,
    l: &Layer,
    edits: &[place::Edit],
) -> Result<(Vec<u8>, f64), String> {
    let r0 = f64::from(l.radius[0]);
    let spread = if l.radius_field.is_some() {
        l.radius[1] / l.radius[0]
    } else {
        1.0
    };
    let keep = keep(l.rounds, spread)?;
    let kernel = place::Kernel::new(g, std::slice::from_ref(l))?;
    let most = lerp_at(&keep.chance, 1.0);
    let (columns, rows) = (ground.region.columns(), ground.region.rows());
    let [sx, sz] = ground.lattice.spacing;
    let mut map = vec![0u8; columns * rows];
    for r in 0..rows {
        for c in 0..columns {
            let (x, z) = (c as f64 * sx, r as f64 * sz);
            let wide = (f64::from(kernel.radius_at(0, x, z)) / r0) as f32;
            let share = lerp_at(&keep.chance, kernel.chance(0, x, z)) / most
                * lerp_at(&keep.radius, wide)
                / keep.radius[0].1;
            let erased = edits.iter().any(|e| e.erases(l.kind, x, z));
            map[r * columns + c] = if erased {
                0
            } else {
                (share.clamp(0.0, 1.0) * 255.0).round() as u8
            };
        }
    }
    Ok((map, most))
}

/// 1 at `ground`'s samples within distance `d` of a sample where map `m`
/// is above 0, for each `(m, d)` of `near`; 0 elsewhere. Sampled between
/// samples as a mask above 0, it keeps a layer clear of the GPU layers'
/// copies to the lattice's spacing, as a GPU layer clears an instance
/// layer's copies by its samples ([`gpu_layer`]).
fn clear_of(ground: &Ground2, near: &[(&[u8], f32)]) -> Field<f32> {
    let (columns, rows) = (ground.region.columns(), ground.region.rows());
    let [sx, sz] = ground.lattice.spacing;
    let mut out = vec![0u8; columns * rows];
    for (m, d) in near {
        let d = f64::from(*d);
        let (wc, wr) = ((d / sx).ceil() as usize, (d / sz).ceil() as usize);
        for r in 0..rows {
            for c in 0..columns {
                if m[r * columns + c] == 0 {
                    continue;
                }
                for rr in r.saturating_sub(wr)..(r + wr + 1).min(rows) {
                    for cc in c.saturating_sub(wc)..(c + wc + 1).min(columns) {
                        let (dx, dz) = ((cc as f64 - c as f64) * sx, (rr as f64 - r as f64) * sz);
                        if dx * dx + dz * dz < d * d {
                            out[rr * columns + cc] = 1;
                        }
                    }
                }
            }
        }
    }
    Field::from_fn(ground.region, |c, r| f32::from(out[r * columns + c]))
}

/// Layer `index`'s GPU layer from its density map `(map, most)`
/// ([`gpu_map`]): 0 within the larger footprint of the instance layers'
/// copies (`cpu`, `placed`).
fn gpu_layer(
    ground: &Ground2,
    index: usize,
    l: &Layer,
    (mut map, most): (Vec<u8>, f64),
    cpu: &[Layer],
    placed: &[place::Placed],
) -> Result<GpuLayer, String> {
    let r0 = f64::from(l.radius[0]);
    let (columns, rows) = (ground.region.columns(), ground.region.rows());
    let [sx, sz] = ground.lattice.spacing;
    for p in placed {
        // A pin keeps the larger of its kind's and this layer's footprint.
        let d = cpu
            .iter()
            .filter(|o| o.kind == p.kind)
            .map(|o| o.footprint)
            .fold(l.footprint, f32::max);
        if d <= 0.0 {
            continue;
        }
        let d = f64::from(d);
        let span = |v: f64, s: f64, n: usize| {
            let lo = ((v - d) / s).ceil().max(0.0) as usize;
            let hi = (((v + d) / s).floor().max(-1.0) + 1.0).min(n as f64) as usize;
            lo..hi
        };
        for r in span(p.at[2], sz, rows) {
            for c in span(p.at[0], sx, columns) {
                let (dx, dz) = (c as f64 * sx - p.at[0], r as f64 * sz - p.at[2]);
                if dx * dx + dz * dz < d * d {
                    map[r * columns + c] = 0;
                }
            }
        }
    }
    let density = (most / (r0 * r0)) as f32;
    if !density.is_finite() || density > 400.0 {
        return Err(format!(
            "scatter layer {index}: a gpu layer of radius {r0} m places {density:.0} copies per square metre, past 400"
        ));
    }
    Ok(GpuLayer {
        index,
        kind: u32::from(l.kind),
        columns: columns as u32,
        rows: rows as u32,
        map,
        density,
        seed: l.seed,
        scale: l.scale,
        scale_skew: l.scale_skew,
        jitter: l.jitter,
        tilt: l.tilt,
        sink: l.sink,
        girth: l.girth,
        align: l.align,
        footprint: l.footprint,
        priority: l.priority,
    })
}

/// `c`, given for a set's first plant, about the stem of another.
fn fitted(c: &ScatterCollider, own: &individuals::Drawn) -> ScatterCollider {
    let (girth, height) = (own.girth, own.height);
    ScatterCollider {
        shape: c.shape,
        size: c.size.map(|[x, y, z]| [x * girth, y * height, z * girth]),
        radius: c.radius.map(|r| r * girth),
        height: c.height.map(|h| h * height),
        offset: c.offset.map(|[x, y, z]| [x * girth, y * height, z * girth]),
    }
}

pub(crate) fn collider(c: &ScatterCollider) -> serde_json::Value {
    let shape = match c.shape {
        ScatterShape::Box => "box",
        ScatterShape::Sphere => "sphere",
        ScatterShape::Capsule => "capsule",
        ScatterShape::Capsules => "capsules",
        ScatterShape::Cylinder => "cylinder",
        ScatterShape::Cone => "cone",
    };
    let mut v = json!({"shape": shape});
    if let Some(size) = c.size {
        v["size"] = json!(size);
    }
    if let Some(r) = c.radius {
        v["radius"] = json!(r);
    }
    if let Some(h) = c.height {
        v["height"] = json!(h);
    }
    if let Some(o) = c.offset {
        v["offset"] = json!(o);
    }
    v
}

fn make(
    root: &std::path::Path,
    s: &Source,
    graph: &Graph,
    sets: &Sets,
    libraries: &Result<district::Libraries, String>,
) -> Result<(Document, Vec<Source>), String> {
    let input: ScatterInput = s.input()?;
    let mut placed = placement(s, graph)?;
    if let Some(i) = placed.outside.first() {
        return Err(format!("scatter point {i}: outside projected terrain"));
    }
    if let Some(i) = placed.holes.first() {
        return Err(format!("scatter point {i}: in a terrain hole"));
    }
    let mut doc = s
        .scene
        .as_ref()
        .ok_or("scatter needs its checked record context")?
        .as_ref()
        .clone();
    // A plant's copies differ, and are its individuals where it has a set.
    let models: Vec<_> = input
        .kinds
        .iter()
        .map(|k| match &k.target {
            ScatterTarget::Model { asset } => sets.get(&graph.outputs[&asset.id].asset),
            ScatterTarget::Prefab { .. } => None,
        })
        .collect();
    let relief = (input.project.as_ref())
        .filter(|_| models.iter().flatten().any(|m| m.len() > 1))
        .map(|r| terrain::get(s, &graph.outputs[&r.id].asset)?.surface())
        .transpose()?
        .map(crate::cook::systems::terrain::Relief::of);
    let drawn = individuals::settle(&mut placed, &models, relief.as_ref());
    let varied = |k: usize| models[k].map(|m| m[0].plant.variation);
    let tone =
        |k: usize, own: Option<f32>| own.or_else(|| Some(varied(k)?.color as f32)).unwrap_or(0.0);
    // The wind blows in what grows; dead wood has no leaves to catch it.
    let sway = |k: usize| {
        input.kinds[k]
            .sway
            .unwrap_or_else(|| models[k].map_or(0.0, |m| 1.0 - 0.9 * m[0].plant.loss.dead as f32))
    };
    let set_ref = json!({"$ogRef": format!("{}#{INSTANCES}", s.rel)});
    for (k, own) in drawn.iter().enumerate() {
        let kind = &input.kinds[own.kind];
        let (model, asset) = match &kind.target {
            ScatterTarget::Model { asset } => (true, &graph.outputs[&asset.id].asset),
            ScatterTarget::Prefab { asset } => (false, &graph.outputs[&asset.id].asset),
        };
        let asset = og_bundle::runtime::individual_id(asset, own.individual);
        let role = kind.role.unwrap_or(ScatterRole::Draw);
        if role != ScatterRole::Entity && !model {
            return Err(format!(
                "scatter kind {k}: a prefab's copies are entities (role entity)"
            ));
        }
        if (role == ScatterRole::Collide) != kind.collider.is_some() {
            return Err(format!(
                "scatter kind {k}: a collider is for role collide, which needs one"
            ));
        }
        if role == ScatterRole::Entity
            || !placed
                .set
                .instances
                .iter()
                .any(|i| usize::from(i.kind) == k)
        {
            continue;
        }
        let mut components = json!({
            "og.Transform": {"position": [0, 0, 0], "quaternion": [0, 0, 0, 1], "scale": [1, 1, 1]},
            "og.GroundCover": {
                "instances": set_ref,
                "kind": k,
                "colorVariation": tone(own.kind, kind.color_variation),
                "hueVariation": tone(own.kind, kind.hue_variation),
            },
            "og.CoverModel": {"model": {"$ogRef": asset}, "sway": sway(own.kind)},
        });
        if let Some(c) = &kind.collider {
            let mut c = collider(&fitted(c, own));
            c["instances"] = set_ref.clone();
            c["instanceKind"] = json!(k);
            components["og.Collider"] = c;
        }
        let name = match own.individual {
            0 => format!("kind-{k}"),
            at => format!("kind-{}-{at}", own.kind),
        };
        doc.scene.entities.push(
            serde_json::from_value(json!({"name": name, "components": components}))
                .map_err(|e| e.to_string())?,
        );
    }
    // A GPU layer: an og.GroundCover over the projected terrain, placed
    // from its density map wherever the terrain is drawn.
    let terrain = input
        .project
        .as_ref()
        .map(|r| graph.outputs[&r.id].asset.clone());
    for l in &placed.gpu {
        let kind = &input.kinds[l.kind as usize];
        let ScatterTarget::Model { asset } = &kind.target else {
            return Err(format!(
                "scatter kind {}: a gpu layer draws a model",
                l.kind
            ));
        };
        let map = format!("{}#{}", s.rel, density_output(l.index));
        let shape = varied(l.kind as usize).map_or((0.0, 0.0), |v| {
            (v.height.max(v.crown) as f32, v.lean as f32)
        });
        let components = json!({
            "og.Transform": {"position": [0, 0, 0], "quaternion": [0, 0, 0, 1], "scale": [1, 1, 1]},
            "og.GroundCover": {
                "data": {"$ogRef": terrain},
                "layers": 0,
                "densityMap": {"$ogRef": map},
                "minScale": l.scale[0],
                "maxScale": l.scale[1],
                "scaleSkew": l.scale_skew,
                "scaleJitter": l.jitter.max(shape.0),
                "tilt": l.tilt.max(shape.1).to_degrees(),
                "sink": l.sink,
                "girth": l.girth,
                "align": l.align,
                "seed": l.seed,
                "footprint": l.footprint,
                "priority": l.priority,
                "colorVariation": tone(l.kind as usize, kind.color_variation),
                "hueVariation": tone(l.kind as usize, kind.hue_variation),
            },
            "og.CoverModel": {
                "model": {"$ogRef": graph.outputs[&asset.id].asset},
                "density": l.density,
                "sway": sway(l.kind as usize),
            },
        });
        doc.scene.entities.push(
            serde_json::from_value(
                json!({"name": format!("layer-{}", l.index), "components": components}),
            )
            .map_err(|e| e.to_string())?,
        );
        doc.densities.push((
            l.index,
            [l.columns, l.rows],
            std::sync::Arc::new(l.map.clone()),
        ));
    }
    for (i, (k, p, q, scale)) in placed.entities.iter().enumerate() {
        let own = &drawn[*k as usize];
        let (model, asset) = match &input.kinds[own.kind].target {
            ScatterTarget::Model { asset } => (true, &graph.outputs[&asset.id].asset),
            ScatterTarget::Prefab { asset } => (false, &graph.outputs[&asset.id].asset),
        };
        let asset = og_bundle::runtime::individual_id(asset, own.individual);
        doc.scene.entities.push(serde_json::from_value(json!({
            "name": format!("point-{i}"),
            "model": model.then(|| json!({"$ogRef": asset})),
            "prefab": (!model).then(|| json!({"$ogRef": asset})),
            "components": {"og.Transform": {"position":p.to_array(), "quaternion":q.to_array(), "scale":scale.to_array()}}
        })).map_err(|e| e.to_string())?);
    }
    if let Some(site) = doc.site("") {
        for (i, entity) in doc.scene.entities.iter().enumerate() {
            let path = format!("/entities/{i}");
            doc.sites.insert(path.clone(), site.clone());
            for (component, fields) in &entity.components {
                for field in fields.keys() {
                    doc.sites.insert(
                        format!("{path}/components/{component}/{field}"),
                        site.clone(),
                    );
                }
            }
        }
    }
    // The road surfaces: one model, drawn by an entity at the scatter's
    // (the terrain's) frame.
    let mut model = None;
    let mut collider = None;
    if let Some(roads) = &input.roads {
        let field = input
            .project
            .as_ref()
            .map(|r| terrain::get(s, &graph.outputs[&r.id].asset)?.surface())
            .transpose()?
            .ok_or("scatter roads need project")?;
        let (libraries, generated) = libraries.as_ref().map_err(Clone::clone)?;
        let library = libraries
            .get(&graph.outputs[&roads.materials.id].asset)
            .ok_or_else(|| {
                format!(
                    "scatter roads: `{}` is not a material library content ID",
                    roads.materials.id
                )
            })?;
        let rel = format!("{}#{}", s.rel, super::roads::ROADS);
        let (glb, solid, images) = super::roads::surface(field, roads, &rel, library, generated)?;
        let solid_rel = format!("{}#{}", s.rel, super::roads::ROADS_COLLISION);
        let mut collision =
            Source::made(root, solid_rel.clone(), &crate::cook::model::MODEL, solid);
        // Made after the sources' models were loaded, as the surface's.
        collision.gltf = Some(crate::cook::model::load_with(&collision.bytes, &|f| {
            Err(format!("{f}: a collider names no files"))
        })?);
        collision.settings.role = crate::cook::conform::ModelRole::Architecture;
        collider = Some(collision);
        let mut source = Source::made(root, rel.clone(), &crate::cook::model::MODEL, glb);
        let read = |file: &str| {
            images
                .get(file)
                .cloned()
                .ok_or_else(|| format!("{file}: not a map of the road materials"))
        };
        source.gltf = Some(crate::cook::model::load_with(&source.bytes, &read)?);
        source.settings.files = images.into_iter().map(|(k, v)| (k, v.into())).collect();
        source.settings.role = crate::cook::conform::ModelRole::Architecture;
        model = Some(source);
        doc.scene.entities.push(
            serde_json::from_value(json!({
                "name": "roads",
                "model": {"$ogRef": rel},
                "static": true,
                "components": {
                    "og.Transform": {"position": [0, 0, 0], "quaternion": [0, 0, 0, 1], "scale": [1, 1, 1]},
                    "og.Model": {"castShadow": roads.cast_shadows.unwrap_or(false)},
                },
            }))
            .map_err(|e| e.to_string())?,
        );
        // The roads and their bridges stand: a trimesh of the same solid.
        doc.scene.entities.push(
            serde_json::from_value(json!({
                "name": "roads-collision",
                "components": {
                    "og.Transform": {"position": [0, 0, 0], "quaternion": [0, 0, 0, 1], "scale": [1, 1, 1]},
                    "og.Collider": {"shape": "trimesh", "mesh": {"$ogRef": solid_rel}},
                },
            }))
            .map_err(|e| e.to_string())?,
        );
    }
    doc.instances = Some(std::sync::Arc::new(placed.set.encode()));
    Ok((doc, model.into_iter().chain(collider).collect()))
}

pub(crate) fn expand(
    root: &std::path::Path,
    sources: &mut Vec<Source>,
    graph: &Graph,
    form: og_core::form::Form,
) {
    let libraries = district::libraries(sources, form);
    let sets = individuals::sets(sources);
    let mut models = Vec::new();
    for source in sources.iter_mut() {
        if source.scene.as_ref().is_none()
            || graph
                .nodes
                .get(&source.rel)
                .is_none_or(|n| n.entry.factory != "scatter")
            || source.error.is_some()
        {
            continue;
        }
        let made = match &sets {
            Ok(sets) => make(root, source, graph, sets, &libraries),
            Err(e) => Err(e.clone()),
        };
        match made {
            Ok((doc, model)) => {
                source.scene = Some(std::sync::Arc::new(doc));
                models.extend(model);
            }
            Err(error) => source.error = Some(error),
        }
    }
    for mut m in models {
        m.hash = crate::cook::pipeline::stage::source_hash(&m);
        sources.push(m);
    }
}
