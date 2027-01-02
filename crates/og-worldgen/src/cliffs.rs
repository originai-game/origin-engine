//! Cliffs: the steep bands of a terrain's ground cut into scarps, each a
//! stepped ground under one continuous bedded rock face, a mesh standing
//! over the heightfield (a stamp drawn with the terrain), because a 2 m
//! lattice can hold neither a wall nor a ledge, an overhang or a joint.
//!
//! A band is a connected run of samples steeper than [`Cliffs::slope`]
//! that drops at least [`Cliffs::height`]. Its face is traced along the
//! strike: the contour at the band's middle height (marching squares),
//! resampled every [`Cliffs::step`] metres. From each station the fall
//! line is walked down to the band's foot and up to its top, where the
//! ground eases below half the slope, reading the drawn ground (the same
//! triangles physics collides with); the feet and tops are smoothed along
//! the strike. A band that is short for the hill it climbs is a scarp only as
//! far up and down as its length bears ([`STANDS`]).
//!
//! The scarp is how a cliff stands (Selby, *Hillslope Materials and
//! Processes*, 1993, ch. 13): a free face over a talus apron, its rock in
//! beds, resistant caps over weaker beds that weather back. So the ground
//! is reshaped as the face needs it: in front of the traced line it is cut
//! to the foot, under an apron that stands [`Cliffs::talus`] of the drop
//! against the face and runs out at [`TALUS`] degrees; behind it, it is
//! filled to the top. An apron lies on the hill it buries: where that stood
//! higher, ridges of its rock are left standing out of the scree, and none lies
//! on what is steeper than it rests at. The step lies a cell and a half behind the recessed
//! lip, so the lattice's ramp across it stays behind the
//! rock, and the ground stays the collision surface, stepping where the
//! rock does.
//!
//! The face stands over the step leaning back [`Cliffs::batter`] degrees,
//! its middle on the traced line, and is built of its blocks (`blocks`):
//! panels between joints, beds some [`Cliffs::bed`] metres thick across
//! them, blocks some [`Cliffs::joint`] metres long along a bed and, where
//! the rock is shattered, pieces down to a fraction of that. The upper
//! [`Cliffs::hard`] share of the beds stands out, the soft ones lie back,
//! by up to [`Cliffs::relief`] and more where whole panels step. Each
//! block's face is one plane and all are joined, so it stays one surface.
//! Its open edges run back over the top into the filled ground. Where the
//! band stops being a cliff (its ends, a low or gentle stretch) the face,
//! the cut and the fill ease together back to the ground as it was, the
//! face sunk into it.
//!
//! The faces are drawn with [`Cliffs::layer`] whatever the slope rules lay
//! at their normals, their foot and lip taking the ground's look.
//!
//! Ground a corridor owns is never a cliff, nor cut or filled: a road's
//! graded ground, its cut and fill slopes included, and the water's
//! channel and banks (within [`WATER_CLEAR`] of it), so a river falls over
//! a ledge between faces, never through one. Both stand at their full height
//! up to the water.

pub mod ageing;
mod blocks;
mod ledges;

use crate::strata::Strata;
use crate::{Field, Lattice};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use og_core::hash::{mix64, unit24_of64};
use std::collections::{BTreeMap, BTreeSet};

pub use ledges::Ledges;

/// What a cliffs stage finds and builds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cliffs {
    /// The least slope a cliff's ground stands at (degrees).
    pub slope: f32,
    /// The least drop of a band to be a cliff (m).
    pub height: f32,
    /// Metres between the ground's stations along a face.
    pub step: f32,
    /// How far a hard bed stands out of the soft rock under it (m).
    pub relief: f32,
    /// Metres from one bed to the next, and the share of each that is hard.
    pub bed: f32,
    pub hard: f32,
    /// The mean length of a bed's blocks between joints (m).
    pub joint: f32,
    /// Degrees the face leans back from vertical.
    pub batter: f32,
    /// How high the talus apron stands against the face, as a share of its
    /// drop.
    pub talus: f32,
    /// The terrain layer the faces are drawn with, and the one painted
    /// over their talus aprons.
    pub layer: Option<u32>,
    pub apron: Option<u32>,
    /// How it steps the slopes that are no cliff (`None`: it leaves them).
    pub ledges: Option<Ledges>,
    pub rock: Rock,
    /// How the beds lie, and which rock of the pile is hard.
    pub strata: Strata,
    pub seed: u32,
}

/// What rock a cliff is of: how it breaks and how it wears. Whatever the
/// numbers, its blocks tile the wall and nothing of it hangs loose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// How far it is broken within its joints, from uncracked blocks (0) to
    /// rubble that still holds (1).
    pub fracture: f32,
    /// How far its breaks stray from the beds and joints: 0 square and level,
    /// 1 bent, and two in three of the cracks aslant. It adds no cracks.
    pub disorder: f32,
    /// The most an arris has worn round: a radius, as a share of a bed's
    /// thickness or a joint's length, whichever is less.
    pub wear: f32,
    /// How thick the leaves within a bed are (m), and the most one stands out
    /// of the next (m).
    pub lamina: f32,
    pub etch: f32,
    /// How far a face swells and sinks between its joints (m).
    pub swell: f32,
    /// How far its beds part into massive ones and runs of thin ones, 0 to 1.
    pub contrast: f32,
}

impl Cliffs {
    /// How far apart the joints of a bed so `thick` stand: the thicker, the
    /// further (Ladeira & Price 1981), by as much as its beds differ.
    fn spacing(&self, thick: f32) -> f32 {
        if self.rock.contrast <= 0.0 {
            return self.joint;
        }
        let much = (thick / self.bed).clamp(0.4, 4.0);
        self.joint * og_core::math::pow(much, 0.6 * self.rock.contrast)
    }

    /// The rock a bed so `thick` breaks as: a massive one in larger pieces.
    fn within(&self, thick: f32) -> Cliffs {
        if self.rock.contrast <= 0.0 {
            return *self;
        }
        Cliffs {
            bed: self.bed.max(thick),
            joint: self.spacing(thick),
            ..*self
        }
    }
}

impl Default for Rock {
    fn default() -> Self {
        Self {
            fracture: 0.5,
            disorder: 0.5,
            wear: 0.1,
            lamina: 0.42,
            etch: 0.3,
            swell: 0.05,
            contrast: 0.0,
        }
    }
}

/// One face, in the lattice's world frame (metres): positions, normals,
/// uvs (metres along the strike and up the face), triangles and the layer
/// it is drawn with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CliffMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub layer: Option<u32>,
    /// Metres per colour band of its rock (its beds' mean thickness).
    pub bed: f32,
    /// How high each of its faces stands (m), where it holds many up a hill
    /// (0: it is one).
    pub rise: f32,
    /// The cliffs stage whose rock it is of, counted from 0, if any.
    pub stage: Option<usize>,
    /// Which bed of the pile each vertex is of, as [`Beds`] counts them (empty:
    /// it was not cut from one).
    pub beds: Vec<i32>,
    /// What each vertex's rock multiplies its layer's colour by, 128 for one
    /// (empty: nothing).
    pub tint: Vec<[u8; 3]>,
    /// How it has weathered ([`ageing::age`]); empty: not at all.
    pub aged: ageing::Aged,
    /// It is no rock but the hill's own surface, laid over the step behind a
    /// crest: it has no layer, beds or weathering of its own, and follows the
    /// rock it lies behind.
    pub ground: bool,
}

/// Metres from the water a cliff keeps clear of: the channel's banks and
/// a fall's lip are the water's to draw.
pub const WATER_CLEAR: f32 = 1.5;

/// The angle of repose a talus apron runs out at (degrees): angular scree
/// rests at 34 to 37 (Selby 1993, ch. 13).
pub const TALUS: f32 = 35.0;

/// How far apart the ribs stand that the hill leaves in a talus apron, as a
/// share of the apron's run, and the samples that takes at least; how high they
/// stand, as a share of that, and of the hill that stood there.
const RIBS: f32 = 0.45;
const RIB_ACROSS: f32 = 6.0;
const RIB_HIGH: f32 = 0.4;
const RIB_LEFT: f32 = 0.6;
/// The samples a rib is long at least, how many times as long as it is wide,
/// and how high it stands where that is measured (m): what is shorter or
/// rounder would be a cone standing alone in the scree, and is left out.
const RIB_LONG: f32 = 12.0;
const RIB_SLIM: f32 = 1.4;
const RIB_FROM: f32 = 0.5;
/// Degrees past [`TALUS`] over which scree gives way to the rock under it.
const BARES: f32 = 9.0;

/// The most stations a face has, and rows up it.
const MAX_STATIONS: usize = 4096;
const MAX_ROWS: usize = 160;
/// The most metres between the heights a face's wall is walked at.
const ROW: f32 = 0.2;
/// The longest walk from a station to a face's foot or top (m).
const REACH: f32 = 60.0;
/// How far a scarp stands over the line it was traced on, and reaches down
/// under it, at most, as a share of its length. Its wall stands on that line
/// however far back the slope runs to its top: a rib between two gullies, a few
/// metres wide and steep all the way up a mountain, would be a slab as high as
/// the mountain with nothing behind it.
const STANDS: f32 = 0.75;
/// How steeply a wall's top climbs along the strike at most (m per m).
const CREST_CLIMB: f32 = 2.0;
/// How steeply the rock comes down to its ends, and the hill that has come
/// down behind it climbs along the strike, at least (m per m): a face tall for
/// its length takes more. The hill climbs no slower than the rock, or the
/// rock's back would stand clear of it.
const END_FALL: f32 = 1.0;
/// The steepest that rock comes down where the ground eases. A face tall for
/// its length would keep a few blocks standing alone in the hill above it.
const ROCK_FALL: f32 = 1.6;
/// How much steeper than [`Cliffs::slope`] ground is where a cliff stands at
/// its full height (as a share of the tangent).
const EASED: f32 = 1.3;
/// The metres over which a face's relief and the ground's cut and fill
/// ease out at its ends.
const TAPER: f32 = 4.0;
/// The cells outward along its normal at which rock reads the ground's
/// material: `stamp_ground` in terrain_stamp.wgsl.
const READ: f64 = 1.5;
/// How much farther than the nearest stretch of a face another still has a
/// share in the ground, for each metre from the face.
const WIDEN: f32 = 0.2;
/// Metres a face eased back to the ground lies sunk in it.
const SUNK: f32 = 0.3;

/// Which ground a stage's cliffs stand on, where others share it. Where a scarp
/// runs on past that ground and another stage goes on with it, the two rocks
/// meet at their full height, each running a joint into the other. Where none
/// does it is cut: its rock comes down into the slope, as it does wherever a
/// scarp ends on ground still steep.
#[derive(Clone, Copy, Debug, Default)]
pub struct Share<'a> {
    /// The ground as it lay before the first of them cut it, which all find
    /// their cliffs on (`None`: as it lies).
    pub before: Option<&'a Field<f32>>,
    /// The samples whose ground stages before it have built on.
    pub taken: Option<&'a [f32]>,
    /// How far each sample is its own: from half on it is (`None`: all).
    pub mask: Option<&'a [f32]>,
    /// The stages after it, which build on what it leaves.
    pub later: &'a [Later<'a>],
}

/// What a stage has to know of one that comes after it: where it finds cliffs.
#[derive(Clone, Copy, Debug)]
pub struct Later<'a> {
    /// Its [`Share::mask`], [`Cliffs::slope`] and [`Cliffs::height`].
    pub mask: Option<&'a [f32]>,
    pub slope: f32,
    pub height: f32,
}

