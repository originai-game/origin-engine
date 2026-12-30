//! A wall of stone blocks under its own weight.
use og_core::glam::Vec3;
use og_physics::destruction::{
    Bond, Chunk, FractureAsset, Instance, Material, NONE, stress::StressLimits,
};

const LONG: f32 = 8.0;
const HIGH: f32 = 7.2;
const DEEP: f32 = 2.4;
const COURSE: f32 = 0.4;
const BLOCK: f32 = 1.2;
const DENSITY: f32 = 1900.0;
const G: f32 = 9.81;

/// The wall, its blocks in a running bond, standing on the ground.
fn wall() -> FractureAsset {
    let mut a = FractureAsset::default();
    let mut laid: Vec<(usize, f32, f32)> = Vec::new();
    for row in 0..(HIGH / COURSE).round() as usize {
        let mut x = if row % 2 == 0 { 0.0 } else { -BLOCK / 2.0 };
        while x < LONG - 1e-3 {
            let (lo, hi) = (x.max(0.0), (x + BLOCK).min(LONG));
            x += BLOCK;
            let (w, y) = (hi - lo, (row as f32 + 0.5) * COURSE);
            let centroid = Vec3::new((lo + hi) / 2.0 - LONG / 2.0, y, 0.0);
            let side = |i: i32, bit: i32, half: f32| if i & bit == 0 { -half } else { half };
            let (hw, hh, hd) = (w / 2.0, COURSE / 2.0, DEEP / 2.0);
            laid.push((row, lo, hi));
            a.chunks.push(Chunk {
                centroid,
                volume: w * COURSE * DEEP,
                hull: (0..8)
                    .map(|i| Vec3::new(side(i, 1, hw), side(i, 2, hh), side(i, 4, hd)))
                    .collect(),
                parent: NONE,
                anchor_area: if row == 0 { w * DEEP } else { 0.0 },
                anchor_centroid: centroid - Vec3::Y * hh,
                anchor_normal: Vec3::Y,
                ..Default::default()
            });
        }
    }
    a.support = laid.len() as u32;
    let bond = |i: usize, j: usize, centroid: Vec3, normal: Vec3, w: f32| {
        // `w` is the joint's length in the wall's plane; every joint is as
        // deep as the wall.
        Bond {
            a: i as u32,
            b: j as u32,
            centroid,
            normal,
            area: w * DEEP,
            section_axis: normal.cross(Vec3::Z).abs(),
            section_inertia: [w * w * w * DEEP / 12.0, DEEP * DEEP * DEEP * w / 12.0],
            section_reach: [w / 2.0, DEEP / 2.0],
        }
    };
    for i in 0..laid.len() {
        for j in i + 1..laid.len() {
            let ((ri, li, hi), (rj, lj, hj)) = (laid[i], laid[j]);
            let (lo, up) = (li.max(lj), hi.min(hj));
            if rj == ri && (lj - hi).abs() < 1e-3 {
                let at = Vec3::new(hi - LONG / 2.0, a.chunks[i].centroid.y, 0.0);
                a.bonds.push(bond(i, j, at, Vec3::X, COURSE));
            } else if rj == ri + 1 && up - lo > 1e-3 {
                let at = Vec3::new((lo + up) / 2.0 - LONG / 2.0, rj as f32 * COURSE, 0.0);
                a.bonds.push(bond(i, j, at, Vec3::Y, up - lo));
            }
        }
    }
    a
}

fn stone(strength: f32, tension: f32) -> Material {
    Material {
        toughness: 800.0,
        limits: StressLimits::from_strength(strength, 0.7, tension),
        density: DENSITY,
    }
}

