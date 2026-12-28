//! What decides whether a copy may grow at a point: its rule's chance
//! there (the terrain layer it grows on, a density, a cluster, masks),
//! what clears the ground of it (holes, clearings, water deeper or
//! shallower than it grows in) and the site: the canopy the rules placed
//! before it hold over the point, with the trees that stood already
//! ([`canopy`]), and the ground's moisture
//! ([`moisture`]), each a band a rule may grow in. One function,
//! [`chance`], that the Matérn grid ([`crate::grid`]) and a blade field
//! alike ask; `wgsl/rules.wgsl` `cover_chance` is the same to the bit.
//!
//! The site is read from the rules, never from what was placed: a rule's
//! canopy at a point is its own chance there times the share of the sky
//! its copies shut, so it is the same wherever and whenever it is asked.

use crate::fixed::{NONE, ONE, band, hash, isqrt, linear, mix, mul_shr, qmul, ramp, smul_shr};
use crate::grid::Area;
use crate::noise::{self, Reciprocal};
use crate::raster::{Raster, Rasters, steepness};
use std::sync::Arc;

/// One species: what it places and by which rules. Distances are in
/// units ([`crate::fixed::UNITS`] per metre), heights in height units.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    /// Its copies' kind and tags, as stored.
    pub kind: u16,
    pub tags: u32,
    pub seed: u32,
    /// The least distance between two of its copies: `radius[0]` where the
    /// radius raster is 0 (or with none), `radius[1]` where it is whole; two
    /// keep apart by the larger of theirs. Up to [`MAX_DISTANCE`].
    pub radius: [u32; 2],
    pub radius_raster: u32,
    /// Matérn rounds: each fills the gaps the last left (1 to 64).
    pub rounds: u32,
    /// Higher places first; equal in their order.
    pub priority: u32,
    /// How far its copies keep from those of every rule placed before it:
    /// the larger of the two footprints (up to [`MAX_DISTANCE`]).
    pub footprint: u32,
    /// A share raster its chance is multiplied by ([`NONE`]: whole).
    pub density: u32,
    /// The terrain layer it grows on and how wide its edge is.
    pub presence: Option<Presence>,
    pub cluster: Option<Cluster>,
    /// Share rasters it grows nowhere at or past the threshold of.
    pub masks: Vec<Mask>,
    /// Circles, polygons and paths it grows nowhere in (CPU only).
    pub exclude: Vec<Exclusion>,
    /// The depths of water it grows in, a band ([`crate::fixed::band`],
    /// both its inner ends in it; height units): the water's level over its
    /// ground less the ground's height, negative where the ground stands
    /// above it, [`DRY`] where no water lies over it. Its fade is an edge,
    /// as a layer's. [`ANY_DEPTH`]: everywhere.
    pub depth: [i32; 4],
    /// The canopy it grows under: a band ([`crate::fixed::band`]) of the
    /// share of the sky the rules placed before it shut over the point
    /// ([`canopy`], Q16). `None`: any.
    pub shade: Option<[i32; 4]>,
    /// The ground's moisture it grows on, a band of [`moisture`] (Q16).
    /// `None`: any.
    pub moisture: Option<[i32; 4]>,
    /// How near a road it grows, a band of [`nearness`] (Q16,
    /// [`beside_road`]). `None`: any. An edge, as its depths'.
    pub road: Option<[i32; 4]>,
    /// The slopes it grows on, a band of [`crate::raster::steepness`]
    /// ([`slopes`]). `None`: any. An edge, as its depths'.
    pub slope: Option<[i32; 4]>,
    /// The species whose litter it is: it lies as thick as
    /// [`Ground::fallen`] holds of that one. It has no band of shade then.
    pub fallen: Option<u32>,
    /// The share of the sky its copies shut where its chance is whole
    /// (Q16; 0: it holds no canopy over the rules placed after it).
    pub canopy: u32,
    /// What shapes its copies ([`crate::copy`]).
    pub shape: Shape,
}

/// The longest radius or footprint a rule keeps (units, 64 m).
pub const MAX_DISTANCE: u32 = 64 * 256;

/// A rule's terrain layers: it grows by their lead over the ground's
/// other layers ([`presence`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    /// The layers it grows on, a bit each (bit 0 the first layer).
    pub layers: u32,
    /// The width of its edge in its least radius, Q8 (0: as hard as the
    /// layers' weights). The edge is at least two texels of its first
    /// layer's control raster wide.
    pub edge: u32,
}