/// Finds the cliffs of `field` and builds their faces, cutting and filling
/// the ground under each.
/// `owned` holds, per sample, whether a corridor owns it (no cliff there).
pub fn cliffs(
    lattice: &Lattice,
    field: &mut Field<f32>,
    owned: &[bool],
    share: Share,
    p: &Cliffs,
) -> Result<Built, String> {
    let ok = |v: f32| v.is_finite() && v >= 0.0;
    if !(ok(p.slope)
        && p.slope < 90.0
        && ok(p.height)
        && p.step > 0.0
        && ok(p.relief)
        && p.bed > 0.0)
        || !((0.0..=1.0).contains(&p.hard)
            && p.joint > 0.0
            && (0.0..60.0).contains(&p.batter)
            && (0.0..=1.0).contains(&p.talus)
            && (0.0..=1.0).contains(&p.rock.fracture)
            && (0.0..=1.0).contains(&p.rock.disorder)
            && (0.0..=1.0).contains(&p.rock.contrast)
            && ok(p.rock.wear)
            && ok(p.rock.etch)
            && ok(p.rock.swell)
            && p.rock.lamina > 0.0)
        || p.layer.is_some_and(|l| l >= 16)
        || p.apron.is_some_and(|l| l >= 16)
    {
        return Err("cliffs: needs a slope under 90, a finite height and relief, a bed, a joint and a step above 0, a batter under 60, a hard share, talus, fracture, disorder and contrast of 0 to 1, a lamina above 0 and a layer under 16".into());
    }
    let region = field.region;
    let (w, h) = (region.columns(), region.rows());
    if w < 3 || h < 3 {
        return Ok(Built::default());
    }
    let before = share.before.unwrap_or(field).clone();
    let [sx, sz] = lattice.spacing;
    let at = |c: usize, r: usize| {
        let [x, z] = lattice.position(region.index(c, r));
        [x as f32, z as f32]
    };
    let tangent = |deg: f32| {
        let (s, c) = og_core::math::sin_cos(deg.to_radians());
        s / c
    };
    let tan = tangent(p.slope);
    let falls: Vec<f32> = (0..w * h)
        .map(|i| {
            let (c, r) = (i % w, i / w);
            let (c0, c1) = (c.saturating_sub(1), (c + 1).min(w - 1));
            let (r0, r1) = (r.saturating_sub(1), (r + 1).min(h - 1));
            let dx = (before.at(c1, r) - before.at(c0, r)) / ((c1 - c0) as f64 * sx) as f32;
            let dz = (before.at(c, r1) - before.at(c, r0)) / ((r1 - r0) as f64 * sz) as f32;
            (dx * dx + dz * dz).sqrt()
        })
        .collect();
    let steep: Vec<bool> = (falls.iter().zip(owned))
        .map(|(&f, &owned)| !owned && f > 0.0 && f >= tan)
        .collect();
    // The middle height of a band, if it drops enough for a scarp.
    let scarp = |cells: &[usize], height: f32| {
        let mut ys: Vec<f32> = cells.iter().map(|&i| before.data[i]).collect();
        ys.sort_by(f32::total_cmp);
        let q = |t: f32| ys[((ys.len() - 1) as f32 * t) as usize];
        (cells.len() >= 3 && q(0.95) - q(0.05) >= height).then(|| q(0.5))
    };
    let own = |i: usize| {
        share.mask.is_none_or(|m| m[i] >= 0.5) && share.taken.is_none_or(|t| t[i] == 0.0)
    };
    // A scarp's rock is of the run it lies in on the whole ground, so one that
    // is a stage's own from end to end is what it would be without the others.
    let (run, runs) = steep_runs(&steep, w, h);
    let mine: Vec<bool> = (steep.iter().enumerate())
        .map(|(i, &s)| s && own(i))
        .collect();
    let (band, bands) = steep_runs(&mine, w, h);
    let mut parts = vec![0u64; runs.len()];
    // Where the rock of another stage stands, or will.
    let mut theirs: Vec<bool> = (0..w * h)
        .map(|i| steep[i] && share.taken.is_some_and(|t| t[i] > 0.0))
        .collect();
    for l in share.later {
        let tan = tangent(l.slope);
        let on: Vec<bool> = (0..w * h)
            .map(|i| {
                let on = l.mask.is_none_or(|m| m[i] >= 0.5) && !own(i);
                on && !owned[i] && falls[i] > 0.0 && falls[i] >= tan
            })
            .collect();
        for cells in steep_runs(&on, w, h).1 {
            if scarp(&cells, l.height).is_some() {
                cells.iter().for_each(|&i| theirs[i] = steep[i]);
            }
        }
    }
    // A wall a river falls down is no stage's, and stands as high as theirs:
    // brought down to either side of it, the hill would leave the river alone
    // on a pillar.
    let falls: Vec<bool> = (falls.iter().zip(owned))
        .map(|(&f, &owned)| owned && f > 0.0 && f >= tan)
        .collect();
    for cells in steep_runs(&falls, w, h).1 {
        if scarp(&cells, p.height).is_some() {
            cells.iter().for_each(|&i| theirs[i] = true);
        }
    }
    // Two that meet stand on one line: that of the whole they make.
    let both: Vec<bool> = mine.iter().zip(&theirs).map(|(a, b)| a | b).collect();
    let (joined, wholes) = steep_runs(&both, w, h);
    // How many samples a scarp runs into another's rock, where it meets one.
    let lap = (1.5 * p.joint / sx.min(sz) as f32).ceil().max(2.0) as usize;
    let steep = [&steep, &mine].map(|s| s.iter().filter(|&&s| s).count() as u32);
    let mut taken = vec![0.0f32; w * h];
    let mut out = Vec::new();
    let mut aprons = vec![0.0f32; w * h];
    let mut walls = vec![-1.0f32; w * h];
    for (id, cells) in bands.iter().enumerate() {
        let whole = run[cells[0]] as usize;
        let salt = whole as u64 | parts[whole] << 32;
        parts[whole] += 1;
        if scarp(cells, p.height).is_none() {
            continue;
        }
        let Some(level) = scarp(&wholes[joined[cells[0]] as usize], 0.0) else {
            continue;
        };
        cells.iter().for_each(|&i| taken[i] = 1.0);
        let on = run_on(cells, &theirs, lap, [w, h]);
        // Cells next to the band (a sample of it at a corner, or beside).
        let near = |c: usize, r: usize| {
            (0..2).any(|a| {
                (0..2).any(|b| {
                    let i = (r + b) * w + c + a;
                    band[i] == id as u32 || on.contains(&i)
                })
            })
        };
        for line in contours(&before, w, h, level, &near) {
            let xz: Vec<[f32; 2]> = line
                .iter()
                .map(|&(c, r)| {
                    let a = at(0, 0);
                    [a[0] + c * sx as f32, a[1] + r * sz as f32]
                })
                .collect();
            // Its own two ends: where it is parted, another wall goes on.
            let open = xz.first() != xz.last();
            // How far either runs into another's rock.
            let laps = |back: bool| {
                let at = |k: usize| if back { line.len() - 1 - k } else { k };
                let of = |k: usize| {
                    let (c, r) = line[at(k)];
                    let i = r.round() as usize * w + c.round() as usize;
                    (band[i] == id as u32, on.contains(&i))
                };
                let own = (0..line.len()).find(|&k| of(k).0);
                let own = own.filter(|&own| (0..own).any(|k| of(k).1));
                let far: f32 = (1..=own.unwrap_or(0))
                    .map(|k| Vec2::from(xz[at(k)]).distance(xz[at(k - 1)].into()))
                    .sum();
                // Less would leave a gap where their ground is parted.
                if far > 1.5 * sx.max(sz) as f32 {
                    far
                } else {
                    0.0
                }
            };
            let laps = [false, true].map(|back| if open { laps(back) } else { 0.0 });
            let mut pieces: Vec<Vec<[f32; 2]>> = (parted(lattice, &before, &xz, p.step, tan))
                .into_iter()
                .map(<[_]>::to_vec)
                .collect();
            let laps = match open {
                true => laps,
                false => close(&mut pieces, lap as f32 * sx.min(sz) as f32),
            };
            let last = pieces.len() - 1;
            for (k, xz) in pieces.into_iter().enumerate() {
                let faces = face(
                    lattice,
                    &before,
                    field,
                    &mut aprons,
                    &mut walls,
                    owned,
                    &xz,
                    [open && k == 0, open && k == last],
                    [(0, laps[0]), (last, laps[1])]
                        .map(|(at, lap)| if k == at { lap } else { 0.0 }),
                    p,
                    salt,
                );
                out.extend(faces.into_iter().flatten());
            }
        }
    }
    // A face reaches to its scarp's foot and top, past where its ground ends.
    for (taken, (&apron, &wall)) in taken.iter_mut().zip(aprons.iter().zip(&walls)) {
        if apron >= 0.5 || wall >= 0.0 {
            *taken = 1.0;
        }
    }
    bare_ribs(lattice, field, &mut aprons);
    bare_steps(lattice, field, &out, &mut walls);
    let mut built = Built {
        faces: out,
        aprons,
        walls,
        taken,
        steep,
    };
    if let Some(l) = &p.ledges {
        let rock = ledges::tops(lattice, field, &built.faces);
        let open: Vec<bool> = (0..w * h)
            .map(|i| !owned[i] && rock[i] < field.data[i] - 0.15 && own(i))
            .collect();
        ledges::ledges(lattice, field, &open, owned, &mut built, p, l);
    }
    Ok(built)
}

/// The runs of samples that are `steep` and touch, at a corner or beside: which
/// each sample is in (`u32::MAX`: none) and the samples of each.
fn steep_runs(steep: &[bool], w: usize, h: usize) -> (Vec<u32>, Vec<Vec<usize>>) {
    let mut run = vec![u32::MAX; w * h];
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for s in 0..w * h {
        if !steep[s] || run[s] != u32::MAX {
            continue;
        }
        let id = runs.len() as u32;
        let mut cells = vec![s];
        run[s] = id;
        let mut k = 0;
        while k < cells.len() {
            let (c, r) = (cells[k] % w, cells[k] / w);
            k += 1;
            for r in r.saturating_sub(1)..(r + 2).min(h) {
                for c in c.saturating_sub(1)..(c + 2).min(w) {
                    let n = r * w + c;
                    if steep[n] && run[n] == u32::MAX {
                        run[n] = id;
                        cells.push(n);
                    }
                }
            }
        }
        runs.push(cells);
    }
    (run, runs)
}

/// The samples of `theirs` that lie up to `far` on from the band `cells`.
fn run_on(cells: &[usize], theirs: &[bool], far: usize, [w, h]: [usize; 2]) -> BTreeSet<usize> {
    let mut on = BTreeSet::new();
    let mut from = cells.to_vec();
    for _ in 0..far {
        let mut next = Vec::new();
        for i in from {
            let (c, r) = (i % w, i / w);
            for r in r.saturating_sub(1)..(r + 2).min(h) {
                for c in c.saturating_sub(1)..(c + 2).min(w) {
                    if theirs[r * w + c] && on.insert(r * w + c) {
                        next.push(r * w + c);
                    }
                }
            }
        }
        from = next;
    }
    on
}

/// The samples of `lifts` (metres each is raised) that are of a ridge: of a
/// patch raised by [`RIB_FROM`] that is long and slim enough, or of its skirt.
fn ridges(lifts: &BTreeMap<usize, f32>, [w, h]: [usize; 2], cell: [f32; 2]) -> BTreeSet<usize> {
    let around = |i: usize| {
        let (c, r) = (i % w, i / w);
        (r.saturating_sub(1)..(r + 2).min(h))
            .flat_map(move |r| (c.saturating_sub(1)..(c + 2).min(w)).map(move |c| r * w + c))
    };
    let grow = |from: Vec<usize>, seen: &mut BTreeSet<usize>, takes: &dyn Fn(f32) -> bool| {
        let mut patch = from;
        let mut k = 0;
        while k < patch.len() {
            for i in around(patch[k]) {
                if lifts.get(&i).is_some_and(|&l| takes(l)) && seen.insert(i) {
                    patch.push(i);
                }
            }
            k += 1;
        }
        patch
    };
    let (mut seen, mut kept) = (BTreeSet::new(), BTreeSet::new());
    for (&i, _) in lifts.iter().filter(|l| *l.1 > RIB_FROM) {
        if !seen.insert(i) {
            continue;
        }
        let patch = grow(vec![i], &mut seen, &|l| l > RIB_FROM);
        // The axes of an even ellipse spread as the patch is.
        let at = |i: usize| Vec2::new((i % w) as f32 * cell[0], (i / w) as f32 * cell[1]);
        let count = patch.len() as f32;
        let from = at(i);
        let middle = patch.iter().map(|&i| at(i) - from).sum::<Vec2>() / count;
        let (mut xx, mut zz, mut xz) = (0.0f32, 0.0f32, 0.0f32);
        for &i in &patch {
            let d = at(i) - from - middle;
            xx += d.x * d.x / count;
            zz += d.y * d.y / count;
            xz += d.x * d.y / count;
        }
        let half = 0.5 * (xx + zz);
        let apart = (0.25 * (xx - zz) * (xx - zz) + xz * xz).sqrt();
        let [long, wide] = [half + apart, half - apart].map(|v| 4.0 * v.max(0.0).sqrt());
        if long >= RIB_LONG * cell[0].max(cell[1]) && long >= RIB_SLIM * wide {
            kept.extend(patch.iter().copied());
            grow(patch, &mut kept, &|l| l <= RIB_FROM);
        }
    }
    kept
}

