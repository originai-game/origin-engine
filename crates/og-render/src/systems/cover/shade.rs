//! The sky the trees standing on a terrain shut ([`Shade`]), kept as they
//! come and go: a set of them that arrives darkens the texels under it and
//! no others, and what grows there is told which ([`Changes`]).

use super::canopy::{Stood, Trees};
use glam::{Mat4, UVec2, Vec2, Vec3};
use og_cover::raster::Raster;
use og_cover::rules::Laid;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The steps a crown's shade is told in per unit of its optical depth.
const FINE: f32 = 4096.0;
/// The steps its edge pales in.
const EDGE: usize = 64;
/// The changes remembered: a reader further behind reads the whole again.
const LOGGED: usize = 64;

/// Names a shade in this process: two alike are the same texels.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// A texel rectangle, both corners in it.
pub(crate) type Texels = [UVec2; 2];

/// Where a shade's texels lie on its terrain.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sheet {
    pub raster: Raster,
    /// A texel's side (m), and from the terrain's centre to its first
    /// texel's corner.
    pub step: f32,
    pub from: Vec2,
}

/// Which shade a terrain has and what changed to make it so.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Changes {
    /// The shade's name; 0: none anywhere.
    pub id: u64,
    /// The names it had, oldest first, and what changed after each.
    log: Arc<Vec<(u64, Texels)>>,
    sheet: Sheet,
}

impl Changes {
    /// The texels that changed since it was named `id`; `None`: it never
    /// was, or too long ago.
    pub(crate) fn since(&self, id: u64) -> Option<&[(u64, Texels)]> {
        if id == self.id {
            return Some(&[]);
        }
        let mut first = self.log.iter().rposition(|l| l.0 == id)?;
        while first > 0 && self.log[first - 1].0 == id {
            first -= 1;
        }
        Some(&self.log[first..])
    }

    /// [`Self::since`] as the ground whose shade they change (the terrain's
    /// space, metres from its centre), each grown by `margin`.
    pub(crate) fn ground_since(&self, id: u64, margin: f32) -> Option<Vec<(Vec2, Vec2)>> {
        // A texel is read as far as its neighbours' centres.
        let at = |t: UVec2, past: f32| (t.as_vec2() + past) * self.sheet.step + self.sheet.from;
        let grown = |(_, [lo, hi]): &(u64, Texels)| (at(*lo, -0.5) - margin, at(*hi, 1.5) + margin);
        Some(self.since(id)?.iter().map(grown).collect())
    }

    fn push(&mut self, changed: &[Texels], empty: bool) {
        if changed.is_empty() {
            return;
        }
        let log = Arc::make_mut(&mut self.log);
        log.extend(changed.iter().map(|t| (self.id, *t)));
        let over = log.len().saturating_sub(LOGGED);
        if over > 0 {
            // A name is forgotten with everything that changed right after it.
            let last = log[over - 1].0;
            let more = log[over..].iter().take_while(|l| l.0 == last).count();
            log.drain(..over + more);
        }
        self.id = match empty {
            true => 0,
            false => NEXT.fetch_add(1, Ordering::Relaxed),
        };
    }
}

/// The shade the trees over one terrain cast on it.
#[derive(Debug)]
pub(super) struct Shade {
    sheet: Sheet,
    /// The terrain's trees' optical depth over each texel, in whole steps:
    /// they add up alike in any order, and what leaves takes away exactly
    /// what it brought.
    depth: Vec<u32>,
    pub laid: Laid,
    pub changes: Changes,
}

impl Shade {
    /// None over `sheet`.
    pub fn new(sheet: Sheet) -> Shade {
        Shade {
            sheet,
            depth: Vec::new(),
            laid: Laid::default(),
            changes: Changes {
                sheet,
                ..Changes::default()
            },
        }
    }

