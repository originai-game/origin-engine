//! Place stages: instances over a region by the rules a game states, from
//! its fields (slope, material, moisture, any mask), placed by og-cover's
//! kernel, the one ground cover grows by.
//!
//! - [`density`] turns fields into a 0..1 density field, the product of a
//!   [`Band`] of each; [`ids`] makes a material id field a mask for it.
//! - [`place`] places each [`Layer`] (a species), highest priority first,
//!   by og-cover's Matérn grid: candidates no closer to each other than
//!   the larger of their radii, kept with the chance of the layer's density
//!   times its cluster's edge, outside its exclusions and clear of the
//!   layers placed before it by the larger footprint; then stood on the
//!   ground. A copy at a cluster's edge stands that share of the way along
//!   its scale range.
//! - [`pack`] stores them at 32 bytes each ([`Instance`]).
//!
//! **Seamless by construction**: the kernel's candidates stand on a grid
//! fixed to the world and a decision reads only what lies within [`reach`]
//! of it, so a region whose halo covers the reach decides every instance
//! of its interior exactly as its neighbours and any larger region do.
//! Each region returns the instances it owns: its interior from its first
//! sample up to, not including, its last (the next tile's first), so tiles
//! together hold each instance once.
//!
//! The kernel's integers (positions in 1/256 m, the fields in Q16) and
//! hashes: the same bits on every host, and on the GPU where a renderer
//! places the same rules.

use crate::edit::Shape;
use crate::region::{Field, Lattice, Region};
use og_cover::fixed::{NONE, ONE, UNITS};
use og_cover::grid::Area;
use og_cover::raster::{FORMAT_HEIGHT, FORMAT_SHARE, Raster, Rasters, Texels, height_of};
use og_cover::rules as cover;
use og_render_data::instances::{Instance, InstanceSet};

/// A range of a field: 1 inside `[min, max]`, falling to 0 over `fade`
/// past either end along og-cover's fade curve (smoothstep; 0: a hard
/// edge).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub min: f32,
    pub max: f32,
    pub fade: f32,
}

impl Band {
    pub fn at(&self, v: f32) -> f32 {
        if v >= self.min && v <= self.max {
            return 1.0;
        }
        if self.fade <= 0.0 {
            return 0.0;
        }
        let d = if v < self.min {
            self.min - v
        } else {
            v - self.max
        };
        let t = (1.0 - d / self.fade).clamp(0.0, 1.0);
        og_cover::fixed::smooth((t * ONE as f32) as u32) as f32 / ONE as f32
    }
}

/// Density from fields: at each sample, the product of each term's band of
/// its field there (1 with no terms). Every field must be over `region`.
pub fn density(region: Region, terms: &[(&Field<f32>, Band)]) -> Result<Field<f32>, String> {
    if let Some((f, _)) = terms.iter().find(|(f, _)| f.region != region) {
        return Err(format!(
            "a density term's field is over {:?}, not the region {region:?}",
            f.region
        ));
    }
    let columns = region.columns();
    Ok(Field::from_fn(region, |c, r| {
        terms
            .iter()
            .fold(1.0, |d, (f, b)| d * b.at(f.data[r * columns + c]))
    }))
}

/// 1 where an id field (a material or biome map) holds one of `ids`, else 0.
pub fn ids<T: Copy + Into<u32>>(field: &Field<T>, ids: &[u32]) -> Field<f32> {
    let columns = field.region.columns();
    Field::from_fn(field.region, |c, r| {
        f32::from(u8::from(ids.contains(&field.data[r * columns + c].into())))
    })
}

/// Patches a layer gathers into: a candidate is kept where og-cover's
/// value noise of `scale`-metre patches (0 to 1, about half of it past
/// 0.5) rises past `threshold`, its edge thinning over a band of 0.1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    pub scale: f32,
    pub threshold: f32,
}

/// Where a layer places nothing, in the world frame (metres along x, z).
#[derive(Clone, Debug, PartialEq)]
pub enum Exclusion {
    /// Where field `field` (an index into [`Ground::fields`]) is at least
    /// `threshold` (both read as 0 to 1).
    Mask { field: usize, threshold: f32 },
    /// Within `radius` of `centre`.
    Circle { centre: [f64; 2], radius: f64 },
    /// Inside a polygon (even-odd).
    Polygon { points: Vec<[f64; 2]> },
    /// Within `width / 2` of a polyline (a road, a river).
    Path { points: Vec<[f64; 2]>, width: f64 },
}

