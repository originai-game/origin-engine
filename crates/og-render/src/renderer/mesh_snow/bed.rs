//! How small uneven objects carry the snow that settled on them (settle.rs).
//!
//! A bed depends on the object's shape and lean, never on where it stands or
//! which way round ([`upright`]), and is kept while such an object is drawn. One
//! that leans over carries it along ([`Beds::under`]).

use super::laid::Name;
use super::settle::{Bed, FULL, Settling};
use super::top::Top;
use super::*;
use glam::{Mat3, Vec3Swizzles};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// The objects small enough for a grid to resolve their snow (m).
const SIZES: std::ops::Range<f32> = 0.15..8.0;
type Key = (usize, u64, [u32; 9], bool);

/// The faces one frame joins into upper surfaces, past its first object.
const JOINED: usize = 20_000;

/// How many frames an object lies still before its snow settles anew.
const REST: u32 = 8;
/// How upright what was up when its snow settled still stands (the cosine of
/// its lean) for a leaning object to hold it all, and for none.
const HOLDS: f32 = 0.985;
const SHEDS: f32 = 0.82;
/// How much of its snow comes to an object a frame, once it has settled and
/// where it was shed.
const GROWN: f32 = 1.0 / 30.0;

/// How much settling a frame does (settle.rs), some 3 ms of it; and in how
/// many frames it is through with all that waits where nobody watches them,
/// which may take more of each.
const WORK: usize = 300_000;
const SOON: usize = 240;

/// How the objects drawn lately carry their snow.
#[derive(Default)]
pub(super) struct Beds {
    kept: FxHashMap<Key, Kept>,
    /// What each instance was last frame, and is in this one.
    before: FxHashMap<Name, Key>,
    now: FxHashMap<Name, Key>,
    /// The one whose snow is settling.
    settling: Option<Underway>,
    /// How much settling a frame nobody watches does.
    pace: usize,
    /// The faces this frame has joined.
    joined: usize,
    /// Whether an object at rest has yet to carry all the snow it will.
    pub waiting: bool,
}

/// Snow on its way to rest.
struct Underway {
    snow: Settling,
    /// The lean it settles at.
    at: Mat3,
    /// The object, as it lies now: one that leans over takes its snow along.
    key: Key,
    lean: Mat3,
}

/// An object snow may lie on.
#[derive(Clone, Copy)]
pub(super) struct Lying<'a> {
    pub name: Name,
    /// Its mesh, and that mesh's revision.
    pub mesh: (usize, u64),
    pub data: &'a MeshData,
    pub turn: Mat3,
    /// That turn without the way round it stands ([`upright`]).
    pub lean: Mat3,
    /// How far across its box is under `lean`, and how far from the eye
    /// (squared).
    pub span: Vec3,
    pub distance: f32,
    /// A mesh of too many faces to drape.
    pub dense: bool,
    /// Shaded by facet.
    pub flat: bool,
}

impl Lying<'_> {
    fn key(&self) -> Key {
        let lean = self.lean.to_cols_array().map(f32::to_bits);
        (self.mesh.0, self.mesh.1, lean, self.flat)
    }
}

/// `turn` without its part about the vertical, which snow settles alike under:
/// the same for every way round an object stands, whatever that left in the
/// last digits.
pub(super) fn upright(turn: Mat3) -> Mat3 {
    // (Of lengths, which a turn leaves as they are, and with a whole size well
    // away from where the step changes.)
    let long = [turn.x_axis, turn.y_axis, turn.z_axis].map(Vec3::length);
    let most = long.into_iter().fold(0.0, f32::max);
    // (An axis that stands upright points no way.)
    let level = |axis: Vec3| (axis.xz().length() > 0.1 * most).then(|| axis.xz().normalize());
    let Some(way) = level(turn.x_axis).or_else(|| level(turn.z_axis)) else {
        return turn;
    };
    let step = most.log2().round().exp2() / 4096.0;
    let round = |axis: Vec3| {
        let (x, z) = (way.dot(axis.xz()), way.perp_dot(axis.xz()));
        // (No -0, whose bits are not 0's.)
        (Vec3::new(x, axis.y, z) / step).round() * step + 0.0
    };
    let lean = Mat3::from_cols(round(turn.x_axis), round(turn.y_axis), round(turn.z_axis));
    // (One pressed flat may have nothing left of its height.)
    if lean.determinant() == 0.0 {
        turn
    } else {
        lean
    }
}

/// How much of the snow that settled at `at` an object under `turn` holds.
fn holds(turn: Mat3, at: Mat3) -> f32 {
    let up = (turn * at.inverse() * Vec3::Y).normalize_or_zero().y;
    ((up - SHEDS) / (HOLDS - SHEDS)).clamp(0.0, 1.0)
}

