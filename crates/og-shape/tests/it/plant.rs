//! What a style's massed crown promises whatever plant grew it.

use glam::DVec3;
use og_core::form::Form;
use og_shape::generators::plant::{Kind, LeafKind, PlantMesh, plant};
use std::collections::BTreeSet;

/// The cells `side` wide that a level's wood and leaves pass through.
fn cells(level: &PlantMesh, side: f64) -> BTreeSet<[i64; 3]> {
    let mut out = BTreeSet::new();
    for m in [&level.wood, &level.leaves] {
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| DVec3::from(m.positions[i as usize].map(f64::from)));
            let n = ((b - a).length().max((c - a).length()) / (0.5 * side)).ceil() as i32;
            for i in 0..=n {
                for j in 0..=n - i {
                    let at = a + ((b - a) * f64::from(i) + (c - a) * f64::from(j)) / f64::from(n);
                    out.insert((at / side).floor().to_array().map(|v| v as i64));
                }
            }
        }
    }
    out
}

#[test]
fn a_massed_crown_hangs_together_on_its_trunk() {
    for kind in [Kind::Oak, Kind::Birch, Kind::Cherry, Kind::Willow] {
        for seed in [2, 7] {
            let (mut p, _) = kind.plant();
            p.seed = seed;
            p.form = Form {
                roundness: 0.5,
                simplicity: 0.85,
                exaggeration: 0.3,
            };
            let grown = plant(&p, 1.0).unwrap();
            let height = (grown.full.leaves.positions.iter()).fold(0.0, |h: f32, p| h.max(p[1]));
            assert!(grown.levels.len() == 1, "{kind:?} {seed}");
            for level in std::iter::once(&grown.full).chain(&grown.levels) {
                assert_eq!(level.leaf_kind, LeafKind::Masses);
                let mut left = cells(level, 0.012 * f64::from(height));
                let all = left.len();
                let mut open = vec![*left.first().unwrap()];
                left.remove(&open[0]);
                while let Some([x, y, z]) = open.pop() {
                    for k in 0..27 {
                        let next = [x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1];
                        if left.remove(&next) {
                            open.push(next);
                        }
                    }
                }
                let apart = left.len() as f64 / all as f64;
                assert!(apart < 0.01, "{kind:?} {seed}: {apart} of it in the air");
            }
        }
    }
}