/// Solves until nothing more gives way: how many blocks still stand.
fn settle(a: &FractureAsset, inst: &mut Instance, m: &Material) -> usize {
    inst.dirty = true;
    for _ in 0..200 {
        if m.limits.masonry() {
            for c in inst.unsupported(a, &inst.islands(a), Vec3::Y) {
                inst.free(a, c);
            }
        }
        if !inst.dirty {
            break;
        }
        let mut budget = u64::MAX;
        let islands = inst.islands(a);
        inst.stress(a, &islands, &[], -Vec3::Y * G, 1.0, m, 0, &mut budget);
    }
    assert!(!inst.dirty, "it comes to rest");
    let islands = inst.islands(a);
    islands
        .iter()
        .filter(|i| i.anchored)
        .map(|i| i.chunks.len())
        .sum()
}

#[test]
fn a_budget_pause_neither_breaks_a_joint_nor_loses_the_solve_on_restore() {
    let a = wall();
    let mut wall = Instance::new(&a);
    wall.dirty = true;
    wall.free(&a, 32);
    let m = stone(14e3, 0.0);
    let solve = |inst: &mut Instance, mut budget| {
        inst.stress(
            &a,
            &inst.islands(&a),
            &[],
            -Vec3::Y * G,
            1.0,
            &m,
            0,
            &mut budget,
        );
    };
    let mut reference = wall.clone();
    solve(&mut reference, u64::MAX);
    let mut sliced = wall.clone();
    solve(&mut sliced, 30000);
    assert!(sliced.dirty && sliced.impulses.is_empty());
    assert_eq!(sliced.bonds, wall.bonds);
    let mut restored: Instance =
        bincode::deserialize(&bincode::serialize(&sliced).unwrap()).unwrap();
    for _ in 0..100 {
        solve(&mut restored, 30000);
        if !restored.impulses.is_empty() {
            break;
        }
    }
    assert_eq!(restored, reference);
    // Keep hitting a bed joint faster than a solve can finish. The first
    // load must still settle, without rolling back any of the later blows.
    let mut replay = sliced.clone();
    let mut first = None;
    for tick in 1..120 {
        for inst in [&mut sliced, &mut replay] {
            if tick % 3 == 0 {
                inst.bonds[0] *= 0.99;
                inst.dirty = true;
            }
            solve(inst, 30000);
        }
        assert_eq!(sliced, replay);
        replay = bincode::deserialize(&bincode::serialize(&replay).unwrap()).unwrap();
        if first.is_none() && !sliced.impulses.is_empty() {
            assert_eq!(sliced.impulses, reference.impulses);
            assert!(sliced.dirty && sliced.bonds[0] < wall.bonds[0]);
            first = Some(tick);
        }
    }
    assert!(first.is_some_and(|t| t < 30), "first result: {first:?}");
}

#[test]
fn a_walls_bed_joints_carry_the_weight_above_them() {
    let a = wall();
    for tension in [0.0, 0.1, 1.0] {
        let mut inst = Instance::new(&a);
        assert_eq!(settle(&a, &mut inst, &stone(14e3, tension)), a.chunks.len());
        let foot: f32 = inst
            .impulses
            .iter()
            .filter(|i| i.0 == 1)
            .map(|i| -i.2.lin.y)
            .sum();
        let weight = LONG * HIGH * DEEP * DENSITY * G;
        assert!(
            (foot - weight).abs() < 0.01 * weight,
            "{foot} of {weight} N"
        );
        for &(kind, k, force) in inst.impulses.iter().filter(|i| i.0 == 0) {
            let b = &a.bonds[k as usize];
            // ρ g h under what stands on a bed joint; a head joint idles.
            let bears = if b.normal.y > 0.5 {
                DENSITY * G * (HIGH - b.centroid.y)
            } else {
                0.0
            };
            let pressure = -force.lin.dot(b.normal) / b.area;
            let slack = 0.01 * DENSITY * G * HIGH;
            assert!(
                (pressure - bears).abs() < slack,
                "{kind} {k}: {pressure} of {bears} Pa"
            );
            // A plumb wall bends nowhere: M c / I over the joint's length.
            let bend = force.ang.length() * b.section_reach[0] / b.section_inertia[0];
            assert!(bend < slack, "{kind} {k}: bends by {bend} Pa");
        }
    }
}