/// The snow of objects at one lean.
#[derive(Clone)]
struct Kept {
    lies: Lies,
    /// The lean it settled at: an object that has leaned over since carries it.
    at: Mat3,
    /// How much of it is left.
    left: f32,
    /// How many frames the object has lain at this lean.
    still: u32,
    /// Whether this frame used it.
    used: bool,
}

/// How an object carries its snow.
#[derive(Clone)]
pub(super) enum Lies {
    /// Draped over its upper surface.
    OnTop(Arc<Top>),
    /// In a bed, its corner from the object's origin.
    InBed(Arc<Bed>, Vec3),
}

/// An object's snow as it carries it now.
#[derive(Clone)]
pub(super) struct Carried {
    pub lies: Lies,
    /// How the object has turned since the snow settled.
    pub turned: Mat3,
    /// How much of it is left.
    pub left: f32,
}

impl Kept {
    fn carried(&self, turn: Mat3) -> Carried {
        Carried {
            lies: self.lies.clone(),
            turned: turn * self.at.inverse(),
            left: self.left,
        }
    }
}

impl Beds {
    /// A new frame: drops the beds the last one did not use.
    pub fn turn(&mut self) {
        self.joined = 0;
        self.waiting = false;
        self.before = std::mem::take(&mut self.now);
        self.kept
            .retain(|_, k| std::mem::replace(&mut k.used, false));
    }

    /// How an object carries its snow; `None` for one whose snow is yet to
    /// settle. What is to settle is added to `wanted`, for [`Self::settle`].
    ///
    /// An object that turns settles once: it carries that snow as it turns,
    /// sheds it as it leans, and settles anew when it has come to rest.
    /// (Settled at every turn, one rolling stone kept all others waiting.)
    pub fn under<'a>(&mut self, it: Lying<'a>, wanted: &mut Vec<Lying<'a>>) -> Option<Carried> {
        let (turn, lean) = (it.turn, it.lean);
        if turn.determinant() == 0.0 {
            return None;
        }
        let key = it.key();
        self.now.insert(it.name, key);
        if let Some(was) = self.before.get(&it.name)
            && *was != key
            && (was.0, was.1, was.3) == (key.0, key.1, key.3)
        {
            if let Some(underway) = &mut self.settling
                && underway.key == *was
            {
                (underway.key, underway.lean) = (key, lean);
            }
            if !self.kept.contains_key(&key)
                && let Some(kept) = self.kept.get(was)
            {
                let kept = Kept {
                    left: kept.left.min(holds(lean, kept.at)),
                    still: 0,
                    used: true,
                    ..kept.clone()
                };
                self.kept.insert(key, kept);
            }
        }
        let mut left = 1.0;
        if let Some(kept) = self.kept.get_mut(&key) {
            if !std::mem::replace(&mut kept.used, true) {
                kept.still += 1;
                if kept.at == lean {
                    kept.left = (kept.left + GROWN).min(1.0);
                }
            }
            self.waiting |= kept.still > 0 && (kept.at != lean || kept.left < 1.0);
            if kept.at == lean || kept.still < REST {
                return Some(kept.carried(turn));
            }
            left = kept.left;
        }
        let small = SIZES.contains(&it.span.x.max(it.span.z));
        let faces = it.data.indices.len() / 3;
        let beds =
            small && (it.dense || uneven(faces_of(it.data, lean), lean.determinant().signum()));
        if beds || (self.joined > 0 && self.joined + faces > JOINED) {
            self.waiting = true;
            if beds && self.settling.as_ref().is_none_or(|u| u.key != key) {
                wanted.push(it);
            }
            return self.kept.get(&key).map(|kept| kept.carried(turn));
        }
        self.joined += faces;
        // (A dense one's snow is only the material's.)
        let top = if it.dense {
            Top::weld(&[])
        } else {
            Top::of(it.data, lean, it.flat)
        };
        let kept = self.keep(key, Lies::OnTop(Arc::new(top)), lean, left);
        Some(kept.carried(turn))
    }

    fn keep(&mut self, key: Key, lies: Lies, at: Mat3, left: f32) -> &Kept {
        let kept = Kept {
            lies,
            at,
            left,
            still: 0,
            used: true,
        };
        self.kept.entry(key).insert_entry(kept).into_mut()
    }

    /// Whether some snow is on its way to rest.
    pub fn settles(&self) -> bool {
        self.settling.is_some()
    }

    /// Goes on settling: what is under way, then what is `wanted`, from the
    /// nearest out. A frame does a little of it, or more where much waits and
    /// it is not `watched`: in play what lies far off gets its snow later, and
    /// no frame is long for it.
    pub fn settle(&mut self, mut wanted: Vec<Lying>, watched: bool) {
        if let Some(underway) = &self.settling
            && !self.now.values().any(|key| *key == underway.key)
        {
            self.settling = None;
        }
        if wanted.is_empty() && self.settling.is_none() {
            self.pace = WORK;
            return;
        }
        wanted.sort_by(|a, b| {
            let near = a.distance.total_cmp(&b.distance);
            near.then(a.name.cmp(&b.name))
        });
        let mut keys = FxHashSet::default();
        wanted.retain(|it| keys.insert(it.key()));
        let mut work = WORK;
        if !watched {
            let toll = |it: &Lying| Settling::toll(it.span, it.data.indices.len() / 3);
            let waits: usize = wanted.iter().map(toll).sum();
            self.pace = self.pace.max(WORK).max(waits / SOON);
            work = self.pace;
        }
        let mut wanted = wanted.into_iter();
        while work > 0 {
            let Some(mut underway) = self.settling.take() else {
                let Some(it) = wanted.next() else {
                    break;
                };
                let (key, lean) = (it.key(), it.lean);
                match Settling::new(faces_of(it.data, lean).collect(), &mut work) {
                    Some(snow) => {
                        self.settling = Some(Underway {
                            snow,
                            at: lean,
                            key,
                            lean,
                        });
                    }
                    // (No face of it is seen from above.)
                    None => {
                        let none = Lies::OnTop(Arc::new(Top::weld(&[])));
                        self.keep(key, none, lean, 1.0);
                    }
                }
                continue;
            };
            let Some((bed, low)) = underway.snow.go_on(&mut work) else {
                self.settling = Some(underway);
                break;
            };
            let Underway { at, key, lean, .. } = underway;
            // It grows in from what lay there, or from none: seen near by it
            // would else stand there all at once.
            let left = match self.kept.get(&key) {
                Some(kept) => kept.left,
                None if at == lean => 0.0,
                None => 1.0,
            };
            let left = left.min(holds(lean, at));
            self.keep(key, Lies::InBed(Arc::new(bed), low), at, left);
        }
    }
}

