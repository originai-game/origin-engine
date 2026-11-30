//! Place stages: instances over a region by the rules a game states, from
//! its fields (slope, material, moisture, any mask).
//!
//! - [`density`] turns fields into a 0..1 density field, the product of a
//!   [`Band`] of each; [`ids`] makes a material id field a mask for it.
//! - [`place`] places each [`Layer`] (a species), highest priority first,
//!   by variable-radius Poisson-disk sampling: candidates no closer to
//!   each other than the larger of their radii, kept with the probability
//!   of the layer's density, inside its clusters, outside its exclusions
//!   and clear of the layers placed before it by the larger footprint;
//!   then aligns each to the ground.
//! - [`pack`] stores them at 32 bytes each ([`Instance`]).
//!
//! **Seamless by construction.** Candidates stand on a grid fixed to the
//! world, each drawn from a hash of its world cell, and the Poisson pass is
//! rounds of Matérn's type II thinning (Matérn 1960; Wei 2008's
//! parallel-dart framing): a round's candidate is kept when no candidate
//! of the same round within the conflict distance outranks it and nothing
//! kept before is too close. A decision therefore reads only what lies
//! within [`reach`] of it, so a region whose halo covers the reach decides
//! every instance of its interior exactly as its neighbours and any larger
//! region do. Each region returns the instances it owns: its interior
//! from its first sample up to, not including, its last (the next tile's
//! first), so tiles together hold each instance once.
//!
//! Integer hashes and f64 positions in the world frame, no threads, no
//! transcendental functions: the same bits on every host.

use crate::edit::Shape;
use crate::region::{Field, Lattice, Region};
use og_core::hash::{GOLDEN64, mix64, splitmix64_next, unit24_of64};
use og_render_data::instances::{Instance, InstanceSet};

/// The most candidate cells one layer's grid spans over a haloed region.
pub const MAX_CELLS: u64 = 1 << 24;

/// A range of a field: 1 inside `[min, max]`, falling linearly to 0 over
/// `fade` past either end (0: a hard edge).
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
        (1.0 - d / self.fade).max(0.0)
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

/// Patches a layer gathers into: a candidate is kept where a smooth noise
/// of `scale`-metre patches (og-core's `value_fbm2`, the clusters of
/// og.TerrainScatter, 0 to 1, about half of it past 0.5) rises past
/// `threshold`, its edge thinning over a band of 0.08.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    pub scale: f32,
    pub threshold: f32,
}