/// One species: what it places and by which rules. The zero value places
/// nothing (no radius).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    /// Its instances' kind.
    pub kind: u16,
    /// Bits every one of its instances carries.
    pub tags: u32,
    pub seed: u32,
    /// The field (an index into [`Ground::fields`], 0 to 1) a candidate
    /// is kept with the probability of; `None`: every one.
    pub density: Option<usize>,
    /// The least distance between two of its instances: `radius[0]` where
    /// `radius_field` is 0 (or with no field), `radius[1]` where it is 1;
    /// two keep apart by the larger of theirs. Up to 64 m.
    pub radius: [f32; 2],
    pub radius_field: Option<usize>,
    /// Poisson rounds: each fills the gaps the last left (more fill
    /// tighter and widen the [`reach`]).
    pub rounds: u32,
    /// Layers of a higher priority are placed first; equal priorities in
    /// their order.
    pub priority: u32,
    /// How far its instances keep from those of every layer placed before
    /// it: the larger of the two footprints (up to 64 m). 0: none.
    pub footprint: f32,
    pub cluster: Option<Cluster>,
    pub exclude: Vec<Exclusion>,
    /// How far its instances lean with the ground: 0 upright, 1 along its
    /// normal.
    pub align: f32,
    /// The range of its instances' uniform scale.
    pub scale: [f32; 2],
    /// How their scales lean in that range (og-cover's `skewed`,
    /// `t^(2^skew)`): 0 evenly.
    pub scale_skew: f32,
    /// The field (0 to 1) that grades their sizes: where it is 0 they
    /// stand at `scale[0]`'s end of the range, where it is 1 at
    /// `scale[1]`'s, three quarters the field and a quarter each one's own
    /// skewed draw; `None`: the draw alone.
    pub scale_field: Option<usize>,
    /// How far each axis's scale strays from the uniform one, as a share
    /// either way (0: uniform): a flatter, longer or squatter stone.
    pub jitter: f32,
    /// The most each copy leans from the up it is aligned to (radians), in
    /// a random direction: a stone fallen on its side, a tree's lean.
    pub tilt: f32,
    /// How deep each copy is set into the ground: metres at scale 1, times
    /// one plus the ground's gradient.
    pub sink: f32,
    /// How far out its foot reaches (metres at scale 1): it is set in as
    /// much deeper as the ground falls away under that.
    pub girth: f32,
}

/// What the layers are placed over: the lattice, the region (its halo
/// included) and its fields, each over that region.
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    pub lattice: Lattice,
    pub region: Region,
    /// Heights in metres: the instances stand on it and align to its
    /// normal. `None`: on y = 0, upright.
    pub height: Option<&'a Field<f32>>,
    /// The fields layers name by index (densities, radii, masks).
    pub fields: &'a [&'a Field<f32>],
}

/// One placed instance in the world frame, before it is stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Metres: x and z where it was drawn, y the ground's height there.
    pub at: [f64; 3],
    /// A unit quaternion (x, y, z, w): a turn about y, then up along the
    /// aligned normal.
    pub rotation: [f32; 4],
    /// Its scale along its own x, y and z.
    pub scale: [f32; 3],
    pub kind: u16,
    pub tags: u32,
}

/// Metres in the kernel's units.
fn units(m: f64) -> i32 {
    (m * f64::from(UNITS)).round() as i32
}

/// A 0..1 value as a Q16 share.
fn share(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * ONE as f32) as u32
}

/// How far from an instance its decision reads (metres): a region decides
/// its interior exactly when its halo reaches this far.
pub fn reach(layers: &[Layer]) -> f64 {
    let rules: Vec<cover::Rule> = layers.iter().map(rule).collect();
    f64::from(og_cover::grid::reach(&rules)) / f64::from(UNITS)
}

