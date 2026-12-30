//! Corridors: roads, paths, streets and channels as one thing, a line of
//! arc-length stations ([`crate::spline::Line`]) and a cross-section of
//! named parts ([`Section`]).
//!
//! A corridor's exact surface is its own: the parts are swept along the
//! line into one closed mesh (the cook's, with its trimesh collider), its
//! sides hanging below the ground as skirts, so the 2 m lattice never has
//! to hold a kerb, a deck's edge or a verge. The ground is only graded to
//! lie under it ([`conform`]): under the whole section it is set to the
//! section's underside less a clearance (or, for a channel no mesh covers,
//! to each part's top), and beside it banks are cut down into ground that
//! stands above the line and filled up from ground below it, rounded into
//! the section and into the ground with C¹ fillets at the toe and the
//! crest. Each part with a layer paints its band into the paint overlay.
//!
//! Lines are laid one after another by the [`Grader`]: a later line's
//! banks give way to an earlier line's section, and where two sections
//! overlap at a junction they meet halfway.

use crate::ground::{At, Ground};
use crate::pavement::{Pavement, Road, between};
use crate::region::{Field, Lattice};
use crate::spline::{Line, Profile, inside, smooth};
use crate::surface::{Spread, Surface};
use crate::vary::{self, Lies, Shape, Vary};
use og_core::glam::Vec3;
use og_render_data::terrain::MAX_TERRAIN_LAYERS;
use og_timeline::{Path as Curve, PathDesc, PathKind};

/// The most parts a section has.
pub const PARTS: usize = 8;

/// Where along a corridor a part is laid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum On {
    /// The whole corridor, a bridge's deck included.
    #[default]
    All,
    /// Off its bridges.
    Ground,
    /// On its bridges only (a parapet, a deck's boards).
    Bridge,
}

/// Beside what ground a part is laid. Elsewhere it is filled in: its tops run
/// straight from the part inside it to the one outside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beside {
    #[default]
    Any,
    /// Where the hill beside stands over the road (a ditch at its foot).
    Cut,
    /// Where the ground beside falls away (a bank along the drop).
    Fill,
}

/// How the ground lies under a section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Under {
    /// Level across the whole section, `clearance` under its lowest top:
    /// the corridor's mesh covers it (a road, a street, a path).
    #[default]
    Level,
    /// Each part's top less `clearance`: the ground is the corridor's
    /// surface (a channel, a ditch).
    Shaped,
}

/// One band of a section, either side of the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// What dressing names it by (`deck`, `shoulder`, `kerb`, `verge`,
    /// `parapet`, `bed`, `bank`).
    pub name: String,
    /// Metres it reaches outward from the part inside it (from the line,
    /// for the first).
    pub width: f32,
    /// Metres above the line its top stands at its inner and outer edge.
    pub top: [f32; 2],
    /// The terrain layer it paints over its band, if any.
    pub layer: Option<u32>,
    pub on: On,
    pub beside: Beside,
}

/// A corridor's cross-section: its parts outward from the line (mirrored
/// either side) and how the ground is graded under and beside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub parts: Vec<Part>,
    /// Metres the ground lies under the section.
    pub clearance: f32,
    pub under: Under,
    /// The cut bank's rise per metre where the ground stands above the
    /// section (1 is 45°, 0.5 is 2:1).
    pub cut: f32,
    /// The fill bank's fall per metre where the ground lies below it.
    pub fill: f32,
    /// The widest a bank reaches past the section in metres; past it the
    /// ground is left, a bank that has not met it fading over `round`.
    pub reach: f32,
    /// Metres the bank's crest and toe are rounded over.
    pub round: f32,
    /// It may lower the ground (cut).
    pub lower: bool,
    /// It may raise the ground (fill, embankments).
    pub raise: bool,
}

impl Section {
    pub fn check(&self) -> Result<(), String> {
        if self.parts.is_empty() || self.parts.len() > PARTS {
            return Err(format!("a corridor section needs 1 to {PARTS} parts"));
        }
        if self.half() <= 0.0 {
            return Err("a corridor section needs a part laid on the ground".into());
        }
        for (k, p) in self.parts.iter().enumerate() {
            if !(p.width.is_finite() && p.width > 0.0 && p.width <= 1e4) {
                return Err(format!(
                    "a corridor section's parts[{k}].width must be above 0, got {}",
                    p.width
                ));
            }
            if p.top.iter().any(|v| !v.is_finite() || v.abs() > 1e4) {
                return Err(format!(
                    "a corridor section's parts[{k}].top must be finite"
                ));
            }
            if p.layer.is_some_and(|l| l >= MAX_TERRAIN_LAYERS as u32) {
                return Err(format!(
                    "a corridor section's parts[{k}].layer must be below {MAX_TERRAIN_LAYERS}"
                ));
            }
        }
        for (key, v, lo) in [
            ("clearance", self.clearance, 0.0),
            ("cutSlope", self.cut, 1e-3),
            ("fillSlope", self.fill, 1e-3),
            ("reach", self.reach, 0.0),
            ("round", self.round, 0.0),
        ] {
            if !(v.is_finite() && v >= lo && v <= 1e5) {
                return Err(format!(
                    "a corridor section's {key} must be {lo} to 100000, got {v}"
                ));
            }
        }
        Ok(())
    }

