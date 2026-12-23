//! Girths as a tape reads them: the hull round a level cut through the skin.
use super::{Girths, Model};
use glam::{DVec2, DVec3};

/// What a tape round the trunk, and one round the left thigh, passes over.
struct Tape {
    trunk: Vec<[u32; 3]>,
    thigh: Vec<[u32; 3]>,
}

impl Tape {
    fn of(m: &Model) -> Self {
        let skin = m.groups.mask("skin_exterior");
        let part: Vec<usize> = m
            .bones
            .iter()
            .map(|b| m.rig_controls[b[0] as usize])
            .collect();
        let held = |test: &dyn Fn(usize) -> bool| {
            m.triangles
                .iter()
                .filter(|t| {
                    t.iter()
                        .all(|&i| m.groups.bits[i as usize] & skin != 0 && test(part[i as usize]))
                })
                .copied()
                .collect()
        };
        let arms = ["left_arm", "right_arm"].map(|n| m.joint(n));
        let thigh = ["left_leg", "left_knee"].map(|n| m.joint(n));
        Self {
            trunk: held(&|j| !arms.iter().any(|&a| m.under(j, a))),
            thigh: held(&|j| thigh.contains(&j)),
        }
    }
}

/// The length of the hull round where `triangles` cross height `y`.
fn girth(positions: &[DVec3], triangles: &[[u32; 3]], y: f64) -> f64 {
    let mut cut = Vec::new();
    for t in triangles {
        let p = t.map(|i| positions[i as usize]);
        for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
            let (da, db) = (a.y - y, b.y - y);
            if da * db < 0.0 {
                let q = a + (b - a) * (da / (da - db));
                cut.push(DVec2::new(q.x, q.z));
            }
        }
    }
    cut.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut around = 0.0;
    // The hull's two sides, each a chain that only turns one way.
    for side in [1.0, -1.0] {
        let mut chain: Vec<DVec2> = Vec::new();
        for &p in &cut {
            while let [.., a, b] = chain[..] {
                if (b - a).perp_dot(p - b) * side > 0.0 {
                    break;
                }
                chain.pop();
            }
            chain.push(p);
        }
        around += chain.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    }
    around
}

/// Reads a shaped body, its own joints saying where each girth lies.
pub(super) fn girths(m: &Model, positions: &[DVec3], joints: &[DVec3]) -> Girths {
    let tape = Tape::of(m);
    let y = |name: &str| joints[m.joint(name)].y;
    let (hip, chest, low, leg) = (y("hips"), y("spine_3"), y("spine_1"), y("left_leg"));
    let along = |from: f64, to: f64, n: u32| {
        (0..n).map(move |i| from + (to - from) * f64::from(i) / f64::from(n - 1))
    };
    let trunk = |y| girth(positions, &tape.trunk, y);
    Girths {
        bust: along(chest - 0.02, chest + 0.09, 6)
            .map(trunk)
            .fold(0.0, f64::max),
        waist: along(low - 0.02, chest - 0.01, 8)
            .map(trunk)
            .fold(f64::INFINITY, f64::min),
        hip: along(hip - 0.12, hip, 7).map(trunk).fold(0.0, f64::max),
        thigh: [0.10, 0.14]
            .map(|d| girth(positions, &tape.thigh, leg - d))
            .into_iter()
            .fold(0.0, f64::max),
    }
}