/// Takes the scree off the ground of an apron that is steeper than it rests
/// at. The slope is the apron's own: not that up the face behind it.
fn bare_ribs(lattice: &Lattice, field: &Field<f32>, aprons: &mut [f32]) {
    let (w, h) = (field.region.columns(), field.region.rows());
    let laid = aprons.to_vec();
    let [rests, bare] = [TALUS + 1.0, TALUS + BARES].map(|deg| {
        let (s, c) = og_core::math::sin_cos(deg.to_radians());
        s / c
    });
    let climbs = |i: usize, at: usize, count: usize, step: usize, cell: f64| {
        let a = if at > 0 && laid[i - step] > 0.0 {
            i - step
        } else {
            i
        };
        let b = if at + 1 < count && laid[i + step] > 0.0 {
            i + step
        } else {
            i
        };
        let run = ((b - a) / step) as f32 * cell as f32;
        (field.data[b] - field.data[a]) / run.max(cell as f32)
    };
    for i in (0..w * h).filter(|&i| laid[i] > 0.0) {
        let x = climbs(i, i % w, w, 1, lattice.spacing[0]);
        let z = climbs(i, i / w, h, w, lattice.spacing[1]);
        aprons[i] *= 1.0 - smooth(rests, bare, (x * x + z * z).sqrt());
    }
}

/// The ground steps up behind a crest, under the rock laid over it, and its
/// samples there count as level. Where a step stands out of the rock by more
/// than it runs, the two it runs between keep their own slope; but not for
/// the top of a tall one, whose foot lies deep under level rock.
fn bare_steps(lattice: &Lattice, field: &Field<f32>, faces: &[CliffMesh], walls: &mut [f32]) {
    let region = field.region;
    let (w, h) = (region.columns(), region.rows());
    let first = lattice.position(region.index(0, 0));
    // The highest rock over each sample and each middle between two.
    let wide = 2 * w - 1;
    let mut over = vec![f32::MIN; wide * (2 * h - 1)];
    let place = |v: u32, m: &CliffMesh| {
        let [x, y, z] = m.positions[v as usize];
        let on = |v: f32, k: usize| (2.0 * (f64::from(v) - first[k]) / lattice.spacing[k]) as f32;
        Vec3::new(on(x, 0), y, on(z, 1))
    };
    for m in faces {
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|v| place(v, m));
            let area = (b - a).xz().perp_dot((c - a).xz());
            if area.abs() < 1e-9 {
                continue;
            }
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            let span = |low: f32, high: f32, count: usize| {
                low.ceil().max(0.0) as usize..(high.floor() + 1.0).clamp(0.0, count as f32) as usize
            };
            for r in span(low.z, high.z, 2 * h - 1) {
                for q in span(low.x, high.x, wide) {
                    let at = Vec2::new(q as f32, r as f32) - a.xz();
                    let u = at.perp_dot((c - a).xz()) / area;
                    let v = (b - a).xz().perp_dot(at) / area;
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                        let top = &mut over[r * wide + q];
                        *top = top.max(a.y + u * (b.y - a.y) + v * (c.y - a.y));
                    }
                }
            }
        }
    }
    let mut bare = Vec::new();
    for r in 0..h {
        for c in 0..w {
            let i = r * w + c;
            let mut step = |j: usize, middle: usize, run: f64| {
                let (a, b) = (field.data[i], field.data[j]);
                let shown = a.max(b) - over[middle].max(a.min(b));
                if f64::from(shown) > run && shown > 0.1 * (a - b).abs() {
                    bare.extend([i, j]);
                }
            };
            if c + 1 < w {
                step(i + 1, 2 * r * wide + 2 * c + 1, lattice.spacing[0]);
            }
            if r + 1 < h {
                step(i + w, (2 * r + 1) * wide + 2 * c, lattice.spacing[1]);
            }
        }
    }
    for i in bare {
        if walls[i] == 0.0 {
            walls[i] = -1.0;
        }
    }
}

/// What a cliffs stage builds: its faces and, per sample, how much of it
/// is a talus apron (0 to 1), which the stage paints with
/// [`Cliffs::apron`], and the slope of the rock drawn over it (degrees, -1
/// where none is): the ground is level under a steep face and steep under
/// the level return over its top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    pub faces: Vec<CliffMesh>,
    pub aprons: Vec<f32>,
    pub walls: Vec<f32>,
    /// 1 at the samples of the cliffs taken.
    pub taken: Vec<f32>,
    /// How many samples are steeper than [`Cliffs::slope`], and how many of
    /// those are the stage's own.
    pub steep: [u32; 2],
}

/// The beds the faces of one terrain cut: from a fixed origin, so every
/// face's beds line up, each bed its own thickness, hard share and how far
/// it stands out, as real sequences alternate thick and thin, resistant and
/// weak (Selby 1993). Bed thicknesses are log-normal, not uniform (Bokman
/// 1957; Carlson & Grotzinger 2001: their spread spans an order of
/// magnitude), and come in packages: runs of thin flaggy beds between
/// massive ones, each package its own scale (0.4 to 1.6), each bed 0.2 to
/// 2.2 times [`Cliffs::bed`] within it. An even spacing drew a cliff as a
/// stack of pancakes. [`Rock::contrast`] draws that out: in every seven beds
/// one is massive, 2 to 4.4 times the mean, now and then another thick, and the rest a run of thin
/// ones, a quarter to three quarters of it, so the mean stays about the same.
struct Beds {
    /// The bottom of each bed from the first, its thickness, hard share
    /// and stand.
    beds: Vec<(f32, f32, f32, f32)>,
    first: i64,
}

impl Beds {
    const ORIGIN: f32 = -512.0;

    fn new(p: &Cliffs, lo: f32, hi: f32) -> Beds {
        let unit = |k: i64, salt: u64| {
            unit24_of64(mix64((k as u64) ^ mix64(salt ^ u64::from(p.seed) << 8)))
        };
        // A package a few beds long: its own scale, the beds in it
        // log-normal about it (`e^(1.5 z)`, z from the sum of two
        // uniforms, so most beds near the scale, a few thin or massive).
        let contrast = p.rock.contrast;
        let massive = |k: i64| {
            let (run, on) = (k.div_euclid(7), k.rem_euclid(7));
            contrast > 0.0 && on == (3.0 * unit(run, 8)) as i64
        };
        let thick = |k: i64| {
            let package = 0.4 + 1.2 * unit(k.div_euclid(4), 6);
            let z = unit(k, 1) + unit(k, 7) - 1.0;
            let mixed =
                (p.bed * package * og_core::math::exp(1.5 * z)).clamp(0.2 * p.bed, 2.2 * p.bed);
            if contrast <= 0.0 {
                return mixed;
            }
            let (run, on) = (k.div_euclid(7), k.rem_euclid(7));
            let apart = if massive(k) {
                2.0 + 2.4 * unit(k, 9)
            } else if on == 4 + (3.0 * unit(run, 10)) as i64 && unit(run, 11) < 0.4 {
                1.2 + unit(k, 9)
            } else {
                0.25 + 0.5 * unit(k, 9)
            };
            mixed * og_core::math::pow(apart * p.bed / mixed, contrast)
        };
        let mut y = Self::ORIGIN;
        let mut k = 0i64;
        while y > lo {
            k -= 1;
            y -= thick(k);
        }
        while y + thick(k) < lo {
            y += thick(k);
            k += 1;
        }
        let first = k;
        let mut beds = Vec::new();
        while y < hi {
            let thick = thick(k);
            // A third of the beds weak throughout, the rest a varied
            // resistant cap; none stands out of the pile's soft rock.
            let soft = p.strata.any() && p.strata.hard_at(f64::from(y + 0.5 * thick)) < 0.5;
            // Of beds that differ the massive ones resist and more of the thin
            // are weak.
            let weak = if massive(k) {
                0.3 * (1.0 - contrast)
            } else {
                0.3 + 0.25 * contrast
            };
            let hard = if soft || unit(k, 2) < weak {
                0.0
            } else {
                (p.hard * (0.6 + 0.8 * unit(k, 3))).clamp(0.1, 0.9)
            };
            // How far it stands: some beds barely, a few as overhangs.
            let stand = 0.2 + 1.5 * unit(k, 4) * unit(k, 4).sqrt();
            beds.push((y, thick, hard, stand));
            y += thick;
            k += 1;
        }
        Beds { beds, first }
    }

    /// The bed that lies at height `y` in the pile, or the nearest.
    fn at(&self, y: f32) -> i32 {
        let above = self.beds.partition_point(|b| b.0 <= y);
        (self.first + above.max(1) as i64 - 1) as i32
    }
}

/// The contours of `f` at `level` through the cells `near` admits, as
/// polylines in sample coordinates (column, row), each run end to end.
fn contours(
    f: &Field<f32>,
    w: usize,
    h: usize,
    level: f32,
    near: &dyn Fn(usize, usize) -> bool,
) -> Vec<Vec<(f32, f32)>> {
    // Edges by id: a cell's bottom (c, r)-(c+1, r) is 2(r w + c), its
    // left (c, r)-(c, r+1) is 2(r w + c) + 1.
    let v = |c: usize, r: usize| f.at(c, r) - level;
    let point = |e: usize| {
        let (cell, left) = (e / 2, e % 2 == 1);
        let (c, r) = (cell % w, cell / w);
        let (a, b, (c1, r1)) = if left {
            (v(c, r), v(c, r + 1), (c, r + 1))
        } else {
            (v(c, r), v(c + 1, r), (c + 1, r))
        };
        let t = (a / (a - b)).clamp(0.0, 1.0);
        (
            c as f32 + (c1 - c) as f32 * t,
            r as f32 + (r1 - r) as f32 * t,
        )
    };
    let mut segs: Vec<[usize; 2]> = Vec::new();
    for r in 0..h - 1 {
        for c in 0..w - 1 {
            if !near(c, r) {
                continue;
            }
            let corner = [v(c, r), v(c + 1, r), v(c + 1, r + 1), v(c, r + 1)];
            let code = corner
                .iter()
                .enumerate()
                .fold(0, |m, (k, x)| m | (usize::from(*x > 0.0) << k));
            let (bottom, right, top, left) = (
                2 * (r * w + c),
                2 * (r * w + c + 1) + 1,
                2 * ((r + 1) * w + c),
                2 * (r * w + c) + 1,
            );
            let centre = corner.iter().sum::<f32>() > 0.0;
            let pairs: &[[usize; 2]] = match code {
                1 | 14 => &[[left, bottom]],
                2 | 13 => &[[bottom, right]],
                3 | 12 => &[[left, right]],
                4 | 11 => &[[right, top]],
                6 | 9 => &[[bottom, top]],
                7 | 8 => &[[left, top]],
                5 if centre => &[[left, top], [bottom, right]],
                5 => &[[left, bottom], [right, top]],
                10 if centre => &[[left, bottom], [right, top]],
                10 => &[[left, top], [bottom, right]],
                _ => &[],
            };
            segs.extend_from_slice(pairs);
        }
    }
    let mut by_edge: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (k, s) in segs.iter().enumerate() {
        for e in s {
            by_edge.entry(*e).or_default().push(k);
        }
    }
    let mut used = vec![false; segs.len()];
    let mut lines = Vec::new();
    // Open lines first (from an edge one segment meets), then loops.
    let starts: Vec<usize> = by_edge
        .iter()
        .filter(|(_, s)| s.len() == 1)
        .map(|(e, _)| *e)
        .chain(segs.iter().map(|s| s[0]))
        .collect();
    for start in starts {
        let mut edges = vec![start];
        let mut e = start;
        while let Some(&k) = by_edge[&e].iter().find(|&&k| !used[k]) {
            used[k] = true;
            e = if segs[k][0] == e {
                segs[k][1]
            } else {
                segs[k][0]
            };
            edges.push(e);
        }
        if edges.len() >= 3 {
            lines.push(edges.into_iter().map(point).collect());
        }
    }
    lines
}