/// `l` as og-cover's rule; its fields are rasters of the same index.
fn rule(l: &Layer) -> cover::Rule {
    let raster = |f: Option<usize>| f.map_or(NONE, |f| f as u32);
    let pts = |p: &[[f64; 2]]| p.iter().map(|[x, z]| [units(*x), units(*z)]).collect();
    cover::Rule {
        kind: l.kind,
        tags: l.tags,
        seed: l.seed,
        radius: l.radius.map(|r| units(f64::from(r)).max(0) as u32),
        radius_raster: raster(l.radius_field),
        rounds: l.rounds,
        priority: l.priority,
        footprint: units(f64::from(l.footprint)).max(0) as u32,
        density: raster(l.density),
        presence: None,
        cluster: l.cluster.map(|c| cover::Cluster {
            scale: units(f64::from(c.scale)).max(1) as u32,
            threshold: share(c.threshold),
            band: 6_554,
        }),
        masks: l
            .exclude
            .iter()
            .filter_map(|e| match e {
                // Rounded up: a threshold just above 0 holds wherever the
                // field is above 0.
                Exclusion::Mask { field, threshold } => Some(cover::Mask {
                    raster: *field as u32,
                    threshold: (threshold.clamp(0.0, 1.0) * ONE as f32).ceil() as u32,
                }),
                _ => None,
            })
            .collect(),
        exclude: l
            .exclude
            .iter()
            .filter_map(|e| match e {
                Exclusion::Mask { .. } => None,
                Exclusion::Circle { centre, radius } => Some(cover::Exclusion::Circle {
                    centre: [units(centre[0]), units(centre[1])],
                    radius: units(*radius).max(0) as u32,
                }),
                Exclusion::Polygon { points } => Some(cover::Exclusion::Polygon {
                    points: pts(points),
                }),
                Exclusion::Path { points, width } => Some(cover::Exclusion::Path {
                    points: pts(points),
                    width: units(*width).max(0) as u32,
                }),
            })
            .collect(),
        depth: cover::ANY_DEPTH,
        shade: None,
        moisture: None,
        road: None,
        slope: None,
        fallen: None,
        canopy: 0,
        shape: cover::Shape {
            scale: l.scale,
            skew: (l.scale_skew * 256.0).round() as i32,
            grade: raster(l.scale_field),
            jitter: share(l.jitter),
            align: l.align,
            tilt: l.tilt,
            sink: l.sink,
            girth: l.girth,
            edge_scale: 1.0,
        },
    }
}

/// Layers ready to place over a ground: og-cover's rules, its rasters of
/// the ground's fields (Q16, clamped to 0..1) and heights, and the area
/// the region's samples span.
pub struct Kernel<'a> {
    ground: Ground<'a>,
    layers: &'a [Layer],
    rules: Vec<cover::Rule>,
    table: Vec<Raster>,
    texels: Vec<Vec<u32>>,
    cover: cover::Ground,
}

impl Texels for Kernel<'_> {
    fn texel(&self, raster: u32, c: u32, r: u32) -> u32 {
        let t = &self.table[raster as usize];
        self.texels[raster as usize][(r * t.size[0] + c) as usize]
    }
}

