//! Drawing in the skin under clothes. A body and what it wears bend alike, not
//! the same: where a joint folds far, skin that lay under the cloth at rest
//! comes out through it. So skin with cloth close over it is drawn in a little
//! at rest. It is drawn in and not cut away, so no hole can open at a collar,
//! a cuff or a hem, and near one it stays where it is.

use super::{Solid, Weights, around, at, normals, tree};
use crate::math::DVec3;
use std::collections::BTreeSet;

/// How far skin is drawn in at most, over the body's height.
const DEPTH: f64 = 0.012;
/// And over how thick the body is there: a gloved finger keeps its bones.
const THICK: f64 = 0.3;
/// Cloth this near the skin, over the height, draws it in fully; from the
/// second on not at all: loose cloth swings clear of what is under it.
const CLOSE: [f64; 2] = [0.015, 0.03];
/// What is further than this over the height hides nothing. In the slot
/// between an arm and the chest the way out is long.
const SEEN: f64 = 0.25;
/// Skin may stand out of the cloth by this over the height even at rest.
const SUNK: f64 = 0.004;
/// The way over the skin from where it shows that stays as it is, and where
/// it is drawn in fully, over the height.
const MARGIN: [f64; 2] = [0.018, 0.04];
/// How much cloth must follow the bones of the skin round about to be worn
/// there: a hand beside a coat is not in it.
const ALIKE: f64 = 0.5;

/// What clothes ask of each of the body's points, both surfaces at rest, in
/// metres and with seams welded.
pub struct Under {
    /// How it moves.
    pub moves: Vec<DVec3>,
    /// Which way is out, and how far it may then go before it meets the cloth
    /// over it: a face or a shape moves the skin and not the clothes.
    pub room: Vec<Option<(DVec3, f64)>>,
}

/// What the clothes worn ask of the body under them.
pub fn drawn_in(
    body: &Solid,
    weights: &[Weights],
    cloth: &Solid,
    cloth_weights: &[Weights],
) -> Under {
    let (low, high) = (body.positions.iter())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.y), b.max(p.y))
        });
    let height = (high - low).max(0.0);
    let skin = normals(&body.positions, &body.triangles);
    let (over, inside) = (tree::Tree::new(cloth), tree::Tree::new(body));
    let mut met = Vec::new();
    let mut first = |t: &tree::Tree<'_>, p: DVec3, way: DVec3, far: f64| {
        t.crossings(p + way * (1e-5 * height), p + way * far, &mut met);
        met.iter()
            .copied()
            .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
            .map(|(t, along)| (t, along * far))
    };
    let around = around(body.positions.len(), &body.triangles);
    // The bones the skin near each point follows.
    let mut bones: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); weights.len()];
    let all: BTreeSet<u32> = weights
        .iter()
        .flat_map(|w| w.pairs().map(|p| p.0))
        .collect();
    for bone in all {
        let follows = |w: &Weights| w.pairs().any(|p| p.0 == bone && p.1 >= 0.25);
        let from = weights.iter().map(follows).collect();
        let way = spread(body, &around, from, MARGIN[1] * height);
        for (bones, way) in bones.iter_mut().zip(way) {
            if way.is_finite() {
                bones.insert(bone);
            }
        }
    }
    let mut room = vec![None; body.positions.len()];
    // How near the cloth over each point is; none where the skin shows.
    let gap: Vec<Option<f64>> = (body.positions.iter().zip(&skin).zip(&bones).zip(&mut room))
        .map(|(((&p, &n), bones), room)| {
            if n == DVec3::ZERO {
                return None;
            }
            let (t, q, far) = over.nearest(p, SEEN * height)?;
            let worn = at(cloth, t, q, |i| cloth_weights[i as usize]);
            let alike: f64 = (worn.pairs())
                .filter(|(b, _)| bones.contains(b))
                .map(|p| p.1)
                .sum();
            if alike < ALIKE {
                return None;
            }
            let sunk = SUNK * height;
            *room = first(&over, p - n * sunk, n, SEEN * height).map(|t| (n, t.1 - sunk));
            let side = n.any_orthonormal_vector();
            let up = n.cross(side);
            // Straight out and half way down to the skin all round, there is
            // cloth, or the body itself: an arm lies against the chest.
            let ways = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b)));
            let hidden = ways.into_iter().all(|(a, b)| {
                let lean = (side * f64::from(a) + up * f64::from(b)).normalize_or_zero();
                let way = (n + lean).normalize();
                first(&over, p - n * sunk, way, SEEN * height).is_some()
                    || first(&inside, p, way, SEEN * height).is_some()
            });
            hidden.then_some(far.sqrt())
        })
        .collect();

    let bare = gap.iter().map(Option::is_none).collect();
    let way = spread(body, &around, bare, MARGIN[1] * height);

    let part = |v: f64, [from, to]: [f64; 2]| {
        let t = ((v / height - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let moves: Vec<DVec3> = (0..gap.len())
        .map(|i| {
            let Some(gap) = gap[i] else {
                return DVec3::ZERO;
            };
            let much = part(way[i], MARGIN) * (1.0 - part(gap, CLOSE));
            if much <= 0.0 {
                return DVec3::ZERO;
            }
            let (p, n) = (body.positions[i], skin[i]);
            let most = DEPTH * height;
            let thick = first(&inside, p, -n, most / THICK).map_or(most, |t| t.1 * THICK);
            n * -(most.min(thick) * much)
        })
        .collect();
    for (room, moved) in room.iter_mut().zip(&moves) {
        if let Some((_, far)) = room {
            *far = (*far + moved.length()).max(0.0);
        }
    }
    Under { moves, room }
}

/// The way over the surface from the points `from`, infinite past `most`.
fn spread(body: &Solid, around: &[Vec<u32>], from: Vec<bool>, most: f64) -> Vec<f64> {
    let mut open: Vec<u32> = (0..from.len() as u32)
        .filter(|&i| from[i as usize])
        .collect();
    let mut way: Vec<f64> = (from.into_iter())
        .map(|f| if f { 0.0 } else { f64::INFINITY })
        .collect();
    while !open.is_empty() {
        let mut next = Vec::new();
        for i in open {
            for &j in &around[i as usize] {
                let step = body.positions[i as usize].distance(body.positions[j as usize]);
                let to = way[i as usize] + step;
                if to < way[j as usize] && to < most {
                    way[j as usize] = to;
                    next.push(j);
                }
            }
        }
        open = next;
    }
    way
}