/// The stretches of the traced line `xz` that are each one scarp. Where it runs
/// up one side of a gully and back down the other, over a floor that falls more
/// gently than a cliff (`tan`), one ends and another begins: a wall right
/// through would dam the gully, and show whoever stands above it its back.
fn parted<'a>(
    lattice: &Lattice,
    ground: &Field<f32>,
    xz: &'a [[f32; 2]],
    step: f32,
    tan: f32,
) -> Vec<&'a [[f32; 2]]> {
    // How steep the ground is from a sample before a place to one past it, as
    // the bands read it: a floor may be no wider than the crease between two.
    let cell = lattice.spacing.map(|s| s as f32);
    let on_ground = |q: Vec2| crate::ground::value(lattice, ground, f64::from(q.x), f64::from(q.y));
    let steep = |q: Vec2| {
        let over = |to: Vec2| {
            let rise = on_ground(q + to)?.height - on_ground(q - to)?.height;
            Some(rise / (2.0 * to.length()))
        };
        Some(
            Vec2::new(
                over(Vec2::new(cell[0], 0.0))?,
                over(Vec2::new(0.0, cell[1]))?,
            )
            .length(),
        )
    };
    // Places along the line, closer than a gully's floor is wide: where, the
    // way the ground falls, how steeply, and after which point.
    let apart = 0.125 * step;
    let mut on: Vec<(Vec2, Vec2, f32, usize)> = Vec::new();
    for (k, ends) in xz.windows(2).enumerate() {
        let [a, b] = [0, 1].map(|n| Vec2::from(ends[n]));
        let cuts = (a.distance(b) / apart).ceil().max(1.0);
        for i in 0..cuts as usize {
            let q = a.lerp(b, i as f32 / cuts);
            let rise: Vec2 = on_ground(q).map_or(Vec2::ZERO, |at| at.slope.into());
            let steep = steep(q).unwrap_or(f32::MAX);
            on.push((q, -rise.normalize_or_zero(), steep, k));
        }
    }
    let side = (step / apart) as usize;
    let mut out = Vec::new();
    let (mut from, mut k) = (0, side);
    while k + side < on.len() {
        let (a, b) = (&on[k - side], &on[k + side]);
        // Both sides fall towards each other.
        let facing = a.1.dot(b.1) < 0.0 && (b.0 - a.0).dot(b.1 - a.1) < 0.0;
        let floor = (k - side..=k + side).min_by(|&a, &b| on[a].2.total_cmp(&on[b].2));
        match floor.filter(|&f| facing && on[f].2 < tan) {
            Some(floor) => {
                let at = on[floor].3;
                out.push(&xz[from..=at]);
                from = at;
                k = floor + 2 * side;
            }
            None => k += 1,
        }
    }
    out.push(&xz[from..]);
    out
}

/// Closes the scarp that goes all the way round a hill, `pieces` of one line
/// that ends where it began: that place is none of the hill's. Where a gully
/// parts it, the last piece goes on into the first. Where none does it runs
/// `lap` metres on past either end, where it meets itself as two stages' rocks
/// meet; how far those laps are is returned.
fn close(pieces: &mut Vec<Vec<[f32; 2]>>, lap: f32) -> [f32; 2] {
    if pieces.len() > 1 {
        let first = pieces.remove(0);
        let last = pieces.last_mut().expect("two pieces");
        last.extend(&first[1..]);
        return [0.0; 2];
    }
    let line = &pieces[0];
    // The points from an end to `lap` metres in, and how far that is.
    let within = |points: &mut dyn Iterator<Item = [f32; 2]>| {
        let mut far = 0.0;
        let mut out: Vec<[f32; 2]> = Vec::new();
        for q in points {
            far += (out.last()).map_or(0.0, |&l| Vec2::from(l).distance(q.into()));
            out.push(q);
            if far >= lap {
                break;
            }
        }
        (out, far)
    };
    let (head, on) = within(&mut line.iter().copied());
    let (mut tail, back) = within(&mut line.iter().rev().copied());
    let length: f32 = (line.windows(2))
        .map(|w| Vec2::from(w[0]).distance(w[1].into()))
        .sum();
    if length < 4.0 * (on + back) {
        return [0.0; 2];
    }
    tail.reverse();
    tail.extend(&line[1..]);
    tail.extend(&head[1..]);
    pieces[0] = tail;
    [back, on]
}