impl<'a> Kernel<'a> {
    /// Checks `layers` against `ground` and readies them.
    pub fn new(ground: &Ground<'a>, layers: &'a [Layer]) -> Result<Self, String> {
        let Ground {
            lattice,
            region,
            height,
            fields,
        } = *ground;
        if !(lattice.spacing.iter().all(|s| s.is_finite() && *s > 0.0)) {
            return Err("the lattice's spacing must be finite and above 0".into());
        }
        if region.columns() < 2 || region.rows() < 2 {
            return Err("the region needs at least 2 × 2 samples".into());
        }
        if let Some(f) = height
            .into_iter()
            .chain(fields.iter().copied())
            .find(|f| f.region != region)
        {
            return Err(format!(
                "a field is over {:?}, not the region {region:?}",
                f.region
            ));
        }
        for (i, l) in layers.iter().enumerate() {
            let field_ok = |f: Option<usize>| f.is_none_or(|f| f < fields.len());
            let masks_ok = l.exclude.iter().all(|e| match e {
                Exclusion::Mask { field, threshold } => {
                    *field < fields.len() && threshold.is_finite()
                }
                Exclusion::Polygon { points } => {
                    points.len() >= 3 && points.iter().flatten().all(|v| v.is_finite())
                }
                Exclusion::Path { points, width } => {
                    points.len() >= 2
                        && width.is_finite()
                        && points.iter().flatten().all(|v| v.is_finite())
                }
                Exclusion::Circle { centre, radius } => {
                    radius.is_finite() && centre.iter().all(|v| v.is_finite())
                }
            });
            let [r0, r1] = l.radius;
            if !(r0.is_finite() && r1.is_finite() && r0 > 0.0 && r1 >= r0 && r1 <= 64.0)
                || !(1..=64).contains(&l.rounds)
                || !field_ok(l.density)
                || !field_ok(l.radius_field)
                || !field_ok(l.scale_field)
                || !masks_ok
                || !(l.footprint.is_finite() && (0.0..=64.0).contains(&l.footprint))
                || !l.scale.iter().all(|s| s.is_finite() && *s >= 0.0)
                || !(-4.0..=4.0).contains(&l.scale_skew)
                || !((0.0..=1.0).contains(&l.jitter)
                    && (0.0..=1.6).contains(&l.tilt)
                    && (0.0..=64.0).contains(&l.sink)
                    && (0.0..=64.0).contains(&l.girth))
                || !l.align.is_finite()
                || l.cluster.is_some_and(|c| {
                    !(c.scale.is_finite() && c.scale > 0.0 && c.threshold.is_finite())
                })
            {
                return Err(format!(
                    "layer {i}: needs a finite radius above 0 and up to 64 m with radius[1] ≥ radius[0], 1 to 64 rounds, fields and masks among the ground's, polygons of 3 points, paths of 2, a footprint of 0 to 64 m, a finite scale and align, a scale skew of -4 to 4, a jitter of 0 to 1, a sink and girth of 0 to 64 m, a tilt of 0 to 1.6 and a cluster scale above 0"
                ));
            }
        }
        let corners = [
            lattice.position(region.index(0, 0)),
            lattice.position(region.index(region.columns() - 1, region.rows() - 1)),
        ];
        let least = lattice.spacing[0].min(lattice.spacing[1]);
        if corners
            .iter()
            .flatten()
            .any(|v| v.abs() > 8.0e6 || v.abs() / least > 8.0e6)
        {
            return Err(
                "the region must lie within 8,000 km of the world's origin and 8 million samples of it"
                    .into(),
            );
        }
        // Each field a raster over the region's samples, then the heights.
        let first = region.index(0, 0).map(|v| v as i32);
        let size = [region.columns() as u32, region.rows() as u32];
        let raster = |format| Raster::new(first, size, lattice.spacing, [0.0; 2], format);
        let mut table: Vec<Raster> = fields.iter().map(|_| raster(FORMAT_SHARE)).collect();
        let mut texels: Vec<Vec<u32>> = fields
            .iter()
            .map(|f| f.data.iter().map(|v| share(*v)).collect())
            .collect();
        let height_raster = height.map(|h| {
            table.push(raster(FORMAT_HEIGHT));
            texels.push(h.data.iter().map(|v| height_of(*v) as u32).collect());
            table.len() as u32 - 1
        });
        Ok(Kernel {
            ground: *ground,
            layers,
            rules: layers.iter().map(rule).collect(),
            table,
            texels,
            cover: cover::Ground {
                height: height_raster,
                ..cover::Ground::default()
            },
        })
    }

    fn rasters(&self) -> Rasters<'_> {
        Rasters {
            table: &self.table,
            texels: self,
        }
    }

    /// The share of layer `layer`'s candidates [`place`] keeps at world
    /// `(x, z)` before spacing them: 0 in an exclusion, else its density
    /// there times its cluster's edge. A density map of a layer placed
    /// elsewhere (on the GPU) from it and [`intensity`] has the copies per
    /// square metre `place` would.
    pub fn chance(&self, layer: usize, x: f64, z: f64) -> f32 {
        let r = &self.rules[layer];
        let (ux, uz) = (units(x), units(z));
        if r.exclude.iter().any(|e| e.holds(ux, uz)) {
            return 0.0;
        }
        let prep = cover::prepare(r, &self.cover, &self.table);
        let [keep, _] = cover::chance(&[(r, prep)], 0, &self.cover, &self.rasters(), ux, uz);
        keep as f32 / ONE as f32
    }

    /// Layer `layer`'s least spacing at world `(x, z)` (metres): its
    /// radius field between `radius[0]` and `radius[1]`.
    pub fn radius_at(&self, layer: usize, x: f64, z: f64) -> f32 {
        let r = &self.rules[layer];
        let t = self.rasters().share(r.radius_raster, units(x), units(z), 0);
        let units = r.radius[0] + og_cover::fixed::mul_shr(r.radius[1] - r.radius[0], t, 16);
        units as f32 / UNITS as f32
    }

    /// The instances the region owns, layer by layer in placement order,
    /// each layer's in the order of its world cells (rows from -z, then
    /// columns from -x).
    pub fn place(&self) -> Result<Vec<Placed>, String> {
        let Ground {
            lattice,
            region,
            height,
            ..
        } = self.ground;
        let lo = lattice.position(region.index(0, 0));
        let hi = lattice.position(region.index(region.columns() - 1, region.rows() - 1));
        let own_lo = lattice.position(region.start);
        let own_hi = lattice.position([
            region.start[0] + i64::from(region.size[0]) - 1,
            region.start[1] + i64::from(region.size[1]) - 1,
        ]);
        let area = Area {
            lo: lo.map(units),
            hi: hi.map(|v| units(v) + 1),
        };
        let own = Area {
            lo: own_lo.map(units),
            hi: own_hi.map(units),
        };
        let rasters = self.rasters();
        let copies = og_cover::grid::place(&self.cover, &self.rules, &rasters, area, own)?;
        Ok(copies
            .iter()
            .map(|c| {
                let rule = &self.rules[c.rule as usize];
                let s = og_cover::copy::shape(rule, &self.cover, &rasters, c);
                let l = &self.layers[c.rule as usize];
                let [x, z] = [c.x, c.z].map(|v| f64::from(v) / f64::from(UNITS));
                // On the triangles the terrain draws and collides with.
                let ground = height.map_or(0.0, |h| crate::ground::clamped(&lattice, h, x, z));
                Placed {
                    at: [x, f64::from(ground + s.y), z],
                    rotation: s.rotation,
                    scale: s.scale,
                    kind: l.kind,
                    tags: l.tags,
                }
            })
            .collect())
    }
}