/// Patches it gathers into: a copy grows where a value noise of `scale`
/// patches rises past `threshold`, its edge thinning over `band` either
/// side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    pub scale: u32,
    pub threshold: u32,
    pub band: u32,
}

/// A share raster that clears a rule where it is at least `threshold`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mask {
    pub raster: u32,
    pub threshold: u32,
}

/// Where a rule grows nothing, in units of the world (CPU placements).
#[derive(Clone, Debug, PartialEq)]
pub enum Exclusion {
    Circle {
        centre: [i32; 2],
        radius: u32,
    },
    /// Even-odd.
    Polygon {
        points: Vec<[i32; 2]>,
    },
    /// Within `width / 2` of a polyline.
    Path {
        points: Vec<[i32; 2]>,
        width: u32,
    },
}

/// How a rule's copies are shaped ([`crate::copy::shape`]): continuous
/// values the placement never reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The range of a copy's uniform scale.
    pub scale: [f32; 2],
    /// How the scales lean in it, Q8 (-4 to 4; [`crate::fixed::skewed`]).
    pub skew: i32,
    /// A share raster grading the scales: where whole a copy stands at the
    /// top of the range, three quarters the raster and a quarter its draw.
    pub grade: u32,
    /// How far each axis strays from the uniform scale, either way (Q16).
    pub jitter: u32,
    /// How far up leans to the ground's normal: 0 upright, 1 along it.
    pub align: f32,
    /// The most a copy leans from its up (radians).
    pub tilt: f32,
    /// How deep it is set into the ground (m at scale 1), by its height scale
    /// times one plus the ground's gradient.
    pub sink: f32,
    /// How far out its foot reaches (m at scale 1): it is set in as much
    /// deeper as the ground falls away under that, so its downhill side
    /// stands in the ground too.
    pub girth: f32,
    /// The share of its scale a copy keeps at the very edge of its layers
    /// or its clusters (its edge 0), growing to all of it where the edge
    /// is whole: a wood's margin of young trees, a meadow's short fringe.
    pub edge_scale: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            scale: [1.0, 1.0],
            skew: 0,
            grade: NONE,
            jitter: 0,
            align: 0.0,
            tilt: 0.0,
            sink: 0.0,
            girth: 0.0,
            edge_scale: 1.0,
        }
    }
}

impl Default for Rule {
    fn default() -> Self {
        Rule {
            kind: 0,
            tags: 0,
            seed: 0,
            radius: [0, 0],
            radius_raster: NONE,
            rounds: 1,
            priority: 0,
            footprint: 0,
            density: NONE,
            presence: None,
            cluster: None,
            masks: Vec::new(),
            exclude: Vec::new(),
            depth: ANY_DEPTH,
            shade: None,
            moisture: None,
            road: None,
            slope: None,
            fallen: None,
            canopy: 0,
            shape: Shape::default(),
        }
    }
}

/// A range of shares (0 to 1) and how far past it its band fades, as a
/// rule keeps it (the host's, once): `None` where it bounds nothing, an
/// end at 0 or 1 open.
pub fn shares(range: [f32; 2], fade: f32) -> Option<[i32; 4]> {
    let [lo, hi] = range;
    if lo <= 0.0 && hi >= 1.0 {
        return None;
    }
    let q = |v: f32| (v.clamp(-1.0, 2.0) * ONE as f32) as i32;
    let fade = fade.max(0.0);
    let [a, b] = if lo <= 0.0 {
        [i32::MIN; 2]
    } else {
        [q(lo - fade), q(lo)]
    };
    let [c, d] = if hi >= 1.0 {
        [i32::MAX; 2]
    } else {
        [q(hi), q(hi + fade)]
    };
    Some([a, b, c, d])
}

/// A terrain layer as presence weighs it: its control raster (a share),
/// its slope band (steepness, [`crate::raster::steepness_of_degrees`])
/// and its altitude band (height units).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub control: u32,
    pub slope: [i32; 4],
    pub altitude: [i32; 4],
}

/// A box turned about y (a clearing): its centre (units and height
/// units), its turn (cos, sin, Q15) and half extents.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Box {
    pub centre: [i32; 3],
    pub turn: [i32; 2],
    pub half: [i32; 3],
}