/// One scarp along the traced line `xz` (world metres), or `None` where it
/// is too short or nowhere a cliff: cuts and fills `field` (the ground as
/// it stands) under it and returns its rock, and the ground laid over the step
/// behind it. `outer` says which ends of `xz` no other scarp goes on from, and
/// `laps` how many metres of either lie in the rock of another stage, which goes
/// on there. `before` is the ground the bands were found on, which the stations
/// walk.
#[allow(clippy::too_many_arguments)]
fn face(
    lattice: &Lattice,
    before: &Field<f32>,
    field: &mut Field<f32>,
    aprons: &mut [f32],
    walls: &mut [f32],
    owned: &[bool],
    xz: &[[f32; 2]],
    outer: [bool; 2],
    laps: [f32; 2],
    p: &Cliffs,
    salt: u64,
) -> Option<Vec<CliffMesh>> {
    let dist = |a: [f32; 2], b: [f32; 2]| {
        ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
    };
    let mut along = vec![0.0f32];
    for k in 1..xz.len() {
        along.push(along[k - 1] + dist(xz[k - 1], xz[k]));
    }
    let length = *along.last()?;
    if length - laps[0] - laps[1] < 2.0 * p.step.max(1.0) {
        return None;
    }
    // How far a place along the strike lies from either end the rock has, and
    // how far past where another's begins.
    let to_ends = |s: f32| {
        let to = |lap: f32, s: f32| if lap > 0.0 { f32::INFINITY } else { s };
        [to(laps[0], s), to(laps[1], length - s)]
    };
    let past = |s: f32| (laps[0] - s).max(s - (length - laps[1]));
    let n = ((length / p.step).ceil() as usize + 1).clamp(2, MAX_STATIONS);
    let natural = |x: f32, z: f32| {
        crate::ground::value(lattice, before, f64::from(x), f64::from(z))
            .map(|a| (a.height, a.slope[0], a.slope[1]))
    };
    let tangent = |deg: f32| {
        let (s, c) = og_core::math::sin_cos(deg.to_radians());
        s / c
    };
    let (tan, lean, repose) = (tangent(p.slope), tangent(p.batter), tangent(TALUS));
    // The stations: where each stands on the traced line, the face's way
    // out (down the ground's gradient, smoothed along the strike so
    // neighbours never cross), how steep the ground is there and its place
    // along the strike.
    let mut stations: Vec<([f32; 2], [f32; 2], f32, f32)> = Vec::with_capacity(n);
    for i in 0..n {
        // The last may round to past the end.
        let s = (length * i as f32 / (n - 1) as f32).min(length);
        let k = along.partition_point(|&a| a < s).clamp(1, xz.len() - 1);
        let t = ((s - along[k - 1]) / (along[k] - along[k - 1]).max(1e-6)).clamp(0.0, 1.0);
        let o = [
            xz[k - 1][0] + (xz[k][0] - xz[k - 1][0]) * t,
            xz[k - 1][1] + (xz[k][1] - xz[k - 1][1]) * t,
        ];
        let (_, dx, dz) = natural(o[0], o[1])?;
        let g = (dx * dx + dz * dz).sqrt().max(1e-6);
        stations.push((o, [-dx / g, -dz / g], g, s));
    }
    for _ in 0..4 {
        let prev: Vec<[f32; 2]> = stations.iter().map(|st| st.1).collect();
        for (i, st) in stations.iter_mut().enumerate() {
            let (a, c) = (prev[i.saturating_sub(1)], prev[(i + 1).min(n - 1)]);
            let v = [
                a[0] + 2.0 * prev[i][0] + c[0],
                a[1] + 2.0 * prev[i][1] + c[1],
            ];
            let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-6);
            st.1 = [v[0] / l, v[1] / l];
        }
    }
    // Each station's foot and top (metres out along the fall line and the
    // ground's height there): the fall line walked down and up to where
    // the ground eases below half the slope, or as far as it is a scarp
    // ([`STANDS`]), smoothed along the strike.
    let walk = |o: [f32; 2], out: [f32; 2], dir: f32| -> Option<[f32; 2]> {
        let mut d = 0.0f32;
        let from = natural(o[0], o[1])?.0;
        let mut y = from;
        while d.abs() < REACH && (y - from).abs() < STANDS * length {
            let e = d + 0.25 * dir;
            let Some((ye, ax, az)) = natural(o[0] + out[0] * e, o[1] + out[1] * e) else {
                break;
            };
            // A sharp crest can reverse the slope without ever going flat.
            if (ye - y) * dir >= 0.0 {
                break;
            }
            (d, y) = (e, ye);
            if (ax * ax + az * az).sqrt() < 0.5 * tan && d.abs() > 1.0 {
                break;
            }
        }
        Some([d, y])
    };
    // Per station: [foot out, foot height, top out (negative), top height].
    let mut ends: Vec<[f32; 4]> = Vec::with_capacity(n);
    for &(o, out, _, _) in &stations {
        let [df, lo] = walk(o, out, 1.0)?;
        let [dt, hi] = walk(o, out, -1.0)?;
        ends.push([df, lo, dt, hi]);
    }
    // A fall line that misses the ledge its neighbours end on walks on up the
    // hill, and its top would stand out of the wall as a fin.
    let climb = CREST_CLIMB * length / (n - 1) as f32;
    for i in 1..n {
        ends[i][3] = ends[i][3].min(ends[i - 1][3] + climb);
    }
    for i in (0..n - 1).rev() {
        ends[i][3] = ends[i][3].min(ends[i + 1][3] + climb);
    }
    for (e, &(o, out, _, _)) in ends.iter_mut().zip(&stations) {
        let mut d = 0.0f32;
        while d > e[2] && natural(o[0] + out[0] * d, o[1] + out[1] * d)?.0 < e[3] {
            d -= 0.25;
        }
        e[2] = d.max(e[2]);
    }
    for _ in 0..6 {
        let prev = ends.clone();
        for (i, e) in ends.iter_mut().enumerate() {
            let (a, c) = (prev[i.saturating_sub(1)], prev[(i + 1).min(n - 1)]);
            for j in 0..4 {
                e[j] = (a[j] + 2.0 * prev[i][j] + c[j]) * 0.25;
            }
        }
    }
    let mut eases = [0, n - 1].map(|end| stations[end].2 <= EASED * tan);
    for (eases, lap) in eases.iter_mut().zip(laps) {
        *eases &= lap == 0.0;
    }
    // Whether the end nearer to a station is where the scarp is cut off, by the
    // edge of the terrain or of its stage's mask, and the slope goes on.
    let cut = |i: usize| {
        let end = usize::from(i >= n / 2);
        outer[end] && !eases[end]
    };
    // How much of a scarp each station is: none at the ends, where the
    // ground is no cliff or where it drops too little.
    let weight: Vec<f32> = (0..n)
        .map(|i| {
            let (_, _, g, s) = stations[i];
            let [_, lo, _, hi] = ends[i];
            // Where it is cut off its height alone runs out.
            let taper = if cut(i) {
                TAPER
            } else {
                (0.8 * (hi - lo)).min(0.25 * length).max(TAPER)
            };
            let [a, b] = to_ends(s);
            smooth(0.0, taper, a)
                * smooth(0.0, taper, b)
                * smooth(0.5 * tan, tan, g)
                * smooth(0.5 * p.height, p.height, hi - lo)
        })
        .collect();
    // A band nowhere half a scarp keeps its ground: eased part way, its face
    // would be a slab leaning out of the slope.
    if weight.iter().all(|&k| k < 0.5) {
        return None;
    }
    // The rock does not end at the hill's old brow. Its top beds have gone,
    // more of them here and fewer there, and towards either end one after
    // another until the last lies in the slope: with the ground
    // where that eases, and by length alone where it does not.
    let from_end: Vec<f32> = (stations.iter())
        .map(|st| to_ends(st.3).into_iter().fold(f32::INFINITY, f32::min))
        .collect();
    let tallest = ends.iter().map(|e| e[3] - e[1]).fold(0.0, f32::max);
    let fall = (tallest / (0.35 * length)).max(END_FALL);
    let mut steep = vec![0.0f32; n];
    let halves: [Vec<usize>; 2] = [(0..n / 2).collect(), (n / 2..n).rev().collect()];
    for (half, _) in halves.iter().zip(eases).filter(|(_, eases)| *eases) {
        let mut most = 0.0f32;
        for &i in half {
            most = most.max((stations[i].2 / tan - 1.0) / (EASED - 1.0));
            let high = ends[i][3] - ends[i][1];
            steep[i] = most.min(fall.min(ROCK_FALL) * from_end[i] / high.max(1e-3));
        }
    }
    let deepest = blocks::DEEPEST * p.relief;
    let mut tops: Vec<f32> = Vec::with_capacity(n);
    for i in 0..n {
        let [_, lo, _, hi] = ends[i];
        let (o, out, _, s) = stations[i];
        let high = hi - lo;
        let run = (1.5 * high).min(0.35 * length).max(1e-3);
        let near = (from_end[i] / run).max(steep[i]).min(1.0);
        let gone = 0.35 + 0.9 * value(s / (2.6 * p.joint), 0.5, salt ^ 0xc4e5);
        let gone = (gone.clamp(0.0, 1.0) * 1.6 * p.bed).min(0.35 * high);
        // Where it meets another rock both reach the hill's own brow.
        let met = (0..2)
            .filter(|&end| laps[end] > 0.0)
            .map(|end| [s - laps[end], length - laps[end] - s][end])
            .fold(f32::INFINITY, f32::min);
        let gone = gone * smooth(0.0, 2.0 * TAPER, met);
        let left = lo + (high * near).min(fall * from_end[i]);
        // In the other's it comes down, block by block, to nothing, though not
        // before the other's own blocks are sure to have begun.
        let end = usize::from(s > 0.5 * length);
        let into = ((past(s) / laps[end].max(1e-3) - 0.3) / 0.7).clamp(0.0, 1.0);
        tops.push((hi - gone).min(left).min(hi - high * into));
        // What is left of a scarp cut off stands as much lower on the slope,
        // and the hill over it is as it was: brought down to the rock from
        // where the whole scarp stood, it would lie in a pit.
        if left < hi && cut(i) {
            let at = |y: f32| {
                let over = |d: f32| natural(o[0] + out[0] * d, o[1] + out[1] * d);
                let mut d = ends[i][0];
                while d > ends[i][2] && over(d).is_some_and(|on| on.0 < y) {
                    d -= 0.25;
                }
                d
            };
            let d = (at(0.5 * (lo + left)) - at(0.5 * (lo + hi))).max(0.0);
            // Its deepest blocks reach no farther out than the slope's foot.
            let d = d.min((ends[i][0] - deepest - 0.5 * (left - lo) * lean).max(0.0));
            let top = at(left);
            stations[i].0 = [o[0] + out[0] * d, o[1] + out[1] * d];
            ends[i] = [ends[i][0] - d, lo, top - d, left];
        }
    }
    // The face's way out from its middle at height `y` of station `i`
    // (leaning back by the batter), its foot's and its top's.
    let mid = |i: usize| 0.5 * (ends[i][1] + ends[i][3]);
    let wall = |i: usize, y: f32| (mid(i) - y) * lean;

    let station = |s: f32| {
        let at = (s / length * (n - 1) as f32).clamp(0.0, (n - 1) as f32);
        let i = (at as usize).min(n - 2);
        (i, at - i as f32)
    };
    // Its crest is where its topmost whole blocks end.
    let lowest = (0..n).map(|i| ends[i][1]).fold(f32::MAX, f32::min) - 1.0;
    let highest = (0..n).map(|i| ends[i][3]).fold(f32::MIN, f32::max) + p.bed;
    // The rock is parted by heights in the pile, where its beds are level,
    // and stands by heights in the world: so much lower at each station.
    let place = |i: usize| stations[i].0.map(f64::from);
    let bend: Vec<f32> = (0..n)
        .map(|i| p.strata.bend(place(i)[0], place(i)[1]) as f32)
        .collect();
    let bend_at = |s: f32| {
        let (i, t) = station(s);
        bend[i] + (bend[i + 1] - bend[i]) * t
    };
    let block = |i: usize| p.strata.block(place(i)[0], place(i)[1]);
    let mut faults = vec![(0.0, p.strata.sunk(block(0)))];
    for i in 1..n {
        if block(i) != block(i - 1) {
            let s = 0.5 * (stations[i - 1].3 + stations[i].3);
            faults.push((s, p.strata.sunk(block(i))));
        }
    }
    let arm = blocks::Arm {
        from: 0.0,
        to: length,
        salt: 0,
        faults,
    };
    let pile = [
        (0..n)
            .map(|i| ends[i][1] + bend[i])
            .fold(f32::MAX, f32::min)
            - 1.0,
        (0..n)
            .map(|i| ends[i][3] + bend[i])
            .fold(f32::MIN, f32::max)
            + p.bed,
    ];
    let top_at = |s: f32| {
        let (i, t) = station(s);
        tops[i] + (tops[i + 1] - tops[i]) * t + bend_at(s)
    };
    let mut rock: Vec<_> = blocks::part(p, salt, std::slice::from_ref(&arm), pile)
        .into_iter()
        .flat_map(|b| b.stepped(p, &top_at))
        .filter(|b| b.middle()[1] < top_at(b.middle()[0]))
        .collect();
    blocks::settle(p, &mut rock, |_| false);
    // Ease the face into the original terrain at either end.
    let cross = |i: usize, y: f32, limit: f32| -> ([f32; 3], f32) {
        let (o, out, _, _) = stations[i];
        let at = |d: f32| natural(o[0] + out[0] * d, o[1] + out[1] * d).map(|g| g.0);
        let y0 = at(0.0).unwrap_or(y);
        let dir = if y0 > y { 1.0 } else { -1.0 };
        let mut d = 0.0f32;
        // A neighbouring station can pull the smoothed lip above this
        // crest. Never search across the valley for a matching elevation.
        let mut previous = y0;
        while d.abs() <= REACH {
            let Some(yd) = at(d + 0.25 * dir) else { break };
            if (yd - previous) * dir >= 0.0 {
                break;
            }
            previous = yd;
            d += 0.25 * dir;
            if (yd - y) * dir <= 0.0 {
                break;
            }
        }
        let d = d.min(limit);
        let g = at(d).unwrap_or(y);
        ([o[0] + out[0] * d, g - SUNK, o[1] + out[1] * d], d)
    };
    // The wall the rock stands on: each station's column up the scarp,
    // eased back to the ground at the ends.
    let rows = (((highest - lowest) / ROW).ceil() as usize + 1).clamp(2, MAX_ROWS);
    let tread = (highest - lowest) / (rows - 1) as f32;
    let mut columns = Vec::with_capacity(n * rows);
    for (i, &(o, out, _, _)) in stations.iter().enumerate() {
        let [_, lo, _, hi] = ends[i];
        let mut limit = REACH;
        for j in 0..rows {
            let y = lowest + tread * j as f32;
            let on = y.clamp(lo, hi);
            let (eased, d) = cross(i, on, limit);
            limit = d;
            let d = wall(i, on);
            let stands = Vec3::new(o[0] + out[0] * d, y, o[1] + out[1] * d);
            let eased = Vec3::from(eased) + Vec3::Y * (y - on);
            columns.push(eased.lerp(stands, weight[i]));
        }
    }
    let sheet = |s: f32, y: f32| {
        let y = y - bend_at(s);
        let (i, t) = station(s);
        let v = ((y - lowest) / tread).clamp(0.0, (rows - 1) as f32);
        let j = (v as usize).min(rows - 2);
        let v = v - j as f32;
        let column = |i: usize| columns[i * rows + j].lerp(columns[i * rows + j + 1], v);
        let out = Vec2::from(stations[i].1).lerp(stations[i + 1].1.into(), t);
        blocks::Sheet {
            at: column(i).lerp(column(i + 1), t),
            out: Vec3::new(out.x, 0.0, out.y).normalize_or_zero(),
            hold: weight[i] + (weight[i + 1] - weight[i]) * t,
            bend: weight[i] + (weight[i + 1] - weight[i]) * t,
            rock: 0,
        }
    };
    let mut m = CliffMesh {
        layer: p.layer,
        bed: p.bed,
        ..CliffMesh::default()
    };
    let rest = blocks::build(&mut m, p, &rock, &sheet);
    let [sx, sz] = lattice.spacing;
    // How high the rock reaches by each station: its outline's highest place
    // nearer to that than to the next. A station that read none, or its foot,
    // would bring the hill down for as far to either side as that climbs back
    // to the rock.
    let mut crest = vec![f32::MIN; n];
    let apart = length / (n - 1) as f32;
    for edge in &rest.open {
        let [a, b] = edge.map(|v| {
            let v = v as usize;
            (m.uvs[v][0] / apart, m.positions[v][1])
        });
        let [a, b] = if a.0 <= b.0 { [a, b] } else { [b, a] };
        let from = (a.0 - 0.5).ceil().max(0.0) as usize;
        for (i, top) in crest.iter_mut().enumerate().skip(from) {
            let i = i as f32;
            if i - 0.5 > b.0 {
                break;
            }
            for at in [i - 0.5, i + 0.5] {
                let t = (at.clamp(a.0, b.0) - a.0) / (b.0 - a.0).max(1e-6);
                *top = top.max(a.1 + (b.1 - a.1) * t);
            }
        }
    }
    // The hill that has come down climbs along the strike as it does behind
    // the rock, or the ground would step where one block stands by a gap.
    // Behind what lies in another's rock it is that which holds it up.
    for ((top, e), st) in crest.iter_mut().zip(&ends).zip(&stations) {
        *top = top.max(if past(st.3) > 0.0 { e[3] } else { e[1] });
    }
    for i in 1..n {
        crest[i] = crest[i].min(crest[i - 1] + fall * apart);
    }
    for i in (0..n - 1).rev() {
        crest[i] = crest[i].min(crest[i + 1] + fall * apart);
    }

    // The ground: cut to the foot in front of the step, under the apron,
    // and filled to the top behind it. Where blocks have fallen from the
    // crest the hill has come down after them: it climbs back at 45 degrees
    // from the rock that is left. The step lies `back` behind the
    // traced line, so the lattice's ramp across it (a cell either way, on
    // a diagonal) stays behind the rock.
    let region = field.region;
    let (w, h) = (region.columns(), region.rows());
    let cell = sx.max(sz) as f32;
    // The lip leans into the hillside; on fine lattices its setback can
    // exceed the cell diagonal. Leave room for the deepest blocks as well.
    let setback = |e: &[f32; 4]| 1.5 * cell + deepest + 0.5 * (e[3] - e[1]) * lean;
    // Behind the step the ground lies level with the rock for a cell's
    // diagonal, or the lattice's ramp down the step would stand out over it as
    // a row of teeth. From there the hill has come down by as much as it stood
    // over the rock, a metre less for each metre back, and keeps its shape.
    let level = |e: &[f32; 4]| -setback(e) - 1.5 * cell;
    // What was filled to the top falls back to the hill as gently.
    let filled = |e: &[f32; 4], d: f32| e[3] - (e[2].min(-setback(e)) - d).max(0.0);
    // Where a ridge falls away behind, faster than that, it ends over so far.
    let fade = 2.0 * cell + 2.0 * p.bed;
    let fallen: Vec<f32> = (0..n)
        .map(|i| {
            let (o, out, _, _) = stations[i];
            let d = level(&ends[i]);
            let hill = natural(o[0] + out[0] * d, o[1] + out[1] * d).map_or(f32::MIN, |on| on.0);
            (hill.max(filled(&ends[i], d)) - crest[i]).max(0.0)
        })
        .collect();
    let reach_of = |e: &[f32; 4], fallen: f32| {
        let [df, lo, top, hi] = *e;
        let apron = p.talus * (hi - lo);
        let front = df.max(0.5 * (hi - lo) * lean + apron / repose) + cell;
        let behind = (top.min(-setback(e)) - fade).min(level(e) - fallen);
        (apron, front, behind)
    };
    let (mut min, mut max, mut margin) = ([f32::MAX; 2], [f32::MIN; 2], 0.0f32);
    for (i, st) in stations.iter().enumerate() {
        for k in 0..2 {
            min[k] = min[k].min(st.0[k]);
            max[k] = max[k].max(st.0[k]);
        }
        let (_, front, behind) = reach_of(&ends[i], fallen[i]);
        margin = margin.max(front).max(-behind);
    }
    // How high the hill's rock stands out of an apron that runs `run` metres,
    // `down` of the way to its toe, where the hill stood `over` it.
    let rib = |q: Vec2, down: f32, run: f32, over: f32| {
        let apart = RIBS * run;
        if over <= 0.0 || apart < RIB_ACROSS * cell || !(0.0..1.0).contains(&down) {
            return 0.0;
        }
        let at = q / apart;
        let stands = value(at.x, at.y, 0x51b) + 0.4 * value(2.7 * at.x, 2.7 * at.y, 0x51c);
        let within = smooth(0.0, 0.2, down) * (1.0 - smooth(0.75, 1.0, down));
        smooth(0.0, 0.45, stands) * within * (RIB_HIGH * apart).min(RIB_LEFT * over)
    };
    let mut ribs: BTreeMap<usize, f32> = BTreeMap::new();
    let mut near: Vec<(f32, f32)> = Vec::with_capacity(n);
    let first = lattice.position(region.index(0, 0));
    let span = |lo: f32, hi: f32, o: f64, s: f64, count: usize| {
        let a = ((f64::from(lo - margin) - o) / s).floor().max(0.0) as usize;
        let b = (((f64::from(hi + margin) - o) / s).ceil().max(0.0) as usize).min(count - 1);
        a..=b
    };
    for r in span(min[1], max[1], first[1], sz, h) {
        for c in span(min[0], max[0], first[0], sx, w) {
            let i = r * w + c;
            if owned[i] {
                continue;
            }
            let [x, z] = lattice.position(region.index(c, r));
            let q = Vec2::new(x as f32, z as f32);
            // What the scarp is here: that of the stretches between stations
            // nearest by, each by how little farther it is than the nearest,
            // over a cell at the rock and more the farther back. Were it the
            // nearest station's alone, the ground would step in a line running
            // straight back from the rock wherever one gives way to the next.
            near.clear();
            near.extend(stations.windows(2).map(|st| {
                let [a, b] = [st[0].0, st[1].0].map(Vec2::from);
                let run = b - a;
                let t = ((q - a).dot(run) / run.length_squared().max(1e-12)).clamp(0.0, 1.0);
                (q.distance(a + run * t), t)
            }));
            let first = (0..near.len()).min_by(|&a, &b| near[a].0.total_cmp(&near[b].0));
            let k = first.unwrap_or(0);
            let (away, t) = near[k];
            // Another rock's ground is its own to cut.
            if past(stations[k].3 + (stations[k + 1].3 - stations[k].3) * t) > cell {
                continue;
            }
            let blend = cell + WIDEN * away;
            // None past an end, whatever still stands farther in; and where a
            // face bends round, no more than an end about as near allows, or
            // the ground would step where one gives way to the other.
            let most = (near.iter().enumerate())
                .map(|(k, &(far, t))| {
                    let hold = weight[k] + (weight[k + 1] - weight[k]) * t;
                    2.0 * hold + (far - away) / blend
                })
                .fold(f32::MAX, f32::min);
            if most <= 0.0 {
                continue;
            }
            let (mut e, mut crest_at, mut fell, mut hold) = ([0.0f32; 4], 0.0f32, 0.0f32, 0.0f32);
            let mut sum = 0.0f32;
            for (k, &(far, t)) in near.iter().enumerate() {
                let share = (1.0 - (far - away) / blend).max(0.0);
                let share = share * share;
                if share == 0.0 {
                    continue;
                }
                for (k, share) in [(k, share * (1.0 - t)), (k + 1, share * t)] {
                    for (e, of) in e.iter_mut().zip(ends[k]) {
                        *e += share * of;
                    }
                    crest_at += share * crest[k];
                    fell += share * fallen[k];
                    hold += share * weight[k];
                    sum += share;
                }
            }
            let e = e.map(|e| e / sum);
            let (crest, fallen) = (crest_at / sum, fell / sum);
            let weight = (hold / sum).min(most);
            // How far out from the traced line, or behind it.
            let out = |i: usize| (q - Vec2::from(stations[i].0)).dot(stations[i].1.into());
            let d = away.copysign(out(k) * (1.0 - t) + out(k + 1) * t);
            let lo = e[1];
            let foot = 0.5 * (e[3] - lo) * lean;
            let (apron, front, behind) = reach_of(&e, fallen);
            let back = setback(&e);
            let now = field.data[i];
            if weight >= 0.5 && d > -back - 2.0 * cell && d <= 0. {
                walls[i] = walls[i].max(0.0);
            }
            let to = if d > -back && d <= front {
                // Scree from the foot to the apron's toe, thinning out.
                let run = (front - foot).max(1e-3);
                let share = 1.0 - smooth(0.55, 1.0, (d - foot) / run);
                aprons[i] = aprons[i].max(weight * share);
                let scree = lo + (apron - (d - foot).max(0.0) * repose).max(0.0);
                let down = (d - foot) * repose / apron.max(1e-3);
                let lift = weight * rib(q, down, apron / repose, now - scree);
                if lift > 0.0 {
                    ribs.insert(i, lift);
                }
                now.min(scree)
            } else if d <= -back && d >= behind {
                let past = (e[2].min(-back) - d).max(0.0) / fade;
                let hill = now + (filled(&e, d) - now).max(0.0) * (1.0 - past).max(0.0);
                if d > level(&e) {
                    hill.min(crest)
                } else {
                    hill - (fallen - (level(&e) - d)).max(0.0)
                }
            } else {
                continue;
            };
            field.data[i] = now + (to - now) * weight;
        }
    }
    for i in ridges(&ribs, [w, h], [sx as f32, sz as f32]) {
        field.data[i] += ribs[&i];
    }
    let ground = |x: f32, z: f32| {
        crate::ground::value(lattice, field, f64::from(x), f64::from(z)).map(|a| a.height)
    };
    blocks::cover(
        &mut m,
        p,
        &rest,
        &|s| {
            let (i, t) = station(s);
            let hold = weight[i] + (weight[i + 1] - weight[i]) * t;
            let run = 0.4 + hold * (setback(&ends[i]).max(setback(&ends[i + 1])) + 0.6 + deepest);
            [run, f32::MAX]
        },
        &|q, s| {
            // `value` reads on for a cell past the last sample.
            let last = lattice.position(region.index(w - 1, h - 1));
            let within = f64::from(q.x) <= last[0] && f64::from(q.z) <= last[1];
            if !within {
                return None;
            }
            let was = natural(q.x, q.z)?.0;
            let (i, t) = station(s);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let out = |i: usize| {
                let (o, out, _, _) = stations[i];
                (q.x - o[0]) * out[0] + (q.z - o[1]) * out[1]
            };
            let d = mix(out(i), out(i + 1));
            let flat = mix(level(&ends[i]), level(&ends[i + 1]));
            let down = if d > flat {
                was.min(mix(crest[i], crest[i + 1]))
            } else {
                was - (mix(fallen[i], fallen[i + 1]) - (flat - d)).max(0.0)
            };
            let hold = mix(weight[i], weight[i + 1]);
            Some([ground(q.x, q.z)?, was, was + (down - was) * hold])
        },
    );
    let mut facing = 0.0;
    for t in m.indices[..rest.wall].as_chunks::<3>().0 {
        let out = stations[station(m.uvs[t[0] as usize][0]).0].1;
        let n = face_normal(&m, t);
        facing += n[0] * out[0] + n[2] * out[1];
    }
    // Outward winding: flip where the face's middle faces into the rock.
    if facing < 0.0 {
        for t in m.indices.chunks_mut(3) {
            t.swap(1, 2);
        }
    }
    crease(&mut m, &rest, p.rock.wear);
    // The samples the face takes its material from have the rock's slope.
    let cell = lattice.spacing[0].min(lattice.spacing[1]) as f32;
    let steep = og_core::math::sin_cos(p.slope.to_radians()).1;
    // A sample has one slope. Where the sides of steps in the crest and the
    // level ground between them read the same one, the larger share has it.
    let mut shares: BTreeMap<usize, f32> = BTreeMap::new();
    let sides = sides(&m, rest.wall, steep);
    for (k, t) in m.indices.as_chunks::<3>().0.iter().enumerate() {
        let normal = face_normal(&m, t);
        let mut side = None;
        // Past the wall, all but the last two of each edge's run back to the
        // ground behind: rock where the crest drops to it, the ground's own
        // look where that lies level.
        if let Some(k) = k.checked_sub(rest.wall / 3) {
            if k % blocks::COVER >= blocks::COVER - 2 {
                continue;
            }
            // The joints in a side face every way; the whole strip tells.
            let (strip, drops) = (k / blocks::COVER, sides[k / blocks::COVER]);
            let strip = rest.wall + 3 * strip * blocks::COVER;
            let n = face_normal(&m, &m.indices[strip..strip + 3]).normalize_or_zero();
            let out = stations[station(m.uvs[t[0] as usize][0]).0].1;
            if !drops || (n.x * out[0] + n.z * out[1]).abs() < 0.5 {
                // Rock with a layer of its own reads none here.
                side = Some(if drops && p.layer.is_none() {
                    1.0
                } else {
                    -1.0
                });
            }
        } else if p.layer.is_some() || normal.normalize_or_zero().y >= steep {
            // What lies this level in the face is no cliff.
            continue;
        }
        let [at, facing] =
            [&m.positions, &m.normals].map(|of| t.map(|v| Vec3::from(of[v as usize])));
        let held = t.iter().all(|&v| {
            let (i, t) = station(m.uvs[v as usize][0]);
            weight[i] + (weight[i + 1] - weight[i]) * t >= 0.5
        }) && t.iter().all(|&v| past(m.uvs[v as usize][0]) <= cell);
        if !held {
            continue;
        }
        let longest = (0..3)
            .map(|k| [k, (k + 1) % 3])
            .map(|[a, b]| {
                // Where the shading turns, what is read lies further apart.
                at[a].distance(at[b]) + READ as f32 * cell * facing[a].distance(facing[b])
            })
            .fold(0.0, f32::max);
        let cuts = (2.0 * longest / cell).ceil().max(1.0) as usize;
        let share = normal.length() / ((cuts + 1) * (cuts + 2)) as f32;
        for u in 0..=cuts {
            for v in 0..=cuts - u {
                let on = Vec3::new(u as f32, v as f32, (cuts - u - v) as f32) / cuts as f32;
                let mix = |of: [Vec3; 3]| of[0] * on.x + of[1] * on.y + of[2] * on.z;
                let (q, n) = (mix(at), mix(facing).normalize_or_zero());
                // What has run into the ground behind shows nothing.
                if side.is_some() && ground(q.x, q.z).is_none_or(|g| g > q.y) {
                    continue;
                }
                for read in [0.0, READ] {
                    let c =
                        (f64::from(q.x) - first[0]) / lattice.spacing[0] + read * f64::from(n.x);
                    let r =
                        (f64::from(q.z) - first[1]) / lattice.spacing[1] + read * f64::from(n.z);
                    if c < 0.0 || r < 0.0 {
                        continue;
                    }
                    for (c, r) in [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .map(|(a, b)| (c as usize + a, r as usize + b))
                    {
                        if c >= w || r >= h || owned[r * w + c] {
                            continue;
                        }
                        match side {
                            None => walls[r * w + c] = 90.0 - p.batter,
                            Some(side) => *shares.entry(r * w + c).or_default() += side * share,
                        }
                    }
                }
            }
        }
    }
    for (i, share) in shares {
        // Ground no face has cut shows itself.
        let [x, z] = lattice.position(region.index(i % w, i / w));
        let cut = natural(x as f32, z as f32).is_some_and(|was| field.data[i] < was.0 - 0.1);
        if cut && share > 0.0 {
            walls[i] = 90.0 - p.batter;
        }
    }
    // What the rock is drawn by is its height in the pile, across faults too.
    for [s, y] in &mut m.uvs {
        *y += arm.sunk(*s);
    }
    let beds = Beds::new(p, pile[0], pile[1]);
    let of = |s: f32, y: f32| beds.at(y + bend_at(s) + arm.sunk(s));
    Some(turfed(m, rest.wall, &sides, of))
}