/// Places `layers` over `ground` (see the module's doc): the instances the
/// region owns, layer by layer in placement order, each layer's in the
/// order of its world cells (rows from -z, then columns from -x).
pub fn place(ground: &Ground, layers: &[Layer]) -> Result<Vec<Placed>, String> {
    Kernel::new(ground, layers)?.place()
}

/// A hand edit over placed copies, applied after every layer is placed and
/// in order, each over the copies the edits before it left. An edit never
/// moves the copies it keeps, so erasing a clearing leaves the trees
/// around it where they were; it reads only a copy's own position, so a
/// region decides its copies exactly as its neighbours do.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Erases the copies of `kinds` (empty: every kind) inside `area`.
    Exclude { area: Shape, kinds: Vec<u16> },
    /// Erases the copies of `kinds` (empty: every kind) outside `area`.
    Include { area: Shape, kinds: Vec<u16> },
    /// Adds `pins` as they are, after erasing the copies of `kinds`
    /// (empty: every kind) inside `area` and within `clear` metres of a pin.
    Pin {
        pins: Vec<Pin>,
        area: Option<Shape>,
        clear: f64,
        kinds: Vec<u16>,
    },
}

/// One copy a game placed by hand, in the world frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    /// x and z in metres; y in metres above the ground there (0 stands on it).
    pub at: [f64; 3],
    /// A unit quaternion (x, y, z, w).
    pub quaternion: [f32; 4],
    pub scale: f32,
    pub kind: u16,
    pub tags: u32,
}

impl Edit {
    /// Whether it erases a copy of `kind` at world `(x, z)` (a pin's own
    /// copies are added after its erasing).
    pub fn erases(&self, kind: u16, x: f64, z: f64) -> bool {
        let named = |kinds: &[u16]| kinds.is_empty() || kinds.contains(&kind);
        match self {
            Edit::Exclude { area, kinds } => named(kinds) && area.distance(x, z) <= 0.0,
            Edit::Include { area, kinds } => named(kinds) && area.distance(x, z) > 0.0,
            Edit::Pin {
                pins,
                area,
                clear,
                kinds,
            } => {
                named(kinds)
                    && (area.as_ref().is_some_and(|a| a.distance(x, z) <= 0.0)
                        || (*clear > 0.0
                            && pins.iter().any(|q| {
                                let (dx, dz) = (x - q.at[0], z - q.at[2]);
                                dx * dx + dz * dz < clear * clear
                            })))
            }
        }
    }

    fn check(&self) -> Result<(), String> {
        match self {
            Edit::Exclude { area, .. } | Edit::Include { area, .. } => area.check(),
            Edit::Pin {
                pins, area, clear, ..
            } => {
                if let Some(a) = area {
                    a.check()?;
                }
                if !(clear.is_finite() && *clear >= 0.0) {
                    return Err(format!("clear must be finite and 0 or more, got {clear}"));
                }
                for (i, p) in pins.iter().enumerate() {
                    let q = p.quaternion;
                    let len = q.iter().map(|v| v * v).sum::<f32>();
                    if !p.at.iter().all(|v| v.is_finite())
                        || !q.iter().all(|v| v.is_finite())
                        || len < 1e-12
                        || !(p.scale.is_finite() && p.scale >= 0.0)
                    {
                        return Err(format!(
                            "pins[{i}]: needs a finite position, a non-zero quaternion and a finite scale of 0 or more"
                        ));
                    }
                }
                Ok(())
            }
        }
    }