impl Box {
    /// `(x, z)` in its own frame.
    fn local(&self, x: i32, z: i32) -> [i32; 2] {
        let (dx, dz) = (
            x.wrapping_sub(self.centre[0]),
            z.wrapping_sub(self.centre[2]),
        );
        let [c, s] = self.turn;
        [
            smul_shr(dx, c, 15) + smul_shr(dz, s, 15),
            smul_shr(dz, c, 15) - smul_shr(dx, s, 15),
        ]
    }

    /// Whether its footprint holds `(x, z)`.
    pub fn covers(&self, x: i32, z: i32) -> bool {
        let [lx, lz] = self.local(x, z);
        lx.unsigned_abs() <= self.half[0] as u32 && lz.unsigned_abs() <= self.half[2] as u32
    }

    /// Whether it clears a root at `(x, z)` on ground of height `y`.
    pub fn clears(&self, x: i32, y: i32, z: i32) -> bool {
        self.covers(x, z) && (y.wrapping_sub(self.centre[1])).unsigned_abs() <= self.half[1] as u32
    }

    /// A square about its centre that holds its footprint: its lo and hi
    /// corners (units, inclusive).
    pub fn bounds(&self) -> ([i64; 2], [i64; 2]) {
        // A point it covers lies within the half extents' sum of its
        // centre in its own frame, a turn's length (Q15) times as far in
        // the world's, give the unit each local axis rounds down by.
        let [c, s] = self.turn.map(f64::from);
        let len = (c * c + s * s).sqrt() / 32768.0;
        let sum = f64::from(self.half[0]).abs() + f64::from(self.half[2]).abs();
        let r = if len > 0.25 {
            (sum / len).ceil() as i64 + 4
        } else {
            i64::from(u32::MAX)
        };
        let (cx, cz) = (i64::from(self.centre[0]), i64::from(self.centre[2]));
        ([cx - r, cz - r], [cx + r, cz + r])
    }
}

/// A height of the water raster or the sea where there is no water, and
/// the water's depth there: below every depth.
pub const DRY: i32 = i32::MIN;

/// A level's lowest bit: its texel lies beside the water it is the level
/// of, not under it.
pub const BESIDE: i32 = 1;

/// The depth range of a rule the water does not bound.
pub const ANY_DEPTH: [i32; 4] = [DRY, DRY, i32::MAX, i32::MAX];

/// The depth (m) a range given in metres is open from: a least depth of
/// `-OPEN_DEPTH` or under takes dry ground too, a most of `OPEN_DEPTH` or
/// over any depth.
pub const OPEN_DEPTH: f32 = 1_000_000.0;

/// A range of depths and how far past it its band fades, in metres, as a
/// rule keeps it (the host's, once).
pub fn depths(metres: [f32; 2], fade: f32) -> [i32; 4] {
    use crate::raster::height_of;
    let [lo, hi] = metres;
    let fade = fade.max(0.0);
    let [a, b] = if lo > -OPEN_DEPTH {
        [height_of(lo - fade), height_of(lo)]
    } else {
        [DRY; 2]
    };
    let [c, d] = if hi < OPEN_DEPTH {
        [height_of(hi), height_of(hi + fade)]
    } else {
        [i32::MAX; 2]
    };
    [a, b, c, d]
}

/// The water over a ground: an endless sea's level and every other
/// surface's resting level on a raster (height units at each texel, read
/// at the texel under a point; [`DRY`] where none lies), the higher at a
/// point. A rasterising host widens each surface by a texel, so the
/// ground's own height (which the rules compare it with) draws the shore,
/// and gives the ground beside a surface its level marked [`BESIDE`], so a
/// bank stands so far above its water however narrow that runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    pub sea: i32,
    pub raster: Raster,
    /// `raster.size[0] × raster.size[1]` levels, rows from -z (none: no
    /// surface but the sea).
    pub levels: Arc<[i32]>,
}

impl Default for Water {
    fn default() -> Self {
        Water {
            sea: DRY,
            raster: Raster::default(),
            levels: Arc::from([]),
        }
    }
}

impl Water {
    /// The highest water level over `(x, z)` ([`DRY`]: none).
    pub fn level(&self, x: i32, z: i32) -> i32 {
        if self.levels.is_empty() {
            return self.sea;
        }
        let [c, r] = self.raster.under(x, z);
        self.sea
            .max(self.levels[(r * self.raster.size[0] + c) as usize])
    }