    /// The parts laid on the ground (off bridges), outward, each with the
    /// metres from the line to its inner and outer edge.
    pub fn graded(&self) -> impl Iterator<Item = (&Part, [f64; 2])> {
        self.laid(false)
    }

    /// The parts laid off bridges (`bridge` false) or on them, outward,
    /// each with the metres from the line to its inner and outer edge.
    pub fn laid(&self, bridge: bool) -> impl Iterator<Item = (&Part, [f64; 2])> {
        let skip = if bridge { On::Ground } else { On::Bridge };
        let mut from = 0.0;
        self.parts
            .iter()
            .filter(move |p| p.on != skip)
            .map(move |p| {
                let to = from + f64::from(p.width);
                let band = [from, to];
                from = to;
                (p, band)
            })
    }

    /// Metres either side of the line the section covers on the ground.
    pub fn half(&self) -> f64 {
        self.graded().last().map_or(0.0, |(_, b)| b[1])
    }

    /// Metres either side of the line its first part covers: the bed a
    /// junction's other line meets halfway, the rest ramping toward it.
    pub fn inner(&self) -> f64 {
        self.graded().next().map_or(0.0, |(_, b)| b[1])
    }

    /// Whether a part is laid only beside some ground.
    pub(crate) fn sided(&self) -> bool {
        self.graded().any(|(p, _)| p.beside != Beside::Any)
    }

    /// The lower crest beside its `k`th part on the ground, when the part
    /// lies under both parts beside it: a wheel rut.
    pub(crate) fn rim(&self, k: usize) -> Option<f64> {
        if self.graded().nth(k)?.0.beside != Beside::Any {
            return None;
        }
        let top = |k: usize| self.graded().nth(k).map(|(p, _)| p.top.map(f64::from));
        let [a, b] = top(k)?;
        let rim = top(k.checked_sub(1)?)?[1].min(top(k + 1)?[0]);
        (a.max(b) < rim).then_some(rim)
    }

    /// Metres from the line to where its wheels stop: its last rut's outer
    /// edge, or its first part's without one.
    pub(crate) fn worn(&self) -> f64 {
        (self.graded().enumerate())
            .filter(|&(k, _)| k == 0 || self.rim(k).is_some())
            .last()
            .map_or(0.0, |(_, (_, b))| b[1])
    }

    /// The bands its parts paint, outward: the metres from the line each
    /// reaches and its layer.
    pub fn bands(&self) -> Vec<(f32, Option<u32>)> {
        self.graded().map(|(p, b)| (b[1] as f32, p.layer)).collect()
    }

    /// The ground's height under it `d` metres from a line at `target`.
    pub fn bed(&self, target: f64, d: f64) -> f64 {
        let clearance = f64::from(self.clearance);
        match self.under {
            Under::Level => {
                let low = self
                    .graded()
                    .flat_map(|(p, _)| p.top)
                    .fold(f32::MAX, f32::min);
                target + f64::from(low) - clearance
            }
            Under::Shaped => target + self.top(d) - clearance,
        }
    }

    /// Its top `d` metres from the line, over the line; past its edge, the
    /// edge's.
    pub fn top(&self, d: f64) -> f64 {
        let mut top = 0.0;
        for (p, [a, b]) in self.graded() {
            let t = ((d - a) / (b - a).max(1e-9)).clamp(0.0, 1.0);
            top = f64::from(p.top[0]) + f64::from(p.top[1] - p.top[0]) * t;
            if d <= b {
                break;
            }
        }
        top
    }

    /// The height the banks start from at the section's edge.
    pub fn base(&self, target: f64) -> f64 {
        self.bed(target, self.half())
    }

    /// A bank's rise `out` metres past the section at gradient `g`, its
    /// toe rounded over `round` metres (a parabola meeting the section and
    /// the bank's straight face with their own slopes: C1).
    pub fn cone(&self, out: f64, g: f64) -> f64 {
        let r = f64::from(self.round);
        let out = out.max(0.0);
        if out < r {
            g * out * out / (2.0 * r)
        } else {
            g * (out - r * 0.5)
        }
    }

    /// The ground `g` past the section, cut down to the cut banks' `hi`
    /// and filled up to the fill banks' `lo` as the section may, rounded
    /// over `round` where the bank meets the ground (C1 at its crest), and
    /// never past `base`, the section's edge it banks from.
    pub fn meet(&self, g: f64, hi: f64, lo: f64, base: f64) -> f64 {
        let round = f64::from(self.round);
        let mut v = g;
        if self.lower && hi < v {
            v = smin(v, hi, round).max(base.min(hi));
        }
        if self.raise && lo > v {
            v = smax(v, lo, round).min(base.max(lo));
        }
        v
    }

    /// Metres a bank that has not met the ground by `reach` gives way to
    /// it over, on a lattice `cell` metres apart: over a sample's width or
    /// `round` it stood as a wall.
    pub fn fade(&self, cell: f64) -> f64 {
        f64::from(self.round)
            .max(2.0 * cell)
            .max(f64::from(self.reach) * 0.35)
    }