    fn feed(&self, h: &mut StableHasher) {
        let kinds = |h: &mut StableHasher, k: &[u16]| {
            h.write_u32(k.len() as u32);
            k.iter().for_each(|k| h.write_u32(u32::from(*k)));
        };
        match self {
            Edit::Exclude { area, kinds: k } => {
                h.write_u32(0);
                area.feed(h);
                kinds(h, k);
            }
            Edit::Include { area, kinds: k } => {
                h.write_u32(1);
                area.feed(h);
                kinds(h, k);
            }
            Edit::Pin {
                pins,
                area,
                clear,
                kinds: k,
            } => {
                h.write_u32(2);
                h.write_u32(pins.len() as u32);
                for p in pins {
                    p.at.iter().for_each(|v| h.write_u64(v.to_bits()));
                    p.quaternion.iter().for_each(|v| hash_f32(h, *v));
                    hash_f32(h, p.scale);
                    h.write_u32(u32::from(p.kind));
                    h.write_u32(p.tags);
                }
                match area {
                    Some(a) => {
                        h.write_u32(1);
                        a.feed(h);
                    }
                    None => h.write_u32(0),
                }
                h.write_u64(clear.to_bits());
                kinds(h, k);
            }
        }
    }
}

/// `placed` (what [`place`] gave for `ground`) with `edits` carried out in
/// order (see [`Edit`]); pins stand on `ground`'s height and are kept where
/// the region owns them.
pub fn edit(
    ground: &Ground,
    mut placed: Vec<Placed>,
    edits: &[Edit],
) -> Result<Vec<Placed>, String> {
    for (i, e) in edits.iter().enumerate() {
        e.check().map_err(|e| format!("edits[{i}]: {e}"))?;
    }
    let Ground {
        lattice,
        region,
        height,
        ..
    } = *ground;
    let own_lo = lattice.position(region.start);
    let own_hi = lattice.position([
        region.start[0] + i64::from(region.size[0]) - 1,
        region.start[1] + i64::from(region.size[1]) - 1,
    ]);
    for e in edits {
        placed.retain(|p| !e.erases(p.kind, p.at[0], p.at[2]));
        if let Edit::Pin { pins, .. } = e {
            for q in pins {
                let (x, z) = (q.at[0], q.at[2]);
                if x < own_lo[0] || x >= own_hi[0] || z < own_lo[1] || z >= own_hi[1] {
                    continue;
                }
                let y = height
                    .and_then(|f| crate::ground::value(&lattice, f, x, z))
                    .map_or(0.0, |s| f64::from(s.height));
                let r = q.quaternion;
                let len = r.iter().map(|v| v * v).sum::<f32>().sqrt();
                placed.push(Placed {
                    at: [x, y + q.at[1], z],
                    rotation: r.map(|v| v / len),
                    scale: [q.scale; 3],
                    kind: q.kind,
                    tags: q.tags,
                });
            }
        }
    }
    Ok(placed)
}

/// Copies per square metre [`place`] keeps of a layer whose least radius
/// is 1 m, at `radius` m (1 or more: its radius field at 1), with `rounds`
/// rounds, where every candidate's [`Kernel::chance`] is `chance`: counted
/// over a flat 128 m square whose halo covers the [`reach`], so no edge
/// thins or crowds it (about 10,000 copies at a radius and chance of 1, a
/// count good to about 1 %). A least radius `r` has 1 / r² of it. Neither
/// is linear: a round's gaps refill in the next, so half the candidates
/// keep far more than half the copies, and candidates stand on the least
/// radius's grid, so a wider radius keeps more than its square says.
pub fn intensity(rounds: u32, radius: f32, chance: f32) -> Result<f64, String> {
    const SIDE: u32 = 128;
    let layer = Layer {
        radius: [1.0, radius.max(1.0)],
        radius_field: Some(1),
        rounds,
        density: Some(0),
        scale: [1.0, 1.0],
        ..Layer::default()
    };
    let halo = reach(std::slice::from_ref(&layer)).ceil() as u32 + 1;
    let region = Region {
        start: [0, 0],
        size: [SIDE + 1, SIDE + 1],
        halo,
    };
    let field = Field::from_fn(region, |_, _| chance.clamp(0.0, 1.0));
    let widest = Field::from_fn(region, |_, _| 1.0);
    let ground = Ground {
        lattice: Lattice {
            spacing: [1.0, 1.0],
        },
        region,
        height: None,
        fields: &[&field, &widest],
    };
    Ok(place(&ground, &[layer])?.len() as f64 / f64::from(SIDE * SIDE))
}