    /// How deep it stands over ground of height `y` at `(x, z)`: its level
    /// less `y` ([`DRY`]: none lies over or beside it). Ground beside it is
    /// never under it, however low it lies.
    pub fn depth(&self, x: i32, y: i32, z: i32) -> i32 {
        match self.level(x, z) {
            DRY => DRY,
            level if level & BESIDE == 0 => level.wrapping_sub(y),
            level => level.wrapping_sub(y).min(-1),
        }
    }

    /// It over `area` alone: the texels a point there reads, the same
    /// levels at every such point.
    pub fn crop(&self, area: Area) -> Water {
        if self.levels.is_empty() {
            return self.clone();
        }
        let ra = &self.raster;
        let [c0, r0] = ra.under(area.lo[0], area.lo[1]);
        let [c1, r1] = ra.under(area.hi[0], area.hi[1]);
        let mut levels = Vec::with_capacity(((c1 - c0 + 1) * (r1 - r0 + 1)) as usize);
        for r in r0..=r1 {
            let row = (r * ra.size[0]) as usize;
            levels.extend_from_slice(&self.levels[row + c0 as usize..=row + c1 as usize]);
        }
        Water {
            sea: self.sea,
            raster: Raster {
                first: [ra.first[0] + c0 as i32, ra.first[1] + r0 as i32],
                size: [c1 - c0 + 1, r1 - r0 + 1],
                ..*ra
            },
            levels: Arc::from(levels),
        }
    }
}

/// A share over the ground no rule makes: what a wood laid out elsewhere
/// shuts of the sky ([`Ground::standing`]), how near a road is
/// ([`Ground::road`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    /// Its texels, read straight between their centres; the outermost are 0.
    pub raster: Raster,
    /// Each one's share (255: all of it), row by row; none: 0 everywhere.
    pub shares: Arc<[u8]>,
}

impl Laid {
    /// The share at `(x, z)` (Q16).
    pub fn at(&self, x: i32, z: i32) -> u32 {
        if self.shares.is_empty() {
            return 0;
        }
        let ra = &self.raster;
        let [c, r] = [(x, 0), (z, 1)].map(|(p, axis)| ra.coordinate(p, axis));
        let texel = |dc: i32, dr: i32| {
            let at = |v: i32, axis: usize| {
                ((v >> 8) - ra.first[axis]).clamp(0, ra.size[axis] as i32 - 1) as usize
            };
            u32::from(
                self.shares[at(r + (dr << 8), 1) * ra.size[0] as usize + at(c + (dc << 8), 0)],
            )
        };
        let [fc, fr] = [(c & 255) as u32, (r & 255) as u32];
        let row = |dr: i32| texel(0, dr) * (256 - fc) + texel(1, dr) * fc;
        (((row(0) * (256 - fr) + row(1) * fr) >> 8) * 257) >> 8
    }

    /// It over `area` alone: the same share at every point there.
    pub fn crop(&self, area: Area) -> Laid {
        if self.shares.is_empty() {
            return Laid::default();
        }
        let ra = &self.raster;
        let [c0, r0] = ra.under(area.lo[0], area.lo[1]);
        let [c1, r1] = ra.under(area.hi[0], area.hi[1]);
        let (c1, r1) = ((c1 + 1).min(ra.size[0] - 1), (r1 + 1).min(ra.size[1] - 1));
        let shares: Vec<u8> = (r0..=r1)
            .flat_map(|r| {
                let row = (r * ra.size[0]) as usize;
                &self.shares[row + c0 as usize..=row + c1 as usize]
            })
            .copied()
            .collect();
        if shares.iter().all(|&s| s == 0) {
            return Laid::default();
        }
        Laid {
            raster: Raster {
                first: [ra.first[0] + c0 as i32, ra.first[1] + r0 as i32],
                size: [c1 - c0 + 1, r1 - r0 + 1],
                ..*ra
            },
            shares: shares.into(),
        }
    }
}

/// How far from a road's edge a ground tells apart (m): inside it and past
/// it. A rule's band that ends at either is open there.
pub const ROAD_REACH: [f32; 2] = [-4.0, 16.0];

/// How near a point `metres` past a road's edge is, as [`Ground::road`]
/// keeps it: 1 well inside the road, 0 past what it tells apart.
pub fn nearness(metres: f32) -> f32 {
    let [inside, past] = ROAD_REACH;
    ((past - metres) / (past - inside)).clamp(0.0, 1.0)
}