fn faces_of(data: &MeshData, turn: Mat3) -> impl Iterator<Item = [Vec3; 3]> {
    let at = move |i: u32| Some(turn * Vec3::from(data.vertices.get(i as usize)?.position));
    let faces = data.indices.as_chunks::<3>().0.iter();
    faces.filter_map(move |&[a, b, c]| Some([at(a)?, at(b)?, at(c)?]))
}

/// Whether the top is chipped or curved, its upward faces meeting at more
/// bends than a box's, a table's or a gable's do; or has level faces a step
/// apart that one bed of snow buries, as a tray's rim and floor are. `sign`
/// is -1 where the mesh is mirrored, which turns its faces over.
fn uneven(faces: impl Iterator<Item = [Vec3; 3]>, sign: f32) -> bool {
    let place = |p: Vec3| (p * 2048.0).round().to_array().map(|v| v as i32);
    let mut edges = FxHashMap::default();
    let mut bends = 0;
    let mut levels = Vec::new();
    for [a, b, c] in faces {
        let n = (b - a).cross(c - a).normalize_or_zero();
        // (To the millimetre: a top's faces are few heights.)
        let level = (a.y * 1000.0).round() as i32;
        if n.y * sign > 0.99 && !levels.contains(&level) {
            levels.push(level);
        }
        // (Either winding.)
        if n.y.abs() < 0.15 {
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let (p, q) = (place(p), place(q));
            match edges.entry((p.min(q), p.max(q))) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(n);
                }
                std::collections::hash_map::Entry::Occupied(e) => {
                    bends += u32::from(e.get().dot(n) < 0.996);
                }
            }
        }
        if bends >= 8 {
            return true;
        }
    }
    levels.sort_unstable();
    let step = |pair: &[i32]| (5..(FULL * 1000.0) as i32).contains(&(pair[1] - pair[0]));
    levels.windows(2).any(step)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lumpy stone a metre across.
    fn stone() -> MeshData {
        let n = 9;
        let at = |i: usize| {
            let (x, z) = ((i % n) as f32 / 8.0 - 0.5, (i / n) as f32 / 8.0 - 0.5);
            [x, 0.3 - x * x - z * z + 0.04 * (i * i % 7) as f32 / 7.0, z]
        };
        let vertex = |i| crate::Vertex {
            position: at(i),
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            color: [1.0; 4],
            tangent: [0.0; 4],
        };
        let corners = (0..n * n).filter(|i| i % n < n - 1 && i / n < n - 1);
        let faces = corners.flat_map(|i| [i, i + n, i + 1, i + 1, i + n, i + n + 1]);
        MeshData {
            vertices: (0..n * n).map(vertex).collect(),
            indices: faces.map(|i| i as u32).collect(),
        }
    }

    #[test]
    fn a_turning_stone_leaves_the_others_their_snow() {
        let stone = stone();
        let mut beds = Beds::default();
        // The first stone rolls; the others lie still, each its own way round.
        let mut frame = |roll: f32| {
            beds.turn();
            let mut wanted = Vec::new();
            let snow: Vec<_> = (0..4)
                .map(|k| {
                    let turn = match k {
                        0 => Mat3::from_rotation_x(roll),
                        _ => Mat3::from_rotation_y(k as f32),
                    };
                    let stone = Lying {
                        name: (k as u64, 0, 0, 0),
                        mesh: (0, 1),
                        data: &stone,
                        turn,
                        lean: upright(turn),
                        span: Vec3::ONE,
                        distance: k as f32,
                        dense: false,
                        flat: false,
                    };
                    beds.under(stone, &mut wanted)
                })
                .collect();
            beds.settle(wanted, true);
            (snow, beds.waiting)
        };
        let mut roll = 0.0;
        for n in 0..90 {
            roll = 0.02 * n as f32;
            let (snow, waiting) = frame(roll);
            let left = |k: usize| snow[k].as_ref().map(|snow| snow.left);
            // Each has settled within a few frames, and grows in over half a
            // second.
            for k in 1..4 {
                assert!(n < 30 || left(k).is_some(), "frame {n}, stone {k}");
                assert!(n < 62 || left(k) == Some(1.0), "frame {n}, stone {k}");
            }
            assert!(n < 62 || !waiting, "frame {n}");
            // It carries its snow along while it hardly leans, and no more
            // once it lies on its side.
            assert!(n != 7 || left(0).is_some_and(|l| l > 0.9), "{:?}", left(0));
            assert!(n < 45 || left(0) == Some(0.0), "frame {n}: {:?}", left(0));
        }
        // At rest it is waited for, until it carries what settles there.
        let mut frames = 0;
        let snow = loop {
            let (mut snow, waiting) = frame(roll);
            frames += 1;
            if !waiting {
                break snow.remove(0).unwrap();
            }
            assert!(frames < 60);
        };
        assert!(frames > 1 && snow.left == 1.0);
        assert!(snow.turned.abs_diff_eq(Mat3::IDENTITY, 1e-3));
    }

    #[test]
    fn snow_settles_once_for_every_way_round_and_anew_for_another_lean_or_size() {
        let stone = stone();
        let lean = Mat3::from_rotation_x(0.2) * Mat3::from_diagonal(Vec3::new(1.0, 0.7, 1.3));
        let mut turns: Vec<_> = (0..40)
            .map(|k| Mat3::from_rotation_y(0.37 * k as f32) * lean)
            .collect();
        turns.extend([Mat3::from_rotation_x(0.25) * lean, 1.1 * lean]);
        // (Mirrored, it is another shape.)
        turns.push(Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0)) * lean);
        let mut beds = Beds::default();
        let mut frame = || {
            beds.turn();
            let mut wanted = Vec::new();
            let snow: Vec<_> = (0..turns.len())
                .map(|k| {
                    let turn = turns[k];
                    let stone = Lying {
                        name: (k as u64, 0, 0, 0),
                        mesh: (0, 1),
                        data: &stone,
                        turn,
                        lean: upright(turn),
                        span: Vec3::ONE,
                        distance: 0.0,
                        dense: false,
                        flat: false,
                    };
                    beds.under(stone, &mut wanted)
                })
                .collect();
            beds.settle(wanted, true);
            snow
        };
        let snow = (0..90).map(|_| frame()).last().unwrap();
        let bed = |k: usize| match &snow[k].as_ref().expect("settled").lies {
            Lies::InBed(bed, low) => (bed.clone(), *low),
            Lies::OnTop(_) => panic!("a stone has a bed"),
        };
        for k in 0..40 {
            assert!(Arc::ptr_eq(&bed(k).0, &bed(0).0), "{k}");
            // It lies on the stone as that stands: on its highest point.
            let ((bed, low), turned) = (bed(k), snow[k].as_ref().unwrap().turned);
            let top = |at: &mut dyn Iterator<Item = Vec3>| {
                at.reduce(|a, b| if b.y > a.y { b } else { a }).unwrap()
            };
            let lies = top(&mut bed.points.iter().map(|p| turned * (low + p.0)));
            let stands = top(&mut stone
                .vertices
                .iter()
                .map(|v| turns[k] * Vec3::from(v.position)));
            assert!(lies.distance(stands) < 0.06, "{k}: {lies} {stands}");
        }
        for k in 40..43 {
            assert!(!Arc::ptr_eq(&bed(k).0, &bed(0).0), "{k}");
        }
    }
}