/// A uniform draw `t` (0..1) as its share of a scale range, leant by
/// `skew`: og-cover's `skewed` (`t^(2^skew)` between whole powers of two),
/// so the median instance stands `0.5^(2^skew)` of the way, at a skew of 1
/// a quarter; below 0 most stand near the top. 0 keeps `t`.
pub fn skewed(t: f32, skew: f32) -> f32 {
    let q = og_cover::fixed::skewed(share(t), (skew * 256.0).round() as i32);
    q as f32 / ONE as f32
}

/// `placed` stored about `origin` (metres), 32 bytes each.
pub fn pack(placed: &[Placed], origin: [f64; 3]) -> InstanceSet {
    InstanceSet::new(
        origin,
        placed
            .iter()
            .map(|p| {
                let local = [0, 1, 2].map(|k| (p.at[k] - origin[k]) as f32);
                Instance::new(
                    local.into(),
                    og_core::glam::Quat::from_array(p.rotation),
                    og_core::glam::Vec3::from_array(p.scale),
                    p.kind,
                    p.tags,
                )
            })
            .collect(),
    )
}

// ── stages ──────────────────────────────────────────────────────────────────

use crate::graph::{self, Context, Reach, Stage};
use og_core::hash::StableHasher;
use std::sync::Arc;

/// The input slots of [`Density`] and [`Place`]'s fields, in order.
const FIELDS: [&str; 16] = [
    "field0", "field1", "field2", "field3", "field4", "field5", "field6", "field7", "field8",
    "field9", "field10", "field11", "field12", "field13", "field14", "field15",
];

fn hash_f32(h: &mut StableHasher, v: f32) {
    h.write_u32(v.to_bits());
}

/// The density stage: the product of a band of each input field
/// ([`density`]), one band per field slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Density {
    pub bands: Vec<Band>,
}

impl Stage for Density {
    fn kind(&self) -> &'static str {
        "place.density"
    }
    fn reads(&self) -> &'static [&'static str] {
        &FIELDS[..self.bands.len().min(FIELDS.len())]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["density"]
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.bands.len() as u32);
        for b in &self.bands {
            hash_f32(h, b.min);
            hash_f32(h, b.max);
            hash_f32(h, b.fade);
        }
    }
    fn run(&self, cx: &Context, inputs: &[&graph::Layer]) -> Result<Vec<graph::Layer>, String> {
        if self.bands.len() > FIELDS.len() {
            return Err(format!(
                "place.density takes at most {} bands",
                FIELDS.len()
            ));
        }
        let fields = inputs
            .iter()
            .map(|l| l.f32())
            .collect::<Result<Vec<_>, _>>()?;
        let terms: Vec<_> = fields.into_iter().zip(self.bands.iter().copied()).collect();
        Ok(vec![graph::Layer::F32(density(cx.region, &terms)?)])
    }
}

/// The place stage ([`place`]): reads `height` then `fields` field slots
/// (what the layers name by index), writes `instances` over the whole
/// region it computes, halo included, packed about the lattice position of
/// the region's first sample. Each layer's own seed draws it; the world's
/// seed is not read, so og.procgen.place with the same layers gives the
/// same copies.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The lattice's smaller spacing in metres, which turns [`reach`] into
    /// samples; the run refuses another lattice.
    pub spacing: f64,
    /// How many field slots it reads after `height`.
    pub fields: usize,
    pub layers: Vec<Layer>,
    /// Carried out after the layers, in order ([`edit`]).
    pub edits: Vec<Edit>,
}

const PLACE_READS: [&str; 17] = [
    "height", "field0", "field1", "field2", "field3", "field4", "field5", "field6", "field7",
    "field8", "field9", "field10", "field11", "field12", "field13", "field14", "field15",
];