/// A range of metres past a road's edge and how far past it its band fades,
/// as a rule keeps it (the host's, once): `None` where it bounds nothing.
pub fn beside_road(metres: [f32; 2], fade: f32) -> Option<[i32; 4]> {
    let [inside, past] = ROAD_REACH;
    let lo = if metres[1] >= past {
        0.0
    } else {
        nearness(metres[1])
    };
    let hi = if metres[0] <= inside {
        1.0
    } else {
        nearness(metres[0])
    };
    shares([lo, hi], fade / (past - inside))
}

/// A range of slopes and how far past it its band fades (degrees), as a rule
/// keeps it (the host's, once): `None` where it bounds nothing.
pub fn slopes(degrees: [f32; 2], fade: f32) -> Option<[i32; 4]> {
    use crate::raster::steepness_of_degrees;
    let [lo, hi] = degrees;
    if lo <= 0.0 && hi >= 90.0 {
        return None;
    }
    let at = |d: f32| steepness_of_degrees(f64::from(d));
    let [a, b] = if lo <= 0.0 {
        [i32::MIN; 2]
    } else {
        [at(lo - fade), at(lo)]
    };
    let [c, d] = if hi >= 90.0 {
        [i32::MAX; 2]
    } else {
        [at(hi), at(hi + fade)]
    };
    Some([a, b, c, d])
}

/// How damp a ground is, the terms of [`moisture`] (shares in Q16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moisture {
    /// Open level ground's.
    pub open: u32,
    /// How much less a slope's is: this times one less its cosine.
    pub slope: u32,
    /// How much more it is under a closed canopy.
    pub canopy: u32,
    /// How far its patches swing it, from the driest to the dampest (twice
    /// what they add or take either way).
    pub patches: u32,
    /// The patches' size.
    pub patch: Reciprocal,
    /// How far above a water's level the ground it wets reaches (height
    /// units; 0: only where it stands).
    pub bank: i32,
}

impl Moisture {
    /// Of shares (0 to 1), the patches' size and the bank's height in
    /// metres; `patches` is what they add or take either way.
    pub fn of(open: f32, slope: f32, canopy: f32, patches: f32, patch: f32, bank: f32) -> Self {
        let share = |v: f32, most: f64| (f64::from(v).clamp(0.0, most) * f64::from(ONE)).round();
        Moisture {
            open: share(open, 1.0) as u32,
            slope: share(slope, 1.0) as u32,
            canopy: share(canopy, 1.0) as u32,
            patches: share(2.0 * patches, 1.0) as u32,
            patch: Reciprocal::of(
                (f64::from(patch).clamp(1.0, 100_000.0) * f64::from(crate::fixed::UNITS)).round()
                    as u32,
            ),
            bank: crate::raster::height_of(bank.clamp(0.0, 1000.0)),
        }
    }
}

impl Default for Moisture {
    /// 0.62 on open level ground, 0.55 less on a wall, 0.35 more under a
    /// canopy, 0.15 either way in 96 m patches, a 1 m bank.
    fn default() -> Self {
        Moisture::of(0.62, 0.55, 0.35, 0.15, 96.0, 1.0)
    }
}

/// What every rule stands on: the height field, holes, the terrain's
/// layers, clearings, the water and how damp it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    pub height: Option<u32>,
    pub hole: Option<u32>,
    pub layers: Vec<Layer>,
    /// Boxes no root grows in, any number.
    pub clearings: Vec<Box>,
    pub water: Water,
    /// The share of the sky trees that stand already shut over it.
    pub standing: Laid,
    /// How near a road is ([`nearness`]).
    pub road: Laid,
    /// How thick what each species of tree sheds lies on it
    /// ([`Rule::fallen`]), all on the raster of [`Ground::standing`].
    pub fallen: Vec<Laid>,
    pub moisture: Moisture,
}

impl Ground {
    /// It over `area` alone: the clearings that reach it and the water's
    /// texels there, deciding every point of it as the whole does.
    pub fn crop(&self, area: Area) -> Ground {
        let (lo, hi) = (area.lo.map(i64::from), area.hi.map(i64::from));
        Ground {
            clearings: self
                .clearings
                .iter()
                .filter(|b| {
                    let (a, c) = b.bounds();
                    a[0] < hi[0] && a[1] < hi[1] && c[0] >= lo[0] && c[1] >= lo[1]
                })
                .copied()
                .collect(),
            water: self.water.crop(area),
            standing: self.standing.crop(area),
            road: self.road.crop(area),
            fallen: self.fallen.iter().map(|l| l.crop(area)).collect(),
            ..self.clone()
        }
    }
}

