//! How small uneven objects carry the snow that settled on them (settle.rs).
//!
//! A bed depends on the object's shape and turn, never on where it stands,
//! and is kept while the object is drawn. One that turns carries it along
//! ([`Beds::under`]).

use super::settle::{Bed, settle};
use super::top::Top;
use super::*;
use glam::Mat3;
use std::collections::HashMap;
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
/// How much of its snow comes back a frame to an object that shed it.
const REGROWN: f32 = 1.0 / 30.0;

/// How the objects drawn lately carry their snow.
#[derive(Default)]
pub(super) struct Beds {
    kept: HashMap<Key, Kept>,
    /// What each instance was last frame, and is in this one.
    before: HashMap<usize, Key>,
    now: HashMap<usize, Key>,
    /// Whether this frame has settled one.
    settled: bool,
    /// The faces this frame has joined.
    joined: usize,
    /// Whether an object at rest has yet to carry all the snow it will.
    pub waiting: bool,
}

/// The snow of an object at one turn.
#[derive(Clone)]
struct Kept {
    lies: Lies,
    /// The turn it settled at: an object that has turned since carries it.
    at: Mat3,
    /// How much of it is left.
    left: f32,
    /// How many frames the object has lain at this turn.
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
            turned: if self.at == turn {
                Mat3::IDENTITY
            } else {
                turn * self.at.inverse()
            },
            left: self.left,
        }
    }
}

impl Beds {
    /// A new frame: drops the beds the last one did not use.
    pub fn turn(&mut self) {
        self.settled = false;
        self.joined = 0;
        self.waiting = false;
        self.before = std::mem::take(&mut self.now);
        self.kept
            .retain(|_, k| std::mem::replace(&mut k.used, false));
    }

    /// How instance `k`, a mesh under `turn`, its box `span` across, carries
    /// its snow; `None` for one whose snow a later frame settles.
    /// `dense`: a mesh of too many faces to drape; `flat`: shaded by facet.
    ///
    /// Settling one takes milliseconds, so a frame settles one, and an
    /// object that turns settles once: it carries that snow as it turns,
    /// sheds it as it leans, and settles anew when it has come to rest.
    /// (Settled at every turn, one rolling stone took every frame's.)
    #[allow(clippy::too_many_arguments)]
    pub fn under(
        &mut self,
        k: usize,
        (mesh, revision): (usize, u64),
        data: &MeshData,
        turn: Mat3,
        span: Vec3,
        dense: bool,
        flat: bool,
    ) -> Option<Carried> {
        if turn.determinant() == 0.0 {
            return None;
        }
        let key = (mesh, revision, turn.to_cols_array().map(f32::to_bits), flat);
        self.now.insert(k, key);
        if !self.kept.contains_key(&key)
            && let Some(was) = self.before.get(&k)
            && (was.0, was.1, was.3) == (mesh, revision, flat)
            && let Some(kept) = self.kept.get(was)
        {
            let up = (turn * kept.at.inverse() * Vec3::Y).normalize_or_zero().y;
            let holds = ((up - SHEDS) / (HOLDS - SHEDS)).clamp(0.0, 1.0);
            let kept = Kept {
                left: kept.left.min(holds),
                still: 0,
                used: true,
                ..kept.clone()
            };
            self.kept.insert(key, kept);
        }
        let mut left = 1.0;
        if let Some(kept) = self.kept.get_mut(&key) {
            if !std::mem::replace(&mut kept.used, true) {
                kept.still += 1;
                if kept.at == turn {
                    kept.left = (kept.left + REGROWN).min(1.0);
                }
            }
            self.waiting |= kept.still > 0 && (kept.at != turn || kept.left < 1.0);
            if kept.at == turn || kept.still < REST {
                return Some(kept.carried(turn));
            }
            left = kept.left;
        }
        let faces = data.indices.len() / 3;
        if self.settled || (self.joined > 0 && self.joined + faces > JOINED) {
            self.waiting = true;
            return self.kept.get(&key).map(|kept| kept.carried(turn));
        }
        let mut lies = None;
        if SIZES.contains(&span.x.max(span.z)) {
            let faces = self::faces(data, turn);
            if dense || uneven(&faces) {
                self.settled = true;
                lies = settle(&faces).map(|(bed, low)| Lies::InBed(Arc::new(bed), low));
            }
        }
        let lies = lies.unwrap_or_else(|| {
            self.joined += faces;
            // (Its snow is only the material's.)
            let top = if dense {
                Top::weld(&[])
            } else {
                Top::of(data, turn, flat)
            };
            Lies::OnTop(Arc::new(top))
        });
        let kept = Kept {
            lies,
            at: turn,
            left,
            still: 0,
            used: true,
        };
        let carried = kept.carried(turn);
        self.kept.insert(key, kept);
        Some(carried)
    }
}

fn faces(data: &MeshData, turn: Mat3) -> Vec<[Vec3; 3]> {
    let at = |i: u32| Some(turn * Vec3::from(data.vertices.get(i as usize)?.position));
    let faces = data.indices.as_chunks::<3>().0.iter();
    faces
        .filter_map(|&[a, b, c]| Some([at(a)?, at(b)?, at(c)?]))
        .collect()
}

/// Whether the top is chipped or curved: its upward faces meet at more
/// bends than a box's, a table's or a gable's do.
fn uneven(faces: &[[Vec3; 3]]) -> bool {
    let place = |p: Vec3| (p * 2048.0).round().to_array().map(|v| v as i32);
    let mut edges = HashMap::new();
    let mut bends = 0;
    for &[a, b, c] in faces {
        let n = (b - a).cross(c - a).normalize_or_zero();
        // (Either winding: a mirrored mesh turns its faces over.)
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
    }
    bends >= 8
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
            let snow: Vec<_> = (0..4)
                .map(|k| {
                    let turn = match k {
                        0 => Mat3::from_rotation_x(roll),
                        _ => Mat3::from_rotation_y(k as f32),
                    };
                    beds.under(k, (0, 1), &stone, turn, Vec3::ONE, false, false)
                })
                .collect();
            (snow, beds.waiting)
        };
        let mut roll = 0.0;
        for n in 0..60 {
            roll = 0.03 * n as f32;
            let (snow, waiting) = frame(roll);
            if n >= 4 {
                assert!(!waiting, "frame {n}");
                for (k, snow) in snow.iter().enumerate() {
                    let left = snow.as_ref().expect("snow").left;
                    assert!(k == 0 || left == 1.0, "frame {n}, stone {k}: {left}");
                }
            }
            // It carries its snow along while it hardly leans, and no more
            // once it lies on its side.
            let first = snow[0].as_ref().expect("snow");
            assert!(n > 3 || first.left > 0.99, "frame {n}: {}", first.left);
            assert!(n < 30 || first.left == 0.0, "frame {n}: {}", first.left);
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
        assert!(frames > 1 && snow.left == 1.0 && snow.turned == Mat3::IDENTITY);
    }
}