/// Where a layer places nothing, in the world frame (metres along x, z).
#[derive(Clone, Debug, PartialEq)]
pub enum Exclusion {
    /// Where field `field` (an index into [`Ground::fields`]) is at least
    /// `threshold`.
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
    /// two keep apart by the larger of theirs.
    pub radius: [f32; 2],
    pub radius_field: Option<usize>,
    /// Poisson rounds: each fills the gaps the last left (more fill
    /// tighter and widen the [`reach`]).
    pub rounds: u32,
    /// Layers of a higher priority are placed first; equal priorities in
    /// their order.
    pub priority: u32,
    /// How far its instances keep from those of every layer placed before
    /// it: the larger of the two footprints. 0: none.
    pub footprint: f32,
    pub cluster: Option<Cluster>,
    pub exclude: Vec<Exclusion>,
    /// How far its instances lean with the ground: 0 upright, 1 along its
    /// normal.
    pub align: f32,
    /// The range of its instances' uniform scale.
    pub scale: [f32; 2],
    /// How their scales lean in that range ([`skewed`]): 0 evenly.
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
    /// How deep each copy is set into the ground, as a share of its height
    /// scale times one plus the ground's gradient: a stone bedded in a
    /// slope shows no gap under its downhill side.
    pub sink: f32,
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

/// How far from an instance its decision reads (metres): a region decides
/// its interior exactly when its halo reaches this far.
pub fn reach(layers: &[Layer]) -> f64 {
    layers
        .iter()
        .map(|l| {
            let r = f64::from(l.radius[0].max(l.radius[1]).max(0.0));
            2.0 * f64::from(l.rounds) * (r + f64::from(l.footprint.max(0.0)))
        })
        .sum()
}

/// The ground as the terrain draws it at world `(x, z)`: the height on the
/// triangle its cell is split into (the diagonal whose ends differ less,
/// `og_core::math::heightfield_zigzag`, as terrain_vertex.wgsl and
/// `og_render_data::terrain::TerrainSampler::height` split it), and that
/// triangle's slope along x and z. `None` outside the field. Whatever
/// stands on the ground, drapes over it or reads its height for a mesh
/// reads this, so nothing sinks into or floats over what is drawn.
pub fn drawn(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> Option<(f32, f32, f32)> {
    let region = f.region;
    let (columns, rows) = (region.columns(), region.rows());
    let first = region.index(0, 0);
    let axis = |v: f64, spacing: f64, first: i64, n: usize| {
        let g = v / spacing;
        let i = g.floor();
        let mut k = i as i64 - first;
        let mut t = (g - i) as f32;
        if k == n as i64 - 1 && n > 1 {
            k -= 1;
            t = 1.0;
        }
        (k >= 0 && k + 1 < n as i64).then_some((k as usize, t))
    };
    let (c, fx) = axis(x, lattice.spacing[0], first[0], columns)?;
    let (r, fz) = axis(z, lattice.spacing[1], first[1], rows)?;
    let at = |c: usize, r: usize| f.data[r * columns + c];
    let h = [at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1)];
    let (value, gx, gz) = og_core::math::heightfield_triangle(h, fx, fz);
    Some((
        value,
        gx / lattice.spacing[0] as f32,
        gz / lattice.spacing[1] as f32,
    ))
}

/// A field's value at world `(x, z)`, bilinear between its samples, with
/// its slope along x and z. `None` outside the field.
pub fn sample(lattice: &Lattice, f: &Field<f32>, x: f64, z: f64) -> Option<(f32, f32, f32)> {
    let region = f.region;
    let (columns, rows) = (region.columns(), region.rows());
    let first = region.index(0, 0);
    let axis = |v: f64, spacing: f64, first: i64, n: usize| {
        let g = v / spacing;
        let i = g.floor();
        let mut k = i as i64 - first;
        let mut t = (g - i) as f32;
        if k == n as i64 - 1 && n > 1 {
            k -= 1;
            t = 1.0;
        }
        (k >= 0 && k + 1 < n as i64).then_some((k as usize, t))
    };
    let (c, tx) = axis(x, lattice.spacing[0], first[0], columns)?;
    let (r, tz) = axis(z, lattice.spacing[1], first[1], rows)?;
    let at = |c: usize, r: usize| f.data[r * columns + c];
    let (h00, h10, h01, h11) = (at(c, r), at(c + 1, r), at(c, r + 1), at(c + 1, r + 1));
    let (dx0, dx1) = (h10 - h00, h11 - h01);
    let a = h00 + dx0 * tx;
    let b = h01 + dx1 * tx;
    let value = a + (b - a) * tz;
    let dx = (dx0 + (dx1 - dx0) * tz) / lattice.spacing[0] as f32;
    let dz = (b - a) / lattice.spacing[1] as f32;
    Some((value, dx, dz))
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn unit53(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

impl Exclusion {
    fn holds(&self, lattice: &Lattice, fields: &[&Field<f32>], x: f64, z: f64) -> bool {
        match self {
            Exclusion::Mask { field, threshold } => {
                sample(lattice, fields[*field], x, z).is_some_and(|(v, ..)| v >= *threshold)
            }
            Exclusion::Circle { centre, radius } => {
                let (dx, dz) = (x - centre[0], z - centre[1]);
                dx * dx + dz * dz <= radius * radius
            }
            Exclusion::Polygon { points } => {
                let mut inside = false;
                let n = points.len();
                for k in 0..n {
                    let [ax, az] = points[k];
                    let [bx, bz] = points[(k + n - 1) % n];
                    if (az > z) != (bz > z) && x < (bx - ax) * (z - az) / (bz - az) + ax {
                        inside = !inside;
                    }
                }
                inside
            }
            Exclusion::Path { points, width } => {
                let half = width * 0.5;
                points.windows(2).any(|s| {
                    let ([ax, az], [bx, bz]) = (s[0], s[1]);
                    let (ex, ez) = (bx - ax, bz - az);
                    let len = ex * ex + ez * ez;
                    let t = if len > 0.0 {
                        (((x - ax) * ex + (z - az) * ez) / len).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (dx, dz) = (x - (ax + ex * t), z - (az + ez * t));
                    dx * dx + dz * dz <= half * half
                })
            }
        }
    }
}

/// A layer's candidate grid over the haloed region, and what it kept.
struct Grid {
    cell: f64,
    first: [i64; 2],
    size: [usize; 2],
    /// Per cell, the index of its kept point in `kept`, or `NONE`.
    slots: Vec<u32>,
    /// x, z, radius, and the cell's place in `slots`.
    kept: Vec<(f64, f64, f32, usize)>,
}

const NONE: u32 = u32::MAX;

impl Grid {
    /// The cells within `d` of `(x, z)`, as a range of columns and rows.
    fn around(&self, x: f64, z: f64, d: f64) -> ([usize; 2], [usize; 2]) {
        let span = |v: f64, k: usize| {
            let lo = ((v - d) / self.cell).floor() as i64 - self.first[k];
            let hi = ((v + d) / self.cell).floor() as i64 - self.first[k];
            let n = self.size[k] as i64;
            (lo.clamp(0, n) as usize, (hi + 1).clamp(0, n) as usize)
        };
        let (c0, c1) = span(x, 0);
        let (r0, r1) = span(z, 1);
        ([c0, c1], [r0, r1])
    }

    /// Whether a kept point stands closer to `(x, z)` than `gap(its radius)`.
    fn near(&self, x: f64, z: f64, reach: f64, gap: impl Fn(f32) -> f64) -> bool {
        let ([c0, c1], [r0, r1]) = self.around(x, z, reach);
        for r in r0..r1 {
            for c in c0..c1 {
                let k = self.slots[r * self.size[0] + c];
                if k == NONE {
                    continue;
                }
                let (kx, kz, kr, _) = self.kept[k as usize];
                let (dx, dz) = (x - kx, z - kz);
                let g = gap(kr);
                if dx * dx + dz * dz < g * g {
                    return true;
                }
            }
        }
        false
    }
}

/// Places `layers` over `ground` (see the module's doc): the instances the
/// region owns, layer by layer in placement order, each layer's in the
/// order of its world cells (rows from -z, then columns from -x).
pub fn place(ground: &Ground, layers: &[Layer]) -> Result<Vec<Placed>, String> {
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
            Exclusion::Mask { field, .. } => *field < fields.len(),
            Exclusion::Polygon { points } => points.len() >= 3,
            Exclusion::Path { points, width } => points.len() >= 2 && width.is_finite(),
            Exclusion::Circle { radius, .. } => radius.is_finite(),
        });
        let [r0, r1] = l.radius;
        if !(r0.is_finite() && r1.is_finite() && r0 > 0.0 && r1 >= r0)
            || !(1..=64).contains(&l.rounds)
            || !field_ok(l.density)
            || !field_ok(l.radius_field)
            || !field_ok(l.scale_field)
            || !masks_ok
            || !(l.footprint.is_finite() && l.footprint >= 0.0)
            || !l.scale.iter().all(|s| s.is_finite() && *s >= 0.0)
            || !(-4.0..=4.0).contains(&l.scale_skew)
            || !((0.0..=1.0).contains(&l.jitter)
                && (0.0..=1.6).contains(&l.tilt)
                && (0.0..=1.0).contains(&l.sink))
            || !l.align.is_finite()
            || l.cluster
                .is_some_and(|c| !(c.scale.is_finite() && c.scale > 0.0))
        {
            return Err(format!(
                "layer {i}: needs a finite radius above 0 with radius[1] ≥ radius[0], 1 to 64 rounds, fields and masks among the ground's, polygons of 3 points, paths of 2, a finite footprint, scale and align, a scale skew of -4 to 4, a jitter and sink of 0 to 1, a tilt of 0 to 1.6 and a cluster scale above 0"
            ));
        }
    }
    let mut order: Vec<usize> = (0..layers.len()).collect();
    og_core::sort::sort_by(&mut order, |a, b| {
        layers[*b].priority.cmp(&layers[*a].priority).then(a.cmp(b))
    });
    // The haloed extent the fields cover, and the interior the region owns.
    let lo = lattice.position(region.index(0, 0));
    let hi = lattice.position(region.index(region.columns() - 1, region.rows() - 1));
    let own_lo = lattice.position(region.start);
    let own_hi = lattice.position([
        region.start[0] + i64::from(region.size[0]) - 1,
        region.start[1] + i64::from(region.size[1]) - 1,
    ]);
    let mut grids: Vec<(usize, Grid)> = Vec::new();
    let mut out = Vec::new();
    for &li in &order {
        let l = &layers[li];
        let cell = f64::from(l.radius[0]) / std::f64::consts::SQRT_2;
        let first = [(lo[0] / cell).floor() as i64, (lo[1] / cell).floor() as i64];
        let last = [(hi[0] / cell).floor() as i64, (hi[1] / cell).floor() as i64];
        let size = [
            (last[0] - first[0] + 1) as usize,
            (last[1] - first[1] + 1) as usize,
        ];
        if size[0] as u64 * size[1] as u64 > MAX_CELLS {
            return Err(format!(
                "layer {li}: a radius of {} m needs {} × {} candidate cells over this region, past {MAX_CELLS}",
                l.radius[0], size[0], size[1]
            ));
        }
        let mut grid = Grid {
            cell,
            first,
            size,
            slots: vec![NONE; size[0] * size[1]],
            kept: Vec::new(),
        };
        let seed = layer_seed(l);
        let r_max = f64::from(l.radius[1]);
        let radius_at = |x: f64, z: f64| match l.radius_field {
            None => l.radius[0],
            Some(f) => {
                let t = sample(&lattice, fields[f], x, z).map_or(0.0, |s| s.0.clamp(0.0, 1.0));
                l.radius[0] + (l.radius[1] - l.radius[0]) * t
            }
        };
        let cluster_seed = (seed >> 32) as u32;
        // (x, z, radius, rank, cell)
        let mut darts: Vec<(f64, f64, f32, u64, usize)> = Vec::new();
        let mut dart_slots = vec![NONE; size[0] * size[1]];
        for round in 0..l.rounds {
            darts.clear();
            dart_slots.fill(NONE);
            for r in 0..size[1] {
                for c in 0..size[0] {
                    let slot = r * size[0] + c;
                    // A kept point in the cell is nearer than any radius.
                    if grid.slots[slot] != NONE {
                        continue;
                    }
                    let (ci, cj) = (first[0] + c as i64, first[1] + r as i64);
                    let mut h =
                        mix64(mix64(mix64(seed ^ ci as u64) ^ cj as u64) ^ u64::from(round));
                    let x = (ci as f64 + unit53(splitmix64_next(&mut h))) * cell;
                    let z = (cj as f64 + unit53(splitmix64_next(&mut h))) * cell;
                    let keep = unit24_of64(splitmix64_next(&mut h));
                    let patch = unit24_of64(splitmix64_next(&mut h));
                    let rank = splitmix64_next(&mut h);
                    if x < lo[0] || x > hi[0] || z < lo[1] || z > hi[1] {
                        continue;
                    }
                    if l.exclude.iter().any(|e| e.holds(&lattice, fields, x, z)) {
                        continue;
                    }
                    if let Some(f) = l.density {
                        let d = sample(&lattice, fields[f], x, z).map_or(0.0, |s| s.0);
                        if keep >= d {
                            continue;
                        }
                    }
                    if let Some(k) = l.cluster {
                        let s = f64::from(k.scale);
                        let p = og_core::glam::Vec2::new((x / s) as f32, (z / s) as f32);
                        let n = og_core::noise::value_fbm2(cluster_seed, p);
                        if patch >= smoothstep(k.threshold - 0.04, k.threshold + 0.04, n) {
                            continue;
                        }
                    }
                    let fp = f64::from(l.footprint);
                    if grids.iter().any(|(e, g)| {
                        let d = fp.max(f64::from(layers[*e].footprint));
                        d > 0.0 && g.near(x, z, d, |_| d)
                    }) {
                        continue;
                    }
                    let radius = radius_at(x, z);
                    if grid.near(x, z, r_max, |kr| f64::from(radius.max(kr))) {
                        continue;
                    }
                    dart_slots[slot] = darts.len() as u32;
                    darts.push((x, z, radius, rank, slot));
                }
            }
            // Matérn II: a dart outranked by a conflicting one of its round goes.
            let mut won = Vec::new();
            for &(x, z, radius, rank, slot) in &darts {
                let ([c0, c1], [r0, r1]) = grid.around(x, z, r_max);
                let beaten = (r0..r1).any(|r| {
                    (c0..c1).any(|c| {
                        let k = dart_slots[r * size[0] + c];
                        if k == NONE {
                            return false;
                        }
                        let (ox, oz, oradius, orank, oslot) = darts[k as usize];
                        let (dx, dz) = (x - ox, z - oz);
                        let g = f64::from(radius.max(oradius));
                        oslot != slot && dx * dx + dz * dz < g * g && (orank, oslot) > (rank, slot)
                    })
                });
                if !beaten {
                    won.push((x, z, radius, slot));
                }
            }
            for p in won {
                grid.slots[p.3] = grid.kept.len() as u32;
                grid.kept.push(p);
            }
        }
        // Aligned and stored where the region owns them, in cell order.
        for &k in grid.slots.iter().filter(|k| **k != NONE) {
            let (x, z, _, slot) = grid.kept[k as usize];
            if x < own_lo[0] || x >= own_hi[0] || z < own_lo[1] || z >= own_hi[1] {
                continue;
            }
            let (ci, cj) = (
                first[0] + (slot % size[0]) as i64,
                first[1] + (slot / size[0]) as i64,
            );
            let mut h = mix64(mix64(mix64(seed ^ GOLDEN64 ^ ci as u64) ^ cj as u64) ^ 0x5eed);
            let grade = l.scale_field.map(|f| {
                sample(&ground.lattice, ground.fields[f], x, z).map_or(0.0, |s| s.0.clamp(0.0, 1.0))
            });
            out.push(align(&lattice, height, l, x, z, grade, &mut h));
        }
        grids.push((li, grid));
    }
    Ok(out)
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
                    .and_then(|f| drawn(&lattice, f, x, z))
                    .map_or(0.0, |s| f64::from(s.0));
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

/// The hash a layer's candidates are drawn from; its high half seeds its
/// clusters.
fn layer_seed(l: &Layer) -> u64 {
    mix64((u64::from(l.seed) << 16 ^ u64::from(l.kind)) ^ GOLDEN64)
}

/// The share of `l`'s candidates [`place`] keeps at world `(x, z)` before
/// spacing them: 0 in an exclusion, else the density field there times
/// the cluster's edge (with the same noise and seed). A density map of a
/// layer placed elsewhere (on the GPU) from it and [`intensity`] has the
/// copies per square metre `place` would.
pub fn chance(ground: &Ground, l: &Layer, x: f64, z: f64) -> f32 {
    let (lattice, fields) = (&ground.lattice, ground.fields);
    if l.exclude.iter().any(|e| e.holds(lattice, fields, x, z)) {
        return 0.0;
    }
    let d = l.density.map_or(1.0, |f| {
        sample(lattice, fields[f], x, z).map_or(0.0, |s| s.0.clamp(0.0, 1.0))
    });
    let edge = l.cluster.map_or(1.0, |k| {
        let s = f64::from(k.scale);
        let p = og_core::glam::Vec2::new((x / s) as f32, (z / s) as f32);
        let n = og_core::noise::value_fbm2((layer_seed(l) >> 32) as u32, p);
        smoothstep(k.threshold - 0.04, k.threshold + 0.04, n)
    });
    d * edge
}

/// `l`'s least spacing at world `(x, z)`: its radius field between
/// `radius[0]` and `radius[1]`.
pub fn radius_at(ground: &Ground, l: &Layer, x: f64, z: f64) -> f32 {
    match l.radius_field {
        None => l.radius[0],
        Some(f) => {
            let t = sample(&ground.lattice, ground.fields[f], x, z)
                .map_or(0.0, |s| s.0.clamp(0.0, 1.0));
            l.radius[0] + (l.radius[1] - l.radius[0]) * t
        }
    }
}

/// Copies per square metre [`place`] keeps of a layer whose least radius
/// is 1 m, at `radius` m (1 or more: its radius field at 1), with `rounds`
/// rounds, where every candidate's [`chance`] is `chance`: counted over a
/// flat 128 m square whose halo covers the [`reach`], so no edge thins or
/// crowds it (about 10,000 copies at a radius and chance of 1, a count
/// good to about 1 %). A least radius `r` has 1 / r² of it. Neither is
/// linear: a round's gaps refill in the next, so half the candidates keep
/// far more than half the copies, and candidates stand on the least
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
/// `skew`: `t^(2^skew)`, so the median instance stands `0.5^(2^skew)` of
/// the way, at a skew of 1 a quarter (a wood's many young trees under few
/// old ones); below 0 most stand near the top. 0 keeps `t` exactly.
/// og-render's scatter placement and `scatter_place.wgsl` draw the same.
pub fn skewed(t: f32, skew: f32) -> f32 {
    if skew == 0.0 {
        return t;
    }
    og_core::math::double::pow(
        f64::from(t),
        og_core::math::double::pow(2.0, f64::from(skew)),
    ) as f32
}

/// Stands a kept point on the ground: its height, a turn about y, up along
/// the normal by `align`, and its scale.
fn align(
    lattice: &Lattice,
    height: Option<&Field<f32>>,
    l: &Layer,
    x: f64,
    z: f64,
    grade: Option<f32>,
    h: &mut u64,
) -> Placed {
    let (y, dx, dz) = height
        .and_then(|f| drawn(lattice, f, x, z))
        .unwrap_or((0.0, 0.0, 0.0));
    // The ground's normal (-dx, 1, -dz), leant towards by `align`.
    let a = l.align.clamp(0.0, 1.0);
    let n_len = (dx * dx + 1.0 + dz * dz).sqrt();
    let (nx, ny, nz) = (-dx / n_len, 1.0 / n_len, -dz / n_len);
    let (ux, uy, uz) = (nx * a, 1.0 + (ny - 1.0) * a, nz * a);
    let u_len = (ux * ux + uy * uy + uz * uz).sqrt();
    let (ux, uy, uz) = (ux / u_len, uy / u_len, uz / u_len);
    // From +y to up: (cross(y, up), 1 + dot(y, up)), normalised.
    let (qx, qz, qw) = (uz, -ux, 1.0 + uy);
    let q_len = (qx * qx + qz * qz + qw * qw).sqrt();
    let (qx, qz, qw) = (qx / q_len, qz / q_len, qw / q_len);
    // A uniform turn about y: its half angle's (sin, cos) a uniform point
    // on the circle, drawn inside the unit disc and projected out.
    let (mut s, mut c) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let a = unit24_of64(splitmix64_next(h)) * 2.0 - 1.0;
        let b = unit24_of64(splitmix64_next(h)) * 2.0 - 1.0;
        let d = a * a + b * b;
        if d > 1e-4 && d <= 1.0 {
            let len = d.sqrt();
            (s, c) = (a / len, b / len);
            break;
        }
    }
    // up · turn, with the up rotation's y 0 and the turn (0, s, 0, c).
    let rotation = [qx * c - qz * s, qw * s, qz * c + qx * s, qw * c];
    let t = unit24_of64(splitmix64_next(h));
    let draw = skewed(t, l.scale_skew);
    let share = grade.map_or(draw, |g| 0.75 * g + 0.25 * draw);
    let uniform = l.scale[0] + (l.scale[1] - l.scale[0]) * share;
    let mut scale = [uniform; 3];
    if l.jitter > 0.0 {
        for s in &mut scale {
            *s *= 1.0 + l.jitter * (unit24_of64(splitmix64_next(h)) * 2.0 - 1.0);
        }
    }
    let rotation = if l.tilt > 0.0 {
        // A lean about a level axis at a random bearing, by up to `tilt`,
        // taken after the alignment.
        let bearing = unit24_of64(splitmix64_next(h)) * std::f32::consts::TAU;
        let half = 0.5 * l.tilt * unit24_of64(splitmix64_next(h));
        let (az, ax) = og_core::math::sin_cos(bearing);
        let (s, c) = og_core::math::sin_cos(half);
        let lean = og_core::glam::Quat::from_xyzw(ax * s, 0.0, az * s, c);
        (lean * og_core::glam::Quat::from_array(rotation))
            .normalize()
            .to_array()
    } else {
        rotation
    };
    let y = y - l.sink * scale[1] * (1.0 + (dx * dx + dz * dz).sqrt());
    Placed {
        at: [x, f64::from(y), z],
        rotation,
        scale,
        kind: l.kind,
        tags: l.tags,
    }
}

/// `placed` stored about `origin` (metres), 32 bytes each.
pub fn pack(placed: &[Placed], origin: [f64; 3]) -> InstanceSet {
    InstanceSet {
        origin,
        instances: placed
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
    }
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