/// The most terrain layers a ground holds.
pub const MAX_LAYERS: usize = 16;

/// How much the layers of the mask `layers` hold the ground at `(x, z)`
/// (Q16): each layer's control share times its slope and altitude bands,
/// then the sum of the mask's lead over the strongest other layer as a
/// share of all of them, from 0.45 behind to 0.25 ahead along the fade
/// curve (the first layer where none shows).
pub fn presence(ground: &Ground, r: &Rasters, layers: u32, x: i32, z: i32) -> u32 {
    let count = ground.layers.len() as u32;
    let (steep, altitude) = match ground.height {
        Some(h) => (steepness(r.gradient(h, x, z)), r.sample(h, x, z)),
        None => (0, 0),
    };
    let (mut mine, mut other, mut sum) = (0u32, 0u32, 0u32);
    for (i, l) in ground.layers.iter().enumerate() {
        let w = qmul(
            qmul(r.share(l.control, x, z, ONE), band(steep, l.slope)),
            band(altitude, l.altitude),
        );
        sum += w;
        if layers >> i & 1 != 0 {
            mine += w;
        } else {
            other = other.max(w);
        }
    }
    if sum < 8 {
        return if layers & 1 != 0 { ONE } else { 0 };
    }
    if layers & ((1u64 << count) - 1) as u32 == 0 {
        return 0;
    }
    // (mine − other) / sum through 0.45 behind .. 0.25 ahead, the sums
    // brought under 2^15 so the quotient's numerator fits.
    let lead = mine as i32 - other as i32 + mul_shr(29_491, sum, 16) as i32;
    let span = mul_shr(45_875, sum, 16);
    if lead <= 0 {
        return 0;
    }
    let k = (32 - span.leading_zeros()).saturating_sub(15);
    let t = (((lead as u32).min(span) >> k) << 16) / (span >> k).max(1);
    crate::fixed::smooth(t)
}

/// What a rule's chance derives from it and the ground once (the host's,
/// uploaded as is): its seed's hash, its edge's width (units) and the
/// patch sizes of its edge's wander and its cluster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prepared {
    pub seed: u32,
    pub width: u32,
    pub warp: Reciprocal,
    pub cluster: Reciprocal,
}

/// [`Prepared`] of `rule` on `ground`: its edge is its edge in least radii
/// wide, at least two texels of its layer's control raster; it wanders in
/// patches twice as wide.
pub fn prepare(rule: &Rule, ground: &Ground, table: &[Raster]) -> Prepared {
    let width = rule.presence.map_or(0, |p| {
        let texel = ground
            .layers
            .get(p.layers.trailing_zeros() as usize)
            .filter(|l| l.control != NONE)
            .map_or(0, |l| {
                let s = table[l.control as usize].step;
                2 * s[0].max(s[1])
            });
        ((rule.radius[0] * p.edge) >> 8).max(texel)
    });
    Prepared {
        seed: hash(rule.seed ^ 0x9e37_79b9),
        width,
        warp: Reciprocal::of(2 * width),
        cluster: Reciprocal::of(rule.cluster.map_or(1, |c| c.scale)),
    }
}

/// A rule in placement order ([`crate::grid::order`]) with what it
/// derives once.
pub type Placed<'a> = (&'a Rule, Prepared);

/// The chance at `(x, z)` of rule `k` of `placed` (the rules in placement
/// order, `k` and those before it at least) and its edge there (Q16
/// both): where it grows ([`grows`]) times how its site suits it, the
/// bands of its shade and its moisture under the canopy of the rules
/// before it.
pub fn chance(
    placed: &[Placed],
    k: usize,
    ground: &Ground,
    r: &Rasters,
    x: i32,
    z: i32,
) -> [u32; 2] {
    let (rule, prep) = &placed[k];
    let base = grows(rule, prep, ground, r, x, z);
    if base[0] == 0 || (rule.shade.is_none() && rule.moisture.is_none()) {
        return base;
    }
    let s = suits(rule, ground, r, x, z, canopy(placed, k, ground, r, x, z));
    [qmul(base[0], s), qmul(base[1], s)]
}