    /// Every parameter that changes what it grades and paints.
    pub fn params(&self, h: &mut og_core::hash::StableHasher) {
        h.write_u64(self.parts.len() as u64);
        for p in &self.parts {
            h.write_u64(p.name.len() as u64);
            h.write(p.name.as_bytes());
            for v in [p.width, p.top[0], p.top[1]] {
                h.write_u32(v.to_bits());
            }
            h.write_u32(p.layer.unwrap_or(u32::MAX));
            h.write_u32(p.on as u32 | (p.beside as u32) << 2);
        }
        for v in [self.clearance, self.cut, self.fill, self.reach, self.round] {
            h.write_u32(v.to_bits());
        }
        h.write_u32(self.under as u32 | u32::from(self.lower) << 2 | u32::from(self.raise) << 3);
    }
}

use og_core::marching_tets::{smax, smin};

pub(crate) fn smoothstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Segment `k`'s parameter nearest `(x, z)` and the distance to it, across
/// the ground.
fn project(line: &Line, k: usize, x: f64, z: f64) -> (f64, f64) {
    let (a, b) = (&line.stations[k], &line.stations[k + 1]);
    let (dx, dz) = (b.at[0] - a.at[0], b.at[2] - a.at[2]);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 {
        (((x - a.at[0]) * dx + (z - a.at[2]) * dz) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (px, pz) = (a.at[0] + dx * t - x, a.at[2] + dz * t - z);
    (t, (px * px + pz * pz).sqrt())
}

/// Grades the ground under and beside `section` along `line` into `heights` (on `lattice`), leaving the
/// ground where the nearest point of the line lies within a `skip` range of
/// distances (a bridge's span), and raises `weight` to 1 on the bed,
/// fading to 0 across the shoulder, and lowers `distance` to each level
/// zone sample's metres from the line (bridges' spans aside). A sample within the level zone lies on
/// its nearest point's bed; past it, below every cut bank and above every
/// fill bank of the line. A later line's banks give way to an earlier
/// line's bed and shoulder (`weight`), and two beds meet halfway.
pub fn conform(
    lattice: &Lattice,
    heights: &mut Field<f32>,
    weight: Option<&mut Field<f32>>,
    distance: Option<&mut Field<f32>>,
    line: &Line,
    section: &Section,
    skip: &[[f64; 2]],
) -> Result<(), String> {
    section.check()?;
    if weight.as_ref().is_some_and(|w| w.region != heights.region)
        || distance
            .as_ref()
            .is_some_and(|w| w.region != heights.region)
    {
        return Err("a conform's weight and distance must be over the heights' region".into());
    }
    let banks = banks(Ground::new(lattice, heights), line, section);
    let bed = Bed {
        line,
        section,
        shape: None,
        vary: &Vary::EVEN,
        lies: &[],
        spreads: &[],
        skip,
        banks: &banks,
        wide: 0.0,
        past: 0.0,
        after: None,
    };
    bed.grade(lattice, heights, weight, distance, None);
    Ok(())
}

/// The bank gradients at a station, cut and fill, on its left and right.
pub(crate) type Banks = [[f64; 2]; 2];

/// Each station's bank gradients on `ground`: the section's, or steeper
/// where the ground falls (or rises) away faster, so the bank meets the
/// ground within the section's reach.
pub(crate) fn banks(ground: Ground, line: &Line, section: &Section) -> Vec<Banks> {
    let s = &line.stations;
    let reach = f64::from(section.reach);
    let (cut, fill) = (f64::from(section.cut), f64::from(section.fill));
    let span = section.half() + reach;
    let mut banks: Vec<Banks> = s
        .iter()
        .map(|st| {
            let right = st.right();
            [-1.0f64, 1.0].map(|side| {
                let (x, z) = (
                    st.at[0] + right[0] * side * span,
                    st.at[2] + right[1] * side * span,
                );
                // The cone's run to `reach`, its rounded toe included.
                let run = section.cone(reach, 1.0);
                match ground.at(x, z) {
                    Some(At { height: g, .. }) if run > 0.0 => {
                        let rise = (f64::from(g) - section.base(st.at[1])) / run;
                        [cut.max(rise), fill.max(-rise)]
                    }
                    _ => [cut, fill],
                }
            })
        })
        .collect();
    // Turned smoothly along the line instead of stepping at each station:
    // the steepest within three windows, then averaged (three box passes
    // reach no further), so no station's bank falls below what it needs.
    let spacing = line.length() / (s.len() - 1).max(1) as f64;
    if spacing > 0.0 {
        let radius = (reach * 0.5 / spacing) as usize;
        for side in 0..2 {
            for i in 0..2 {
                let mut v: Vec<f64> = (0..banks.len())
                    .map(|k| {
                        let (a, b) = (
                            k.saturating_sub(3 * radius),
                            (k + 3 * radius).min(banks.len() - 1),
                        );
                        (a..=b).map(|j| banks[j][side][i]).fold(f64::MIN, f64::max)
                    })
                    .collect();
                smooth(&mut v, radius);
                for (b, v) in banks.iter_mut().zip(v) {
                    b[side][i] = v;
                }
            }
        }
    }
    banks
}

/// A line's section to grade ground under.
pub(crate) struct Bed<'a> {
    pub line: &'a Line,
    pub section: &'a Section,
    /// Its section along it, by what it varies, over ground that lay so.
    pub shape: Option<&'a Shape>,
    pub vary: &'a Vary,
    pub lies: &'a [Lies],
    /// What it is surfaced with along it.
    pub spreads: &'a [Spread],
    /// Distance ranges it leaves the ground in.
    pub skip: &'a [[f64; 2]],
    pub banks: &'a [Banks],
    /// Metres the bed is wider than the section either side. By a cell's
    /// diagonal, every triangle under the section has its corners on it;
    /// where two such beds overlap the lower holds, so that the ground
    /// stands over neither's mesh.
    pub wide: f64,
    /// Metres past its level zone it writes a sample's distance.
    pub past: f64,
    /// The roads laid and its number among them: its bed comes to the height
    /// of the earlier ones it meets, as its mesh does.
    pub after: Option<(&'a Pavement, usize)>,
}

impl Bed<'_> {
    /// Metres from the line it changes the ground within.
    pub fn band(&self) -> f64 {
        let s = self.section;
        s.half() + self.wide + f64::from(s.reach) + f64::from(s.round)
    }

    /// [`conform`], each sample a function of its place, its height and its
    /// weight alone. `distance` takes where in the section each sample lies,
    /// and `marks` how much of it is mud, how much rock and how much each of its
    /// surfaces.
    pub fn grade(
        &self,
        lattice: &Lattice,
        heights: &mut Field<f32>,
        mut weight: Option<&mut Field<f32>>,
        mut distance: Option<&mut Field<f32>>,
        mut marks: Option<&mut [Field<f32>]>,
    ) {
        let Bed {
            line,
            section,
            shape,
            vary,
            lies,
            spreads,
            skip,
            banks,
            wide,
            past,
            after,
        } = *self;
        let (inner, whole) = (section.worn(), section.half());
        // The ground under the section's edge, its line at 0: a level bed lies
        // under the lowest top there is at that place.
        let under = |k: usize, t: f64| match (shape, section.under) {
            (Some(s), Under::Level) => s.floor(k, t) - f64::from(section.clearance),
            _ => section.base(0.0),
        };
        if line.stations.len() < 2 {
            return;
        }
        let region = heights.region;
        let (columns, rows) = (region.columns(), region.rows());
        let first = region.index(0, 0);
        let s = &line.stations;
        let cell = lattice.spacing[0].max(lattice.spacing[1]);
        // The level zone is the bed and its shoulders: a surface mesh laid over
        // it covers it, and the banks rise from its edge with a rounded toe.
        let half = section.inner() + wide;
        let flat = section.half() + wide;
        let reach = f64::from(section.reach);
        let band = self.band();
        let fade = section.fade(cell);
        // A wide bed reaches under a bridge's ends, so that the triangles
        // its deck lands on lie whole on it.
        let bridged = |d: f64| {
            let over = |[a, b]: &[f64; 2]| d >= a.min(*b) + wide && d <= a.max(*b) - wide;
            skip.iter().any(over)
        };
        // One sweep over each segment's box. A sample keeps its nearest
        // segment (whose bed it lies on, within the level zone), and the
        // envelope of every segment's banks: below each cut cone and above
        // each fill cone, so between a switchback's legs, or inside a hairpin,
        // the banks of both legs hold instead of the nearer one's ending in a
        // cliff. Segments over a `skip` range (a bridge's span) bound nothing.
        // Where another leg of the line (a switchback's, a hairpin's) lies
        // within its level zone too, the two shoulders ramp from one bed to the
        // other instead of meeting in a step.
        struct Near {
            d: f64,
            k: u32,
            t: f64,
            hi: f64,
            lo: f64,
            /// The nearest other leg's distance and height there.
            other: (f64, f64),
            /// The share of the way the line comes to an earlier one's
            /// height there, and that height.
            meets: (f64, f64),
        }
        let axis = |lo: f64, hi: f64, spacing: f64, first: i64, n: usize| {
            let a = ((lo - band) / spacing).ceil() as i64 - first;
            let b = ((hi + band) / spacing).floor() as i64 - first;
            (a.max(0), b.min(n as i64 - 1))
        };
        let (mut c_lo, mut c_hi, mut r_lo, mut r_hi) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
        let mut boxes = Vec::with_capacity(s.len());
        for k in 0..s.len() - 1 {
            let (a, b) = (&s[k], &s[k + 1]);
            let (c0, c1) = axis(
                a.at[0].min(b.at[0]),
                a.at[0].max(b.at[0]),
                lattice.spacing[0],
                first[0],
                columns,
            );
            let (r0, r1) = axis(
                a.at[2].min(b.at[2]),
                a.at[2].max(b.at[2]),
                lattice.spacing[1],
                first[1],
                rows,
            );
            if c1 < c0 || r1 < r0 {
                continue;
            }
            (c_lo, c_hi, r_lo, r_hi) = (c_lo.min(c0), c_hi.max(c1), r_lo.min(r0), r_hi.max(r1));
            boxes.push((k, c0 as usize, c1 as usize, r0 as usize, r1 as usize));
        }
        if boxes.is_empty() {
            return;
        }
        let (c_lo, c_hi) = (c_lo as usize, c_hi as usize);
        let (r_lo, r_hi) = (r_lo as usize, r_hi as usize);
        let across = c_hi - c_lo + 1;
        let slot_at = |c: usize, r: usize| (r - r_lo) * across + c - c_lo;
        let mut near: Vec<Near> = (0..across * (r_hi - r_lo + 1))
            .map(|_| Near {
                d: f64::INFINITY,
                k: u32::MAX,
                t: 0.0,
                hi: f64::INFINITY,
                lo: f64::NEG_INFINITY,
                other: (f64::INFINITY, 0.0),
                meets: (0.0, 0.0),
            })
            .collect();
        // Each sample's nearest segment first, then what the others bound.
        let along_of = |k: usize, t: f64| s[k].distance + (s[k + 1].distance - s[k].distance) * t;
        for &(k, c0, c1, r0, r1) in &boxes {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let [x, z] = lattice.position(region.index(c, r));
                    let (t, d) = project(line, k, x, z);
                    let slot = &mut near[slot_at(c, r)];
                    if d <= band && d < slot.d {
                        (slot.d, slot.k, slot.t) = (d, k as u32, t);
                    }
                }
            }
        }
        if let Some((roads, i)) = after {
            for (n, slot) in near.iter_mut().enumerate().filter(|n| n.1.k != u32::MAX) {
                let (a, b) = (&s[slot.k as usize], &s[slot.k as usize + 1]);
                let level = a.at[1] + (b.at[1] - a.at[1]) * slot.t;
                let at = lattice.position(region.index(n % across + c_lo, n / across + r_lo));
                if let Some([share, theirs, _]) = roads.meeting(i, at, level, section.half()) {
                    slot.meets = (share, theirs);
                }
            }
        }
        // Another leg is this far along the line from the nearest point at
        // least: the turn of a hairpin itself is one leg.
        let apart = 4.0 * flat;
        for &(k, c0, c1, r0, r1) in &boxes {
            let (a, b) = (&s[k], &s[k + 1]);
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let [x, z] = lattice.position(region.index(c, r));
                    let (t, d) = project(line, k, x, z);
                    if d > band {
                        continue;
                    }
                    let at = r * columns + c;
                    let slot = &mut near[slot_at(c, r)];
                    let along = along_of(k, t);
                    let target = a.at[1] + (b.at[1] - a.at[1]) * t;
                    let target = target + (slot.meets.1 - target) * slot.meets.0;
                    if d <= flat
                        && d < slot.other.0
                        && (along - along_of(slot.k as usize, slot.t)).abs() > apart
                    {
                        slot.other = (d, target);
                    }
                    let out = d - flat;
                    if out <= 0.0 || bridged(along) {
                        continue;
                    }
                    // A segment's banks end square at a station inside the
                    // line, except in the wedge outside a bend, which no
                    // segment's side covers: round there, they would reach
                    // back past the neighbouring segment, across a drop in
                    // the line (a waterfall's lip, a step) steeper than they
                    // stand, and cut the ground beside it to the far level.
                    let wedge = |j: usize, end: f64| {
                        let (u, _) = project(line, j, x, z);
                        u == end
                    };
                    if (t == 0.0 && k > 0 && !wedge(k - 1, 1.0))
                        || (t == 1.0 && k + 2 < s.len() && !wedge(k + 1, 0.0))
                    {
                        continue;
                    }
                    let side = usize::from(
                        (b.at[0] - a.at[0]) * (z - a.at[2]) - (b.at[2] - a.at[2]) * (x - a.at[0])
                            > 0.0,
                    );
                    let lerp = |i: usize| {
                        let (p, q) = (banks[k][side][i], banks[k + 1][side][i]);
                        p + (q - p) * t
                    };
                    let g = f64::from(heights.data[at]);
                    let keep = smoothstep((reach - out) / fade);
                    let base = target + under(k, t);
                    if section.lower {
                        let up = base + section.cone(out, lerp(0));
                        slot.hi = slot.hi.min(up + (g - up).max(0.0) * (1.0 - keep));
                    }
                    if section.raise {
                        let down = base - section.cone(out, lerp(1));
                        slot.lo = slot.lo.max(down - (down - g).max(0.0) * (1.0 - keep));
                    }
                }
            }
        }
        for r in r_lo..=r_hi {
            for c in c_lo..=c_hi {
                let at = r * columns + c;
                let Near {
                    d,
                    k,
                    t,
                    hi,
                    lo,
                    other,
                    meets,
                } = near[slot_at(c, r)];
                if k == u32::MAX {
                    continue;
                }
                let (a, b) = (&s[k as usize], &s[k as usize + 1]);
                let target = a.at[1] + (b.at[1] - a.at[1]) * t;
                let target = target + (meets.1 - target) * meets.0;
                let g = f64::from(heights.data[at]);
                let near_line = d <= flat + past;
                // Where in the section the sample lies: metres from its line
                // as painted, and its bed under a line at 0.
                let [x, z] = lattice.position(region.index(c, r));
                let right =
                    (b.at[0] - a.at[0]) * (z - a.at[2]) - (b.at[2] - a.at[2]) * (x - a.at[0]) > 0.0;
                let (place, low) = match shape {
                    Some(shape) => {
                        let cut = shape.between(k as usize, t);
                        let (u, top) = shape.place(&cut, if right { d } else { -d });
                        (
                            u,
                            match section.under {
                                Under::Level => under(k as usize, t),
                                Under::Shaped => top - f64::from(section.clearance),
                            },
                        )
                    }
                    None => (d, section.bed(0.0, d)),
                };
                let painted = if d < whole {
                    shape.map_or(place, |s| s.painted(k as usize, t, right, place))
                        + vary.tongue([x, z], (place - inner) / (whole - inner).max(1e-6))
                } else {
                    d
                };
                if bridged(a.distance + (b.distance - a.distance) * t) {
                    // A bridge's ends lie on the ground, which is the road's there.
                    if let Some(m) = distance.as_deref_mut()
                        && near_line
                        && target + under(k as usize, t) - g < HEADROOM
                    {
                        m.data[at] = m.data[at].min(painted as f32);
                    }
                    continue;
                }
                // An earlier line's bed and shoulder (a road this one joins)
                // keep their ground: its banks give way to them, and where the
                // beds overlap at a junction they meet halfway.
                let earlier = weight.as_deref().map_or(0.0, |w| f64::from(w.data[at]));
                let surface = if d <= flat {
                    let bed = if d <= half {
                        target + low
                    } else {
                        // The shoulder ramps toward another leg's bed where
                        // their level zones overlap: each bed's pull fades
                        // across its zone, the other's from nothing at this
                        // bed's edge to an even share midway.
                        let zone = flat - half;
                        let (e, eo) = (d - half, other.0 - half);
                        let pull = |e: f64| (1.0 - e / zone).max(0.0);
                        let w = if eo > 0.0 {
                            pull(eo) * (e / eo).min(1.0)
                        } else {
                            0.0
                        };
                        let own = pull(e);
                        let (mine, theirs) = (target + low, other.1 + low);
                        if own + w > 0.0 {
                            (mine * own + theirs * w) / (own + w)
                        } else {
                            mine
                        }
                    };
                    let bed = match (section.lower, section.raise) {
                        (true, true) => bed,
                        (true, false) => g.min(bed),
                        (false, true) => g.max(bed),
                        (false, false) => g,
                    };
                    if wide > 0.0 {
                        bed + (g - bed).min(0.0) * earlier
                    } else {
                        bed + (g - bed) * earlier * 0.5
                    }
                } else {
                    let v = section.meet(g, hi, lo, target + under(k as usize, t));
                    v + (g - v) * earlier
                };
                heights.data[at] = surface as f32;
                if let Some(w) = weight.as_deref_mut() {
                    let v = if wide > 0.0 {
                        (1.0 - (d - section.half()) / wide).clamp(0.0, 1.0)
                    } else if d <= half {
                        1.0
                    } else if d < flat {
                        1.0 - (d - half) / (flat - half)
                    } else {
                        0.0
                    };
                    w.data[at] = w.data[at].max(v as f32);
                }
                if let Some(m) = distance.as_deref_mut()
                    && near_line
                {
                    m.data[at] = m.data[at].min(painted as f32);
                }
                if let Some(marks) = marks.as_deref_mut() {
                    let cover = ((whole - painted) / cell + 0.5).clamp(0.0, 1.0);
                    let lie = vary::lie(lies, line, skip, k as usize, t);
                    let rules = [(vary.mud, 0x6d75_6400), (vary.rock, 0x726f_636b)];
                    let (lain, spread) = marks.split_at_mut(rules.len());
                    let on = [
                        a.distance + (b.distance - a.distance) * t,
                        if right { d } else { -d },
                    ];
                    for (mark, s) in spread.iter_mut().zip(spreads) {
                        let v = s.cover(on, painted, k as usize, t, cell) as f32;
                        mark.data[at] = mark.data[at].max(v);
                    }
                    for ((mark, lie), (by, salt)) in lain.iter_mut().zip(lie).zip(rules) {
                        let strong = (lie * f64::from(by)).min(1.0);
                        let v = (cover * vary.patch(on, strong, salt, cell)) as f32;
                        mark.data[at] = mark.data[at].max(v);
                    }
                }
            }
        }
    }
}