    /// Takes the trees from `old` to `new`, both placed by `to_terrain` of
    /// their frame.
    pub fn change(&mut self, to_terrain: Mat4, old: &[Trees], new: &[Trees]) {
        let (gone, come) = apart(old, new);
        if new.is_empty() {
            let was = std::mem::take(&mut self.laid);
            self.depth = Vec::new();
            let bare = self.tight([UVec2::ZERO, self.last()], |i| {
                was.shares.get(i).is_some_and(|s| *s != 0)
            });
            self.changes.push(&Vec::from_iter(bare), true);
            return;
        }
        if self.depth.is_empty() {
            let [w, h] = self.sheet.raster.size;
            self.depth = vec![0; (w * h) as usize];
            self.laid = Laid {
                raster: self.sheet.raster,
                shares: vec![0; (w * h) as usize].into(),
            };
        }
        let mut edges = HashMap::new();
        let mut touched = Vec::new();
        for (sets, comes) in [(gone, false), (come, true)] {
            for t in sets {
                touched.extend(self.paint(to_terrain * t.transform, &t.stood, comes, &mut edges));
            }
        }
        // Many at once: the ground they span together, read once.
        if touched.len() > LOGGED / 4 {
            touched = Vec::from_iter(
                touched
                    .into_iter()
                    .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]),
            );
        }
        let width = self.sheet.raster.size[0] as usize;
        let mut changed = Vec::new();
        for area in touched {
            let mut texels = Vec::new();
            let [mut lo, mut hi] = [UVec2::MAX, UVec2::ZERO];
            for row in area[0].y..=area[1].y {
                for c in area[0].x..=area[1].x {
                    let i = row as usize * width + c as usize;
                    let share = share(self.depth[i]);
                    if share != self.laid.shares[i] {
                        texels.push((i, share));
                        lo = lo.min(UVec2::new(c, row));
                        hi = hi.max(UVec2::new(c, row));
                    }
                }
            }
            if !texels.is_empty() {
                let shares = Arc::make_mut(&mut self.laid.shares);
                for (i, share) in texels {
                    shares[i] = share;
                }
                changed.push([lo, hi]);
            }
        }
        self.changes.push(&changed, false);
    }

    /// Made anew over other water or in another frame, it is the shade
    /// `was` if its texels are, else what `was` became.
    pub fn follow(&mut self, was: &Shade) {
        if was.sheet != self.sheet {
            return;
        }
        let of = |s: &Shade, i: usize| s.laid.shares.get(i).copied().unwrap_or(0);
        let changed = self.tight([UVec2::ZERO, self.last()], |i| of(self, i) != of(was, i));
        let empty = self.changes.id == 0;
        self.changes = was.changes.clone();
        self.changes.push(&Vec::from_iter(changed), empty);
    }

    fn last(&self) -> UVec2 {
        UVec2::from(self.sheet.raster.size) - 1
    }

    /// The least of `area` that holds every texel `is` answers true for.
    fn tight(&self, [from, to]: Texels, is: impl Fn(usize) -> bool) -> Option<Texels> {
        let width = self.sheet.raster.size[0];
        let mut out: Option<Texels> = None;
        for row in from.y..=to.y {
            for c in from.x..=to.x {
                if is((row * width + c) as usize) {
                    let at = UVec2::new(c, row);
                    out = Some(out.map_or([at, at], |[lo, hi]| [lo.min(at), hi.max(at)]));
                }
            }
        }
        out
    }

    /// Lays `stood`'s crowns or takes them away, each a disc as wide as it
    /// is and paler past three quarters of it; `place` takes their space to
    /// the terrain's. The texels they lie on.
    fn paint(
        &mut self,
        place: Mat4,
        stood: &Stood,
        comes: bool,
        edges: &mut HashMap<u32, [u32; EDGE + 1]>,
    ) -> Option<Texels> {
        let Sheet { raster, step, from } = self.sheet;
        let opacity = stood.crown.opacity;
        let edge = edges
            .entry(opacity.to_bits())
            .or_insert_with(|| std::array::from_fn(|k| edge(opacity, k as f32 / EDGE as f32)));
        let wide = 1.15 * place.transform_vector3(Vec3::X).length() / step;
        // The outermost texels stay bare.
        let last = self.last().as_vec2() - 1.0;
        let mut out: Option<Texels> = None;
        for (at, radius) in &stood.crowns {
            let at = place.transform_point3(*at);
            let at = (Vec2::new(at.x, at.z) - from) / step - 0.5;
            let r = (wide * radius).max(0.5);
            let (lo, hi) = ((at - r).ceil().max(Vec2::ONE), (at + r).floor().min(last));
            if lo.x > hi.x || lo.y > hi.y {
                continue;
            }
            let (lo, hi) = (lo.as_uvec2(), hi.as_uvec2());
            out = Some(out.map_or([lo, hi], |[a, b]| [a.min(lo), b.max(hi)]));
            for row in lo.y..=hi.y {
                for c in lo.x..=hi.x {
                    let far = Vec2::new(c as f32, row as f32).distance(at) / r;
                    let k = ((far - 0.65) / 0.35 * EDGE as f32).clamp(0.0, EDGE as f32);
                    let dark = edge[k.round() as usize];
                    let depth = &mut self.depth[(row * raster.size[0] + c) as usize];
                    *depth = match comes {
                        true => depth.wrapping_add(dark),
                        false => depth.wrapping_sub(dark),
                    };
                }
            }
        }
        out
    }
}