/// The most metres a step in what covers a crest stands and is still a bank of
/// the hill's earth: past it, it is a side of the rock.
const BANK: f32 = 1.0;

/// Which strips that run back from a crest (past the `wall`, in indices) are
/// sides of the rock: those that stand steeper than a cliff does (`steep`, a
/// normal's height) and, with those they join, higher than a [`BANK`].
fn sides(m: &CliffMesh, wall: usize, steep: f32) -> Vec<bool> {
    // Vertices part where the shading turns: a place is where it lies.
    let place = |v: u32| m.positions[v as usize].map(f32::to_bits);
    // Where each such strip's edge on the crest ends: the corner its first two
    // triangles begin at, and the one the second lacks.
    let edges: Vec<Option<[[u32; 3]; 2]>> = (m.indices[wall..].chunks(3 * blocks::COVER))
        .map(|s| {
            let drops = face_normal(m, &s[..3]).normalize_or_zero().y < steep;
            let next = [s[3], s[4], s[5]].map(place);
            let own = s[1..3]
                .iter()
                .map(|&v| place(v))
                .find(|v| !next.contains(v));
            own.filter(|_| drops).map(|own| [place(s[0]), own])
        })
        .collect();
    // The strips at each place of the crest.
    let mut at: BTreeMap<[u32; 3], Vec<usize>> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        for v in e.iter().flatten() {
            at.entry(*v).or_default().push(k);
        }
    }
    let mut side = vec![false; edges.len()];
    let mut seen = vec![false; edges.len()];
    for k in 0..edges.len() {
        if seen[k] || edges[k].is_none() {
            continue;
        }
        seen[k] = true;
        let (mut run, mut next) = (vec![k], 0);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        while let Some(&k) = run.get(next) {
            next += 1;
            for v in edges[k].iter().flatten() {
                let y = f32::from_bits(v[1]);
                (low, high) = (low.min(y), high.max(y));
                for &other in &at[v] {
                    if !std::mem::replace(&mut seen[other], true) {
                        run.push(other);
                    }
                }
            }
        }
        for k in run {
            side[k] = high - low > BANK;
        }
    }
    side
}