/// A joint bears thirty times `strength`; the lowest bed joint bears
/// 1900 × 9.81 × 6.8 = 126.7 kPa.
#[test]
fn a_wall_crushes_at_the_strength_its_height_asks() {
    let a = wall();
    let stands = |strength| settle(&a, &mut Instance::new(&a), &stone(strength, 0.1));
    assert_eq!(stands(126.7e3 / 30.0 * 1.05), a.chunks.len());
    assert!(stands(126.7e3 / 30.0 * 0.9) < a.chunks.len() / 2);
}

#[test]
fn a_hole_in_masonry_brings_down_only_what_it_bore() {
    let a = wall();
    let mut inst = Instance::new(&a);
    let hole = |c: &Chunk| c.centroid.x.abs() < 1.2 && (c.centroid.y - 2.0).abs() < 1.4;
    let mut out = 0;
    for (i, c) in a.chunks.iter().enumerate() {
        if hole(c) {
            inst.shattered[i] = true;
            out += 1;
        }
    }
    let stand = settle(&a, &mut inst, &stone(14e3, 0.0));
    let fell = a.chunks.len() - out - stand;
    assert!(
        (1..=4).contains(&fell),
        "{fell} blocks fell round a hole of {out}"
    );
    for i in inst.islands(&a).iter().filter(|i| !i.anchored) {
        for &c in &i.chunks {
            let at = a.chunks[c as usize].centroid;
            assert!(
                at.x.abs() < 1.8 && at.y > 2.0,
                "{at} fell, away from the hole"
            );
        }
    }
}

#[test]
fn a_masonry_foot_redistributes_pressure_or_proves_it_cannot_hold() {
    let a = wall();
    // A gap between two piers can arch; a cantilever beyond one cannot.
    for stands in [true, false] {
        let mut wall = Instance::new(&a);
        for (i, c) in a.chunks.iter().enumerate() {
            let x = c.centroid.x;
            let gap = if stands { x.abs() < 0.8 } else { x > -2. };
            if gap {
                wall.anchors[i] = 0.;
            }
        }
        let islands = wall.islands(&a);
        let solve = |w: &mut Instance, mut budget| {
            w.stress(
                &a,
                &islands,
                &[],
                -Vec3::Y * G,
                1.,
                &stone(if stands { 1e6 } else { 24e3 }, 0.),
                0,
                &mut budget,
            )
        };
        let mut reference = wall.clone();
        let broken = solve(&mut reference, u64::MAX);
        assert_eq!(broken == 0, stands, "{broken} joints broke");
        // Even without the factor links, 600 projections cost more than
        // this entire allowance. A fall here needs an overload witness.
        for _ in 0..20 {
            solve(&mut wall, 16000);
            if !wall.impulses.is_empty() {
                break;
            }
            let restored = bincode::deserialize(&bincode::serialize(&wall).unwrap()).unwrap();
            assert_eq!(wall, restored);
            wall = restored;
        }
        assert!(!wall.impulses.is_empty(), "stands {stands}: unfinished");
        assert_eq!(wall, reference);
    }
}

/// The wall's weight lies over its middle, x = 0: it stands on a foot that
/// reaches past there, and goes over on one that does not.
#[test]
fn a_wall_falls_once_its_weight_is_past_its_foot() {
    let a = wall();
    let stands = |foot: f32| {
        let mut inst = Instance::new(&a);
        for (i, c) in a.chunks.iter().enumerate() {
            if c.centroid.x > foot {
                inst.anchors[i] = 0.0;
            }
        }
        settle(&a, &mut inst, &stone(1e9, 1.0))
    };
    // The foot's last block ends at 0.8 m, then at -1.6 m.
    assert_eq!(stands(0.5), a.chunks.len());
    assert_eq!(stands(-2.0), 0);
}