/// The optical depth of a crown that hides `opacity` of the sky, `t` of the
/// way out over its pale edge, in steps.
fn edge(opacity: f32, t: f32) -> u32 {
    let hidden = opacity * (1.0 - t * t * (3.0 - 2.0 * t));
    (-og_core::math::ln(1.0 - hidden.clamp(0.0, 0.999)) * FINE).round() as u32
}

/// The share of the sky crowns of `depth` together shut (255: all of it).
fn share(depth: u32) -> u8 {
    ((1.0 - og_core::math::exp(-(depth as f32) / FINE)) * 255.0).round() as u8
}

/// The trees of `old` that are not in `new`, and those of `new` not in `old`.
fn apart<'a>(old: &'a [Trees], new: &'a [Trees]) -> (Vec<&'a Trees>, Vec<&'a Trees>) {
    let same = |(a, b): &(&Trees, &Trees)| a == b;
    let head = old.iter().zip(new).take_while(same).count();
    let (old, new) = (&old[head..], &new[head..]);
    let tail = (old.iter().rev().zip(new.iter().rev()))
        .take_while(same)
        .count();
    let (old, new) = (&old[..old.len() - tail], &new[..new.len() - tail]);
    let key = |t: &&Trees| {
        let place = t.transform.to_cols_array().map(f32::to_bits);
        (Arc::as_ptr(&t.stood) as usize, place)
    };
    let mut left: HashMap<_, Vec<&Trees>> = HashMap::new();
    for t in old {
        left.entry(key(&t)).or_default().push(t);
    }
    let come = (new.iter())
        .filter(|t| left.get_mut(&key(t)).is_none_or(|l| l.pop().is_none()))
        .collect();
    (left.into_values().flatten().collect(), come)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::cover::canopy;
    use og_render_data::instances::{Instance, InstanceSet};

    const SIDE: u32 = 130;

    fn sheet() -> Sheet {
        let step = 2.0;
        Sheet {
            raster: Raster::new(
                [-1, -1],
                [SIDE; 2],
                [f64::from(step); 2],
                [0.5; 2],
                og_cover::raster::FORMAT_BYTE,
            ),
            step,
            from: Vec2::splat(-130.0),
        }
    }

    /// Set `n` of trees: about a place of its own, some over the edge.
    fn trees(n: u32) -> Trees {
        let of = |k: u32| (og_core::hash::hash_words([n, k].map(u64::from)) % 4096) as f32 / 4096.0;
        let instances = (0..12).map(|i| {
            let at = Vec3::new(of(3 * i) * 50.0, 0.0, of(3 * i + 1) * 50.0);
            let scale = Vec3::splat(0.6 + of(3 * i + 2));
            Instance::new(at, glam::Quat::IDENTITY, scale, 0, 0)
        });
        let set = InstanceSet {
            origin: [0.0; 3],
            instances: instances.collect(),
        };
        let crown = canopy::Shade {
            middle: Vec3::Y * 8.0,
            radius: 2.0 + of(100) * 5.0,
            top: 12.0,
            opacity: 0.3 + 0.7 * of(101),
        };
        let at = Vec3::new(of(102) * 280.0 - 165.0, 0.0, of(103) * 280.0 - 165.0);
        Trees {
            transform: Mat4::from_translation(at),
            stood: Arc::new(Stood::of(Arc::new(set), 0, crown)),
        }
    }

    fn whole(trees: &[Trees]) -> Shade {
        let mut s = Shade::new(sheet());
        s.change(Mat4::IDENTITY, &[], trees);
        s
    }

    /// Ways this could fail: a crown leaves more or less than it brought,
    /// overlapping ones mix by their order, a set under others takes their
    /// shade with it, or a texel changes that no reader is told of.
    #[test]
    fn trees_that_came_and_went_leave_the_shade_of_those_that_stand() {
        let all: Vec<Trees> = (0..40).map(trees).collect();
        let mut kept = Shade::new(sheet());
        let mut stand: Vec<Trees> = Vec::new();
        let mut seen: Vec<(u64, Laid)> = vec![(0, Laid::default())];
        for turn in 0..300u32 {
            let was = stand.clone();
            // One or a few come where there is room for them, or go.
            for k in 0..1 + turn % 3 {
                let n = og_core::hash::hash_words([turn, k, 7].map(u64::from)) as usize % all.len();
                match stand.iter().position(|t| *t == all[n]) {
                    Some(i) => drop(stand.swap_remove(i)),
                    None => stand.insert(n % (stand.len() + 1), all[n].clone()),
                }
            }
            if turn % 97 == 96 {
                stand.clear();
            }
            kept.change(Mat4::IDENTITY, &was, &stand);
            let mut anew: Vec<Trees> = stand.clone();
            anew.reverse();
            assert_eq!(kept.laid, whole(&anew).laid, "turn {turn}");

            // What a reader some turns behind is told holds all that changed.
            let (id, then) = &seen[seen.len() - 1 - (turn as usize % 9).min(seen.len() - 1)];
            let told = kept.changes.since(*id).expect("not that long ago");
            let at = |l: &Laid, i: u32| l.shares.get(i as usize).copied().unwrap_or(0);
            for i in (0..SIDE * SIDE).filter(|i| at(then, *i) != at(&kept.laid, *i)) {
                let p = UVec2::new(i % SIDE, i / SIDE);
                let held = |[lo, hi]: Texels| lo.cmple(p).all() && p.cmple(hi).all();
                assert!(told.iter().any(|t| held(t.1)), "turn {turn}: {p}");
            }
            seen.push((kept.changes.id, kept.laid.clone()));
        }
        assert!(kept.changes.since(u64::MAX).is_none());
    }

    #[test]
    fn a_set_that_arrives_changes_the_ground_under_it_alone() {
        let set = |x: f32| {
            let mut t = trees(1);
            t.transform = Mat4::from_translation(Vec3::new(x, 0.0, -20.0));
            t
        };
        let (a, b) = (set(-90.0), set(40.0));
        let mut s = whole(std::slice::from_ref(&a));
        let before = s.changes.id;
        s.change(
            Mat4::IDENTITY,
            std::slice::from_ref(&a),
            &[b.clone(), a.clone()],
        );
        let told = s.changes.ground_since(before, 0.0).unwrap();
        let [(lo, hi)] = told[..] else {
            panic!("{told:?}");
        };
        // Its crowns' box and three texels at most round it.
        let near = |a: f32, b: f32| (a - b).abs() < 6.0;
        let (from, to) = (b.stood.lo + Vec3::X * 40.0, b.stood.hi + Vec3::X * 40.0);
        assert!(
            near(lo.x, from.x) && near(hi.x, to.x),
            "{lo} {hi} {from} {to}"
        );
        // Seen from another frame it is the same shade.
        let mut again = whole(&[a, b]);
        again.follow(&s);
        assert_eq!(again.changes, s.changes);
    }
}