/// The share of the sky over `(x, z)` the ground's standing trees and the
/// first `k` rules of `placed` shut (Q16): each one's chance there times
/// its [`Rule::canopy`], one over another. A rule's site reads the canopy of those before it, so
/// the rules are walked in order and none reads itself.
pub fn canopy(placed: &[Placed], k: usize, ground: &Ground, r: &Rasters, x: i32, z: i32) -> u32 {
    let mut over = ground.standing.at(x, z);
    for (rule, prep) in &placed[..k] {
        if rule.canopy == 0 {
            continue;
        }
        let mut c = grows(rule, prep, ground, r, x, z)[0];
        if c == 0 {
            continue;
        }
        if rule.shade.is_some() || rule.moisture.is_some() {
            c = qmul(c, suits(rule, ground, r, x, z, over));
        }
        over += qmul(qmul(c, rule.canopy), ONE - over);
    }
    over
}

/// The moisture noise's seed.
const DAMP_SEED: u32 = 0x6d2b_79f5;

/// How damp the ground at `(x, z)` is under a canopy of share `canopy`
/// (Q16), by the ground's [`Moisture`]: open level ground's, less on a
/// slope (slopes shed water), more under a canopy, swung by a noise of
/// its patches; whole where water stands over it, the rest of the way to
/// whole over the bank above the water.
pub fn moisture(ground: &Ground, r: &Rasters, x: i32, z: i32, canopy: u32) -> u32 {
    let (steep, y) = match ground.height {
        Some(h) => (steepness(r.gradient(h, x, z)), r.sample(h, x, z)),
        None => (0, 0),
    };
    // The slope's cosine from its tan²: 1 / √(1 + tan²), the root in Q8.
    let cos = (ONE << 8) / isqrt(ONE + (steep as u32).min(1 << 28));
    let w = &ground.moisture;
    let n = noise::fbm(DAMP_SEED, w.patch, x, z);
    let m = (w.open + (w.patches >> 1) + qmul(w.canopy, canopy)) as i32
        - qmul(w.slope, ONE - cos) as i32
        - qmul(w.patches, n) as i32;
    let m = m.clamp(0, ONE as i32) as u32;
    match ground.water.depth(x, y, z) {
        DRY => m,
        depth => m + qmul(ONE - m, linear(depth, -w.bank, 0)),
    }
}

/// How the site at `(x, z)` suits `rule` under a canopy of share `canopy`
/// (Q16): its shade's band of the canopy times its moisture's band.
fn suits(rule: &Rule, ground: &Ground, r: &Rasters, x: i32, z: i32, canopy: u32) -> u32 {
    let mut s = ONE;
    if let Some(b) = rule.shade {
        s = band(canopy as i32, b);
    }
    if let Some(b) = rule.moisture {
        s = qmul(s, band(moisture(ground, r, x, z, canopy) as i32, b));
    }
    s
}