impl Stage for Place {
    fn kind(&self) -> &'static str {
        "place"
    }
    fn reads(&self) -> &'static [&'static str] {
        &PLACE_READS[..1 + self.fields.min(FIELDS.len())]
    }
    fn writes(&self) -> &'static [&'static str] {
        &["instances"]
    }
    fn reach(&self) -> Reach {
        Reach::Local((reach(&self.layers) / self.spacing.max(1e-9)).ceil() as u32)
    }
    fn params(&self, h: &mut StableHasher) {
        h.write_u64(self.spacing.to_bits());
        h.write_u32(self.fields as u32);
        h.write_u32(self.layers.len() as u32);
        let opt =
            |h: &mut StableHasher, f: Option<usize>| h.write_u64(f.map_or(u64::MAX, |f| f as u64));
        for l in &self.layers {
            h.write_u32(u32::from(l.kind));
            h.write_u32(l.tags);
            h.write_u32(l.seed);
            opt(h, l.density);
            hash_f32(h, l.radius[0]);
            hash_f32(h, l.radius[1]);
            opt(h, l.radius_field);
            opt(h, l.scale_field);
            h.write_u32(l.rounds);
            h.write_u32(l.priority);
            hash_f32(h, l.footprint);
            match l.cluster {
                None => h.write_u32(0),
                Some(c) => {
                    h.write_u32(1);
                    hash_f32(h, c.scale);
                    hash_f32(h, c.threshold);
                }
            }
            h.write_u32(l.exclude.len() as u32);
            for e in &l.exclude {
                let points = |h: &mut StableHasher, p: &[[f64; 2]]| {
                    h.write_u32(p.len() as u32);
                    for [x, z] in p {
                        h.write_u64(x.to_bits());
                        h.write_u64(z.to_bits());
                    }
                };
                match e {
                    Exclusion::Mask { field, threshold } => {
                        h.write_u32(0);
                        h.write_u64(*field as u64);
                        hash_f32(h, *threshold);
                    }
                    Exclusion::Circle { centre, radius } => {
                        h.write_u32(1);
                        points(h, &[*centre]);
                        h.write_u64(radius.to_bits());
                    }
                    Exclusion::Polygon { points: p } => {
                        h.write_u32(2);
                        points(h, p);
                    }
                    Exclusion::Path { points: p, width } => {
                        h.write_u32(3);
                        points(h, p);
                        h.write_u64(width.to_bits());
                    }
                }
            }
            hash_f32(h, l.align);
            hash_f32(h, l.scale[0]);
            hash_f32(h, l.scale[1]);
            hash_f32(h, l.scale_skew);
            hash_f32(h, l.jitter);
            hash_f32(h, l.tilt);
            hash_f32(h, l.sink);
            hash_f32(h, l.girth);
        }
        h.write_u32(self.edits.len() as u32);
        self.edits.iter().for_each(|e| e.feed(h));
    }
    fn run(&self, cx: &Context, inputs: &[&graph::Layer]) -> Result<Vec<graph::Layer>, String> {
        let spacing = cx.lattice.spacing[0].min(cx.lattice.spacing[1]);
        if spacing != self.spacing {
            return Err(format!(
                "place: built for a spacing of {} m, run on a lattice of {spacing} m",
                self.spacing
            ));
        }
        let Reach::Local(r) = self.reach() else {
            unreachable!("place reaches locally")
        };
        // It owns its whole region, halo included, and reads `r` past it.
        let h = cx.region.halo;
        let owned = Region {
            start: [
                cx.region.start[0] - i64::from(h),
                cx.region.start[1] - i64::from(h),
            ],
            size: [cx.region.size[0] + 2 * h, cx.region.size[1] + 2 * h],
            halo: r,
        };
        let fields: Vec<Field<f32>> = inputs
            .iter()
            .map(|l| {
                let f = l.f32()?;
                if f.data.len() != owned.len() {
                    return Err(
                        "place: a field does not cover the region and its reach".to_string()
                    );
                }
                Ok(Field {
                    region: owned,
                    data: f.data.clone(),
                })
            })
            .collect::<Result<_, String>>()?;
        let (height, rest) = fields.split_first().ok_or("place reads a height")?;
        let rest: Vec<&Field<f32>> = rest.iter().collect();
        let ground = Ground {
            lattice: *cx.lattice,
            region: owned,
            height: Some(height),
            fields: &rest,
        };
        let placed = edit(&ground, place(&ground, &self.layers)?, &self.edits)?;
        let [x, z] = cx.lattice.position(owned.start);
        Ok(vec![graph::Layer::Instances(Arc::new(pack(
            &placed,
            [x, 0.0, z],
        )))])
    }
}