/// The face `m` as its rock and the ground laid over the step behind it: past
/// its `wall` (indices), each strip that runs back to the hill but the `sides`.
/// Those are rock of the same beds: the one `bed` says a height along the
/// strike is of.
fn turfed(
    mut m: CliffMesh,
    wall: usize,
    sides: &[bool],
    bed: impl Fn(f32, f32) -> i32,
) -> Vec<CliffMesh> {
    let (mut rock, mut turf) = (m.indices[..wall].to_vec(), Vec::new());
    for (strip, &side) in m.indices[wall..].chunks(3 * blocks::COVER).zip(sides) {
        if side { &mut rock } else { &mut turf }.extend(strip);
    }
    for &v in &rock[wall..] {
        let v = v as usize;
        m.beds[v] = bed(m.uvs[v][0], m.positions[v][1]);
    }
    let of = |indices: Vec<u32>, ground: bool| {
        let mut to = vec![u32::MAX; m.positions.len()];
        let mut out = CliffMesh {
            layer: m.layer,
            bed: m.bed,
            ground,
            ..CliffMesh::default()
        };
        for v in indices {
            let at = &mut to[v as usize];
            if *at == u32::MAX {
                *at = out.positions.len() as u32;
                let v = v as usize;
                out.positions.push(m.positions[v]);
                out.normals.push(m.normals[v]);
                out.uvs.push(m.uvs[v]);
                out.beds.push(m.beds[v]);
            }
            out.indices.push(*at);
        }
        out
    };
    let mut out = vec![of(rock, false)];
    if !turf.is_empty() {
        out.push(of(turf, true));
    }
    out
}

fn face_normal(m: &CliffMesh, t: &[u32]) -> og_core::glam::Vec3 {
    let [a, b, c] = [t[0], t[1], t[2]].map(|i| og_core::glam::Vec3::from(m.positions[i as usize]));
    (b - a).cross(c - a)
}

fn normals(m: &mut CliffMesh) {
    let mut normals = vec![[0.0f32; 3]; m.positions.len()];
    for t in m.indices.chunks(3) {
        let nn = face_normal(m, t);
        for &i in t {
            for j in 0..3 {
                normals[i as usize][j] += nn[j];
            }
        }
    }
    m.normals = normals
        .into_iter()
        .map(|v| {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            [v[0] / l, v[1] / l, v[2] / l]
        })
        .collect();
}

/// Metres over which a fall's wall turns from its channel to its banks.
const TURN: f32 = 1.15;