/// Where a rule grows whatever its site, its chance at `(x, z)` and its
/// edge there (Q16 both): zero in a hole, a mask, a clearing or water
/// outside its depths; else its layer's presence (read on a triangular
/// grid one edge width apart, at the warped point, capped at the root's
/// own presence) times its depths' fade and its cluster's, times its
/// density. The edge is all but the density: a copy there grows that share of the way along its scale range.
pub fn grows(
    rule: &Rule,
    prep: &Prepared,
    ground: &Ground,
    r: &Rasters,
    x: i32,
    z: i32,
) -> [u32; 2] {
    if let Some(hole) = ground.hole
        && r.nearest(hole, x, z) != 0
    {
        return [0, 0];
    }
    if rule
        .masks
        .iter()
        .any(|m| r.share(m.raster, x, z, 0) >= m.threshold)
    {
        return [0, 0];
    }
    let y = ground.height.map_or(0, |id| r.sample(id, x, z));
    if ground.clearings.iter().any(|b| b.clears(x, y, z)) {
        return [0, 0];
    }
    let mut shore = ONE;
    if rule.depth != ANY_DEPTH {
        let depth = ground.water.depth(x, y, z);
        if depth < rule.depth[1] || depth > rule.depth[2] {
            shore = band(depth, rule.depth);
            if shore == 0 {
                return [0, 0];
            }
        }
    }
    if let Some(b) = rule.road {
        shore = qmul(shore, band(ground.road.at(x, z) as i32, b));
    }
    if let Some(b) = rule.slope {
        let steep = (ground.height).map_or(0, |h| steepness(r.gradient(h, x, z)));
        shore = qmul(shore, band(steep, b));
    }
    if let Some(k) = rule.fallen {
        shore = qmul(
            shore,
            ground.fallen.get(k as usize).map_or(0, |l| l.at(x, z)),
        );
    }
    if shore == 0 {
        return [0, 0];
    }
    let mut edge = match rule.presence {
        None => ONE,
        Some(p) if prep.width == 0 => presence(ground, r, p.layers, x, z),
        Some(p) => {
            let local = presence(ground, r, p.layers, x, z);
            if local == 0 {
                return [0, 0];
            }
            // Interpolate the habitat, not the random draw. Two random
            // samples of a painted step give each accepted tree either
            // full size or one intermediate size, even at the fringe.
            let w = prep.width.clamp(1, 1 << 16) as i32;
            let [wx, wz] = noise::warp(prep.seed, prep.warp, prep.width / 2, x, z);
            let (cx, cz) = (x.wrapping_add(wx), z.wrapping_add(wz));
            let (fx, fz) = (cx.rem_euclid(w), cz.rem_euclid(w));
            let (bx, bz) = (cx.wrapping_sub(fx), cz.wrapping_sub(fz));
            let read = |dx, dz| {
                presence(
                    ground,
                    r,
                    p.layers,
                    bx.wrapping_add(dx),
                    bz.wrapping_add(dz),
                )
            };
            let a = read(0, 0) as i32;
            let b = if fx >= fz { read(w, 0) } else { read(0, w) } as i32;
            let c = read(w, w) as i32;
            (a + smul_shr(b - a, linear(fx.max(fz), 0, w) as i32, 16)
                + smul_shr(c - b, linear(fx.min(fz), 0, w) as i32, 16))
            .clamp(0, local as i32) as u32
        }
    };
    edge = qmul(edge, shore);
    if let Some(c) = rule.cluster {
        let n = noise::fbm(mix(prep.seed, 0x632b_e5ab), prep.cluster, x, z) as i32;
        let t = c.threshold as i32;
        edge = qmul(edge, ramp(n, t - c.band as i32, t + c.band as i32));
    }
    [qmul(edge, r.share(rule.density, x, z, ONE)), edge]
}

impl Exclusion {
    /// Whether it holds `(x, z)`.
    pub fn holds(&self, x: i32, z: i32) -> bool {
        let (x, z) = (i64::from(x), i64::from(z));
        match self {
            Exclusion::Circle { centre, radius } => {
                let (dx, dz) = (x - i64::from(centre[0]), z - i64::from(centre[1]));
                dx * dx + dz * dz <= i64::from(*radius) * i64::from(*radius)
            }
            Exclusion::Polygon { points } => {
                let mut inside = false;
                let n = points.len();
                let (x, z) = (i128::from(x), i128::from(z));
                for k in 0..n {
                    let [ax, az] = points[k].map(i128::from);
                    let [bx, bz] = points[(k + n - 1) % n].map(i128::from);
                    if (az > z) != (bz > z) {
                        // x < (bx − ax)(z − az)/(bz − az) + ax, exactly.
                        let lhs = (x - ax) * (bz - az);
                        let rhs = (bx - ax) * (z - az);
                        if (bz > az && lhs < rhs) || (bz < az && lhs > rhs) {
                            inside = !inside;
                        }
                    }
                }
                inside
            }
            Exclusion::Path { points, width } => {
                // In f64 about the segment's start: exact enough, and the
                // same on every host (the CPU's alone).
                let half = f64::from(*width) * 0.5;
                points.windows(2).any(|s| {
                    let [ax, az] = s[0].map(i64::from);
                    let [bx, bz] = s[1].map(i64::from);
                    let (ex, ez) = ((bx - ax) as f64, (bz - az) as f64);
                    let (px, pz) = ((x - ax) as f64, (z - az) as f64);
                    let len = ex * ex + ez * ez;
                    let t = if len > 0.0 {
                        ((px * ex + pz * ez) / len).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (dx, dz) = (px - ex * t, pz - ez * t);
                    dx * dx + dz * dz <= half * half
                })
            }
        }
    }
}