/// The line of `road`: straight between its points, or a curve through them
/// (Catmull-Rom by the square root of their distances: unlike one by their
/// count, it never swings out past a short stretch after a long one and
/// doubles back). A bridge runs straight, the road coming onto it in line.
pub(crate) fn curve(road: &crate::road::Road, kind: PathKind) -> Result<Curve, String> {
    let points: Vec<Vec3> = road
        .points
        .iter()
        .map(|p| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32))
        .collect();
    let open = |points, kind| {
        Curve::new(PathDesc {
            points,
            closed: false,
            kind,
            tension: 0.5,
        })
    };
    if kind != PathKind::CatmullRom || points.len() < 2 {
        return open(points, kind);
    }
    let last = points.len() - 1;
    let ahead = |i: usize| points[i + 1] - points[i];
    let deck = |i: usize| road.bridges.iter().any(|&[a, b]| (a..b).contains(&i));
    // Point `i`'s handle into a stretch `length` metres long.
    let handle = |i: usize, length: f32| -> Vec3 {
        if i == 0 || (i < last && deck(i)) {
            return ahead(i).normalize_or_zero() * (length / 3.0);
        }
        if i == last || deck(i - 1) {
            return ahead(i - 1).normalize_or_zero() * (length / 3.0);
        }
        let (a, b) = (ahead(i - 1), ahead(i));
        // The curve's derivative over knots `p` and `q` apart.
        let (p, q) = (a.length().sqrt(), b.length().sqrt());
        (a * (q / p) + b * (p / q)) / (p + q) * (length.sqrt() / 3.0)
    };
    let mut handles = vec![points[0]];
    for i in 0..last {
        let length = ahead(i).length();
        handles.extend([
            points[i] + handle(i, length),
            points[i + 1] - handle(i + 1, length),
            points[i + 1],
        ]);
    }
    open(handles, PathKind::Bezier)
}