/// The eroded headwall behind a waterfall, of the rock `of` a cliff, bed for
/// bed. The wings follow the banks downstream; the centre retreats under the
/// jet. A resistant spur runs back across the lip into the channel. It parts a
/// wide, shallow river; a narrow, deep one runs over it in one sheet. Leaves
/// and swells are shallower in a low one than in a cliff. `beside` says that the
/// ground is a cliffs stage's, which stands its own rock beside a high fall.
#[allow(clippy::too_many_arguments)]
pub fn headwall(
    a: &crate::terrain::RiverPoint,
    b: &crate::terrain::RiverPoint,
    layer: u32,
    of: &Cliffs,
    beside: bool,
    seed: u32,
    cell: f32,
    ground: impl Fn(og_core::glam::Vec2) -> f32,
) -> (CliffMesh, Vec<Vec3>) {
    let delta = Vec2::new(b.x - a.x, b.z - a.z);
    let flow = delta.normalize_or(Vec2::X);
    let along = Vec2::new(flow.y, -flow.x);
    let half = a.width * 0.5;
    let core = half + WATER_CLEAR + 0.8;
    // A step in a cascade exposes a short rib, not a cliff across both
    // banks. Its wings cut the ground as well as drawing rock: keep them
    // within two drops of the waterline, with room for the turn at the lip.
    let drop = a.level - b.level;
    // Beside one as high as a cliff the terrain's own stand up to the water:
    // its wings wrap the strip of ground those leave, and end among them.
    let beside = beside && drop >= of.height;
    let wings = if beside {
        2.
    } else {
        (a.bank() + drop).clamp(0., 11.)
    };
    let reach = (core + wings).min(half + (2. * drop).max(TURN));
    let run = delta.length().min(3.);
    let base = b.level - b.depth - 0.3;
    let salt = mix64(u64::from(seed));
    let spur = half * (unit24_of64(salt) - 0.5) * 0.65;
    // Deep water, a large flow for its width, overtops the spur and wears it.
    let parts = 0.3 + 0.7 * smooth(5., 9., a.width / a.depth.max(0.05));
    // The cliffs' own rock, its beds where theirs lie. A low fall leaves none of
    // it standing far out; the jet of a high one clears it.
    let high = smooth(4., 12., drop);
    let less = |all: f32, low: f32| low + (all - low) * high;
    let p = Cliffs {
        relief: less(of.relief, of.relief.min(0.52)),
        step: 0.07,
        layer: Some(layer),
        rock: Rock {
            etch: less(1., 0.57) * of.rock.etch,
            swell: less(1., 0.57) * of.rock.swell,
            ..of.rock
        },
        ..*of
    };
    let columns = ((2. * reach / p.step).ceil() as usize)
        .clamp(32, MAX_STATIONS)
        .next_multiple_of(2);
    // Two scours under the divided flow. Their depth is limited by the
    // plunge and channel width, so a small step cannot hollow out its banks.
    let scour = (a.level - b.level).max(0.).min(half * 3.) * 0.16;
    let station = |i: usize| 2. * reach * (i as f32 / columns as f32) - reach;
    // Trace a single contour across the channel and both banks. The
    // downstream toe can stand well past the pool on a winding scarp.
    let mut profile = Vec::with_capacity(columns + 1);
    for i in 0..=columns {
        let x = station(i);
        // Past that strip they have cut the ground from behind their rock.
        let strip = if beside {
            half + (WATER_CLEAR - 2. * cell).max(0.)
        } else {
            f32::INFINITY
        };
        let origin = Vec2::new(a.x, a.z) + along * x.clamp(-strip, strip);
        let mut back = -run.max(1.);
        let mut far = run + WATER_CLEAR + a.bank().min(4.) + (x.abs() - core).max(0.) * 0.6;
        let high = ground(origin + flow * back);
        // Beyond the channel the entire scarp may stand above pool level.
        let mid =
            0.5 * (a.level + b.level) + smooth(half, core, x.abs()) * (high - a.level).max(0.);
        // Stop at the first descent, not a second ridge across the ravine.
        let mut low = high;
        let mut d = back;
        while d < far {
            d = (d + 0.25).min(far);
            let h = ground(origin + flow * d);
            if h < low {
                low = h;
                if low < mid - 0.6 {
                    far = d;
                    break;
                }
            }
        }
        let overlap = (high - mid).min(mid - low);
        let edge = 1. - smooth(0., 1.8, reach - x.abs()) * smooth(0., 0.6, overlap);
        if overlap > 0. {
            for _ in 0..10 {
                let d = 0.5 * (back + far);
                if ground(origin + flow * d) > mid {
                    back = d;
                } else {
                    far = d;
                }
            }
        }
        profile.push([back, high, low, edge]);
    }
    // Round short re-entrants across a joint's width. Averaging alone
    // buries the face at a projecting bank, so retain its outer envelope.
    let radius = (2. * TURN * columns as f32 / (2. * reach)).ceil() as usize;
    let mut rounded: Vec<[f32; 8]> = Vec::with_capacity(columns + 1);
    for i in 0..=columns {
        let mut mean = [0.; 4];
        let mut weight = 0.;
        let mut outer = -run.max(1.);
        let mut rubble = f32::MIN;
        // Each bank is rounded on its own side of the channel.
        let (first, last) = if i < columns / 2 {
            (0, columns / 2)
        } else {
            (columns / 2, columns)
        };
        let start = i.saturating_sub(radius).max(first);
        let end = (i + radius).min(last);
        for (j, &sample) in profile.iter().enumerate().take(end + 1).skip(start) {
            let t = i.abs_diff(j) as f32 / radius as f32;
            let w = 1. - smooth(0., 1., t);
            for (sum, v) in mean.iter_mut().zip(sample) {
                *sum += w * v;
            }
            weight += w;
            outer = outer.max(sample[0] - t * t * TURN);
            rubble = rubble.max(sample[2]);
        }
        let [back, high, low, edge] = mean.map(|v| v / weight);
        // The envelope must clear the unsmoothed terrain at convex bends.
        let shoulder = (0.5 * (back + outer)).max(profile[i][0] - 0.08) + 0.44;
        let flank = shoulder * (1. - edge) - edge * run.max(1.);
        rounded.push([high, low, edge, rubble, flank, 0., 0., 1.]);
    }
    // The wall in plan: across the channel, round the turn, along the bank.
    // Its strike and the way its rock stands out both follow that line, or
    // the return beside the water would be one blank side of the relief.
    // It starts a column out, so none in the channel reads a bank.
    let pitch = 2. * reach / columns as f32;
    let turn = |x: f32| smooth(half + pitch, half + TURN, x.abs());
    let rim = |x: f32| smooth(0.72 * half, 1.18 * half, x.abs());
    let spill = |x: f32| run * (0.03 + 0.73 * rim(x));
    let line: Vec<f32> = (0..=columns)
        .map(|i| {
            let from = spill(station(i));
            from + turn(station(i)) * (rounded[i][4] - from)
        })
        .collect();
    let wide = (0.6 * (p.relief + TURN) / pitch).ceil() as usize;
    for (i, v) in rounded.iter_mut().enumerate() {
        // Across the channel the rock faces down it, wherever the banks stand.
        let (before, after) = (i.saturating_sub(wide), (i + wide).min(columns));
        let slope = (line[after] - line[before]) / ((after - before) as f32 * pitch);
        let out = Vec2::new(-slope * smooth(0., 0.2, turn(station(i))), 1.).normalize();
        [v[6], v[7]] = out.to_array();
    }
    // Measured from the middle of the channel, so neither bank moves the
    // other's beds.
    let turned = |i: usize, from: usize| {
        let bank = smooth(0., 0.2, turn(station(i)));
        Vec2::new(pitch, bank * (line[i] - line[from])).length()
    };
    for i in columns / 2 + 1..=columns {
        rounded[i][5] = rounded[i - 1][5] + turned(i, i - 1);
    }
    for i in (0..columns / 2).rev() {
        rounded[i][5] = rounded[i + 1][5] - turned(i, i + 1);
    }
    let locate = |s: f32| {
        let i = rounded.partition_point(|v| v[5] <= s).clamp(1, columns) - 1;
        let (a, b) = (rounded[i], rounded[i + 1]);
        let t = ((s - a[5]) / (b[5] - a[5]).max(1e-6)).clamp(0., 1.);
        let v: [f32; 8] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        (2. * reach * (i as f32 + t) / columns as f32 - reach, v)
    };
    // The rock is parted by heights in the pile, as a cliff's is.
    let bend = |s: f32| {
        let (x, v) = locate(s);
        let from = spill(x);
        let on = Vec2::new(a.x, a.z) + along * x + flow * (from + turn(x) * (v[4] - from));
        p.strata.bend(f64::from(on.x), f64::from(on.y)) as f32
    };
    // The foot and the top of the rock.
    let ends = |x: f32, v: &[f32; 8]| {
        let [high, low, edge, ..] = *v;
        // The upstream section sets the crest. Only blend in the scarp
        // beyond the waterline, even when a high bank stands beside it.
        let bank = turn(x);
        let rib = parts * (1. - smooth(0.12, 0.46, (x - spur).abs() / half));
        let lip = a.level
            + a.depth
                * (-0.97 + 1.08 * rib + 0.84 * rim(x) + 0.13 * value((x + core) * 2., 0., salt));
        // Hard caps leave shelves across the approach rather than one
        // inclined plane from the stream bed to the rim.
        let cap = 0.62 * bank + 0.38 * smooth(0.35, 0.57, bank);
        let top = lip + cap * (high - lip - 0.2 - edge);
        let foot = base + bank * (low.min(top - 0.2) - 1.65 - base);
        (foot.min(top - 0.1), top)
    };
    let sheet = |s: f32, y: f32| {
        let y = y - bend(s);
        let (x, v) = locate(s);
        let (foot, top) = ends(x, &v);
        let [_, _, edge, _, flank, _, side, out] = v;
        let bank = turn(x);
        // The water wears its sill to one line, whatever blocks it is of.
        let y = if x.abs() < half { y.min(top) } else { y };
        let t = ((y - foot) / (top - foot)).clamp(0., 1.);
        let below = (top - y).max(0.);
        let channel = (x - spur + 0.09 * value(x * 1.4, below * 0.65, salt ^ 71)) / half.max(0.01);
        let thalweg = if channel < 0. { -0.51 } else { 0.43 };
        let chute = 1. - smooth(0.05, 0.43, (channel - thalweg).abs());
        let splash = 1. - smooth(0., b.depth.max(0.35), (y - b.level).abs());
        let erosion = smooth(0., 0.38, below) * (1. - bank);
        let cut = scour * erosion * (0.57 * chute + splash * (0.46 + 0.55 * chute));
        let sill = spill(x) + (1. - t) * run * (0.54 - 0.25 * rim(x)) - cut;
        // The jet leaves the lip level. A high wall leans out under it, no
        // nearer than half way, by enough that the ground's own step, a cell
        // long, and the deepest of its blocks stay behind it.
        let jet = delta.length() * (below / drop.max(1e-3)).min(1.).sqrt();
        let lean = cell + blocks::DEEPEST * p.relief + 0.3 * (1. - t) * run - 0.4 * cut;
        let sill = sill + high * (spill(x) + lean.min(0.45 * jet) - sill);
        let wing = flank + (1. - edge) * (1. - t) * run * 0.25;
        let origin = Vec2::new(a.x, a.z) + along * x + flow * (sill + bank * (wing - sill));
        let out = along * side + flow * out;
        // The water has worn its own channel; beside it no rock may stand
        // in its way.
        let worn = 0.3 + 0.25 * rim(x) - 0.12 * erosion * chute;
        // As far out again as half of what is left to the jet.
        let room = 0.5 * (jet - sill).max(0.) / (1.6 * p.relief).max(1e-3);
        let worn = worn * (of.relief.min(0.52) / p.relief.max(1e-3)) * (1. - high)
            + high * room.clamp(0.1, 1.);
        let clear = (x.abs() - half).max(0.) / (1.6 * p.relief * side.abs()).max(1e-3);
        let hold = worn + bank * (1. - edge - worn);
        // So a bank's blocks step back from the channel's line by what they
        // would have stood past it.
        let into = if bank > 0. {
            1.6 * p.relief * (hold - clear).max(0.)
        } else {
            0.
        };
        let origin = origin - out * into;
        blocks::Sheet {
            at: Vec3::new(origin.x, y, origin.y),
            out: Vec3::new(out.x, 0., out.y),
            // No joint crosses from a bank into the channel, and none carries
            // the sill's line along with it: the water has that where it is.
            bend: ((s.abs() - half).abs() / (0.65 * p.joint)).min(1.)
                * if x.abs() < half {
                    smooth(0.02, 0.6, below)
                } else {
                    1.
                },
            hold,
            rock: u8::from(s.abs() > half),
        }
    };
    // One fault's side for all of it: it is short.
    let sunk = p
        .strata
        .sunk(p.strata.block(f64::from(a.x), f64::from(a.z)));
    // The channel's own rock, then each bank's, counted away from the water.
    let arm = |from: f32, to: f32, salt: u64| blocks::Arm {
        from,
        to,
        salt,
        faults: vec![(f32::MIN, sunk)],
    };
    let floor = (0..=columns)
        .map(|i| ends(station(i), &rounded[i]).0)
        .fold(f32::MAX, f32::min);
    let crown = profile.iter().map(|v| v[1]).fold(a.level + 1., f32::max);
    let [low, rise] = (0..=columns)
        .map(|i| bend(rounded[i][5]))
        .fold([f32::MAX, f32::MIN], |[low, rise], y| {
            [low.min(y), rise.max(y)]
        });
    // The channel is hollow: a longer block would stand across it, before
    // the water.
    let worn = Cliffs {
        joint: p.joint.min(TURN),
        ..p
    };
    // Well under the sill nothing bends, and its blocks are as long as theirs.
    let under = if high > 0. {
        a.level - 2. - a.depth
    } else {
        base
    };
    let channel = |p: &Cliffs, from: f32, to: f32| {
        let blocks = blocks::part(p, salt, &[arm(-half, half, 0)], [from + low, to + rise]);
        blocks.into_iter().filter_map(move |b| {
            let up = bend(b.middle()[0]);
            b.within(from + up, to + up)
        })
    };
    let mut rock: Vec<_> = channel(&worn, under, a.level + 0.5).collect();
    if under > base {
        rock.extend(channel(&p, base, under));
    }
    rock.extend(blocks::part(
        &p,
        salt,
        &[
            arm(half, rounded[columns][5], 1),
            arm(-half, rounded[0][5], 2),
        ],
        [
            floor.max(a.level - 512.) + low,
            crown.min(a.level + 512.) + rise,
        ],
    ));
    // The sill bends within a block's length: the blocks it cuts are sliced
    // finely enough to follow it, or one level top would dam a whole chute.
    let fine = 0.08 * half;
    let sill = |s: f32| {
        let (x, v) = locate(s);
        ends(x, &v).1 + bend(s)
    };
    let mut standing = Vec::with_capacity(rock.len());
    for b in rock {
        let [s, y] = b.middle();
        let (x, v) = locate(s);
        let (foot, top) = ends(x, &v);
        if x.abs() < half {
            let [low, high] = b
                .across(fine)
                .map(&sill)
                .fold([f32::MAX, f32::MIN], |[low, high], y| {
                    [low.min(y), high.max(y)]
                });
            let Some(b) = b.within(foot + bend(s), high) else {
                continue;
            };
            if b.top() <= low {
                standing.push(b);
                continue;
            }
            standing.extend(b.slices(fine).filter_map(|b| {
                let high = b.across(fine).map(&sill).fold(f32::MIN, f32::max);
                b.within(foot + bend(s), high)
            }));
            continue;
        }
        // Rubble keeps the weather off a wall's toe: no bed there lies
        // hollowed out behind the rock it carries.
        let y = y - bend(s);
        if y < top && y > foot - 0.5 {
            standing.push(if y < v[3] + 0.9 {
                b.carried(0.7 * p.relief)
            } else {
                b
            });
        }
    }
    let mut rock = standing;
    // The channel's rock lies under the water, cut to its sill, and holds up
    // the first of each bank's.
    blocks::settle(&p, &mut rock, |b| b.middle()[0].abs() < half + p.joint);
    let mut m = CliffMesh {
        layer: p.layer,
        bed: p.bed,
        ..Default::default()
    };
    let rest = blocks::build(&mut m, &p, &rock, &sheet);
    blocks::cover(
        &mut m,
        &p,
        &rest,
        &|s| {
            // So short a way back clears the rock set back below the crest
            // only where it stays shallow.
            let run = if s.abs() < half { 0.5 } else { 1.6 };
            [run, 0.4 * run]
        },
        &|q, _| {
            // The bed over the lip is the water's.
            let q = Vec2::new(q.x, q.z);
            let bank = (q - Vec2::new(a.x, a.z)).dot(along).abs() > core;
            Some([if bank { ground(q) } else { f32::MIN }; 3])
        },
    );
    // The rock of the banks, and no lower than the ground at its foot.
    let mut under = Vec::new();
    for t in m.indices[..rest.wall].as_chunks::<3>().0 {
        let at = t.map(|v| Vec3::from(m.positions[v as usize]));
        let s = t.map(|v| m.uvs[v as usize][0]);
        if s.iter().any(|s| s.abs() < half) {
            continue;
        }
        let low = locate(s[0]).1[1];
        let longest = (0..3)
            .map(|k| at[k].distance(at[(k + 1) % 3]))
            .fold(0.0, f32::max);
        let cuts = (2.0 * longest / cell).ceil().max(1.0) as usize;
        for u in 0..=cuts {
            for v in 0..=cuts - u {
                let share = Vec3::new(u as f32, v as f32, (cuts - u - v) as f32) / cuts as f32;
                let q = at[0] * share.x + at[1] * share.y + at[2] * share.z;
                under.push(q.with_y(q.y.max(low)));
            }
        }
    }
    for uv in &mut m.uvs {
        uv[1] -= bend(uv[0]);
    }
    // `along` runs to the right of the flow, so the strike does too.
    crease(&mut m, &rest, p.rock.wear);
    (m, under)
}

/// Splits the shading where the rock broke, and only there: by the planes
/// the wall's vertices stood on. What has worn since bends a face without
/// parting it, however few triangles it has; an arris worn round shades as one.
fn crease(m: &mut CliffMesh, rest: &blocks::Rest, wear: f32) {
    use og_core::math::crease::{crease_cos, crease_groups};
    let tris = m.indices.as_chunks::<3>().0;
    let faces: Vec<_> = (tris.iter())
        .map(|t| {
            let [a, b, c] = t.map(|v| rest.whole.get(v as usize).copied());
            let broke = a.zip(b).zip(c).map(|((a, b), c)| (b - a).cross(c - a));
            broke.unwrap_or_else(|| face_normal(m, t)).as_dvec3()
        })
        .collect();
    let mut groups = crease_groups(
        tris,
        &faces,
        &vec![[0; 3]; tris.len()],
        m.positions.len(),
        // A fresh break shows a turn that weathering has dulled.
        crease_cos((0.35 + 2.5 * f64::from(wear)).min(0.6)),
    );
    let mut first = BTreeMap::new();
    for (group, &v) in groups.iter_mut().flatten().zip(&m.indices) {
        if rest.round.get(v as usize) == Some(&true) {
            *group = *first.entry(v).or_insert(*group);
        }
    }
    // Those that joined another leave no vertex behind.
    let most = groups.iter().flatten().max().map_or(0, |&g| g as usize + 1);
    let mut kept = vec![0u32; most];
    groups.iter().flatten().for_each(|&g| kept[g as usize] = 1);
    let mut count = 0;
    for k in &mut kept {
        count += std::mem::replace(k, count);
    }
    for group in groups.iter_mut().flatten() {
        *group = kept[*group as usize];
    }
    let count = count as usize;
    let mut positions = vec![[0.; 3]; count];
    let mut uvs = vec![[0.; 2]; count];
    let mut beds = vec![0; count];
    for (group, &source) in groups.iter().flatten().zip(&m.indices) {
        positions[*group as usize] = m.positions[source as usize];
        uvs[*group as usize] = m.uvs[source as usize];
        beds[*group as usize] = m.beds[source as usize];
    }
    m.positions = positions;
    m.uvs = uvs;
    m.beds = beds;
    m.indices = groups.into_iter().flatten().collect();
    normals(m);
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in [-1, 1].
fn value(x: f32, y: f32, salt: u64) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let l = |i: f32, j: f32| {
        unit24_of64(mix64(
            ((i as i64 as u64) << 32 ^ (j as i64 as u64 & 0xffff_ffff)) ^ salt,
        )) * 2.0
            - 1.0
    };
    let a = l(x0, y0) + (l(x0 + 1.0, y0) - l(x0, y0)) * sx;
    let b = l(x0, y0 + 1.0) + (l(x0 + 1.0, y0 + 1.0) - l(x0, y0 + 1.0)) * sx;
    a + (b - a) * sy
}