/// How far along `curve` each of the `points` it runs through lies.
pub(crate) fn distances(curve: &Curve, points: &[[f64; 3]]) -> Vec<f64> {
    points
        .iter()
        .map(|p| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32))
        .map(|p| f64::from(curve.nearest(p).t) * f64::from(curve.length()))
        .collect()
}

// ── grader ───────────────────────────────────────────────────────────────

/// Metres under a bridge's deck below which the ground is the road's own:
/// whatever grew there would come up through the deck.
const HEADROOM: f64 = 0.5;

/// A laid corridor: its stations and the distance ranges along it that
/// are bridges and fords.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub line: Line,
    pub bridges: Vec<[f64; 2]>,
    pub fords: Vec<[f64; 2]>,
    /// The ground at each station before it was laid.
    pub lies: Vec<Lies>,
    /// Where a routed one bends tighter than its `cost.radius`, for want of
    /// room, and the radius it has there.
    pub tight: Vec<([f64; 2], f64)>,
}

/// Moves the stations of `line` at the distances of `pins` by their metres.
/// Between two pins at most `2 * ease` metres apart the correction runs
/// straight from one's to the other's, elsewhere each eases to none over
/// `ease` metres; stations on `bridges` stay.
fn hold(line: &mut Line, pins: &[(f64, f64)], bridges: &[[f64; 2]], ease: f64) {
    if pins.is_empty() {
        return;
    }
    for s in &mut line.stations {
        if inside(bridges, s.distance).is_some() {
            continue;
        }
        let next = pins.partition_point(|p| p.0 < s.distance);
        let after = pins.get(next).copied();
        let before = next.checked_sub(1).map(|k| pins[k]);
        let eased = |(at, by): (f64, f64)| by * (1.0 - (at - s.distance).abs() / ease).max(0.0);
        s.at[1] += match (before, after) {
            (_, Some((at, by))) if at == s.distance => by,
            (Some((a, p)), Some((b, q))) if b - a <= 2.0 * ease => {
                p + (q - p) * (s.distance - a) / (b - a)
            }
            _ => before.map_or(0.0, eased) + after.map_or(0.0, eased),
        };
    }
}

/// The corridor grader: lines laid over the ground one after another and
/// conformed into it ([`conform`]), each later line's banks giving
/// way to the beds and shoulders before it, two beds meeting halfway.
/// A later line running onto an earlier one's bed (a junction) takes the
/// earlier line's height there, so the two beds meet at one level.
pub struct Grader<'a> {
    lattice: &'a Lattice,
    /// 1 on a line's bed, falling to 0 across its shoulder.
    pub weight: Field<f32>,
    /// Where in its section each sample lies, metres from the section's line
    /// (the nearest line's, within its bed and shoulders; infinite elsewhere
    /// and under bridges with [`HEADROOM`]).
    pub distance: Field<f32>,
    /// How much of each sample the roads' mud, their bare rock and each of
    /// their surfaces cover.
    pub marks: Vec<Field<f32>>,
    surfaces: &'a [Surface],
    /// The lines laid so far.
    laid: Pavement,
}

impl<'a> Grader<'a> {
    /// A grader of lines surfaced with `surfaces`.
    pub fn new(
        lattice: &'a Lattice,
        region: crate::region::Region,
        surfaces: &'a [Surface],
    ) -> Grader<'a> {
        Grader {
            lattice,
            weight: Field {
                region,
                data: vec![0.0; region.len()],
            },
            distance: Field {
                region,
                data: vec![f32::INFINITY; region.len()],
            },
            marks: (0..2 + surfaces.len())
                .map(|_| Field {
                    region,
                    data: vec![0.0; region.len()],
                })
                .collect(),
            surfaces,
            laid: Pavement::default(),
        }
    }

    /// The lines it laid.
    pub fn into_laid(self) -> Pavement {
        self.laid
    }

    /// The height of the earlier line whose bed a bed `own` metres either
    /// side of (`x`, `z`) overlaps (off its bridges), the nearest if
    /// several do; between two legs of it about as near, a height between.
    fn level_under(&self, x: f64, z: f64, own: f64) -> Option<f64> {
        let mut best: Option<(f64, f64)> = None;
        for Road {
            line,
            bridges,
            section,
            ..
        } in self.laid.roads()
        {
            let half = section.half();
            // Each leg under it, by its nearest place.
            let mut legs: Vec<(f64, f64)> = Vec::new();
            let mut on = false;
            for w in line.stations.windows(2) {
                let (a, b) = (&w[0], &w[1]);
                let (dx, dz) = (b.at[0] - a.at[0], b.at[2] - a.at[2]);
                let len2 = dx * dx + dz * dz;
                let t = if len2 > 0.0 {
                    (((x - a.at[0]) * dx + (z - a.at[2]) * dz) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (ox, oz) = (x - a.at[0] - dx * t, z - a.at[2] - dz * t);
                let d = (ox * ox + oz * oz).sqrt();
                let along = a.distance + (b.distance - a.distance) * t;
                let under = d <= half + own && inside(bridges, along).is_none();
                if under {
                    let here = (d, a.at[1] + (b.at[1] - a.at[1]) * t);
                    match legs.last_mut() {
                        Some(leg) if on && d < leg.0 => *leg = here,
                        Some(_) if on => {}
                        _ => legs.push(here),
                    }
                }
                on = under;
            }
            let near = legs.iter().map(|l| l.0).fold(f64::INFINITY, f64::min);
            if let Some(y) = between(&legs)
                && best.is_none_or(|(e, _)| near < e)
            {
                best = Some((near, y));
            }
        }
        best.map(|(_, y)| y)
    }

    /// `line` (off its `bridges`, its bed `half` metres either side) at
    /// the earlier lines' height wherever its bed overlaps theirs, eased to
    /// it as [`hold`] does.
    fn meet(&self, line: &mut Line, half: f64, bridges: &[[f64; 2]], ease: f64) {
        let pins: Vec<(f64, f64)> = line
            .stations
            .iter()
            .filter(|s| inside(bridges, s.distance).is_none())
            .filter_map(|s| {
                Some((
                    s.distance,
                    self.level_under(s.at[0], s.at[2], half)? - s.at[1],
                ))
            })
            .collect();
        hold(line, &pins, bridges, ease);
    }

    /// Lays `road` as a curve of `kind` through its points, its heights
    /// by `profile`, and conforms `section`, varied by `vary`, along it into
    /// `height` (its bridges left alone). None when its points do not make a line.
    pub fn lay(
        &mut self,
        height: &mut Field<f32>,
        road: &crate::road::Road,
        kind: PathKind,
        profile: &Profile,
        section: &Section,
        vary: &Vary,
    ) -> Result<Option<Laid>, String> {
        let lattice = self.lattice;
        let mut road = road.clone();
        // An end on an earlier line's carriageway joins it on its line: the
        // spline through that road's points may have passed the place by.
        for end in [0, road.points.len().saturating_sub(1)] {
            if let Some(p) = road.points.get_mut(end)
                && let Some(at) = self.laid.onto([p[0], p[2]])
            {
                [p[0], p[2]] = at;
            }
        }
        road.join_repeats();
        if road.points.len() < 2 {
            return Ok(None);
        }
        let curve = curve(&road, kind)?;
        // Each point's distance along the curve, for its crossings.
        let along = distances(&curve, &road.points);
        let ranges = |list: &[[usize; 2]]| -> Vec<[f64; 2]> {
            list.iter()
                .filter(|[a, b]| *b < along.len() && a < b)
                .map(|&[a, b]| [along[a], along[b]])
                .collect()
        };
        let (bridges, fords) = (ranges(&road.bridges), ranges(&road.fords));
        let cell = lattice.spacing[0].min(lattice.spacing[1]);
        let mut line = Line::new(
            &curve,
            profile,
            Some(Ground::new(lattice, height)),
            cell,
            &bridges,
        )?;
        let ease = f64::from(profile.smooth).max(2.0 * cell);
        // A ford lies on the river's bed: the window levels the road over the
        // channel, and would leave the water under a causeway.
        let ground = Ground::new(lattice, height);
        let beds: Vec<(f64, f64)> = line
            .stations
            .iter()
            .filter(|s| inside(&fords, s.distance).is_some())
            .filter_map(|s| {
                let bed = f64::from(ground.at(s.at[0], s.at[2])?.height);
                Some((s.distance, (bed - s.at[1]).min(0.0)))
            })
            .collect();
        hold(&mut line, &beds, &bridges, ease);
        self.meet(&mut line, section.half(), &bridges, ease);
        // Beside an earlier line too, as its bed and its mesh do.
        let (roads, i) = (&self.laid, self.laid.roads().len());
        for s in &mut line.stations {
            if inside(&bridges, s.distance).is_none()
                && let Some([share, theirs, _]) =
                    roads.meeting(i, [s.at[0], s.at[2]], s.at[1], section.half())
            {
                s.at[1] += (theirs - s.at[1]) * share;
            }
        }
        section.check()?;
        let lies = if vary.even() && !section.sided() {
            Vec::new()
        } else {
            vary::grounds(Ground::new(lattice, height), &line, section.half(), &fords)
        };
        let shape = Shape::new(section, vary, &line, &bridges, &lies);
        if line.stations.len() >= 2 {
            let banks = banks(Ground::new(lattice, height), &line, section);
            let spreads = (self.surfaces.iter().enumerate())
                .map(|(k, s)| {
                    Spread::new(s, k, section, vary.seed, &line, &bridges, &fords)
                        .map_err(|e| format!("roads.surfaces[{k}]: {e}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let bed = Bed {
                line: &line,
                section,
                shape: shape.as_ref(),
                vary,
                lies: &lies,
                spreads: &spreads,
                skip: &bridges,
                banks: &banks,
                wide: 0.0,
                past: 0.0,
                after: Some((&self.laid, self.laid.roads().len())),
            };
            let (weight, distance) = (&mut self.weight, &mut self.distance);
            let marks = Some(&mut self.marks[..]);
            bed.grade(lattice, height, Some(weight), Some(distance), marks);
        }
        self.laid.add(Road {
            line: line.clone(),
            bridges: bridges.clone(),
            section: section.clone(),
            shape,
            works: None,
        });
        Ok(Some(Laid {
            line,
            bridges,
            fords,
            lies,
            tight: Vec::new(),
        }))
    }
}
