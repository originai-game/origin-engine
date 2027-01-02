//! What a garment's numbers mean: cloth bends and stretches as a strip of it
//! does in a laboratory, however finely it is divided.
//!
//! Ways this could fail, each caught below: bending that means another
//! stiffness at another spacing; a strip that does not give under a weight, or
//! gives by another amount than its stiffness says; cloth whose triangles lock
//! in the folds it was crumpled into.

use crate::support;

use og_core::cloth::FABRIC_COTTON;
use og_core::glam::Vec3;
use og_core::math::{atan2, cbrt, cos};
use og_physics::*;

const GRAVITY: f32 = 9.81;

/// Is it more than a twentieth from what it should be, or no number?
fn off(is: f32, should: f32) -> bool {
    let by = (is / should - 1.0).abs();
    by.is_nan() || by >= 0.05
}

/// A strip `long` by `wide`, its points `spacing` apart, that runs from the
/// origin along `along`, held up to there and `back` rows behind it.
fn strip(along: Vec3, long: f32, wide: f32, spacing: f32, back: u32) -> GarmentRig {
    let columns = (wide / spacing).round() as u32 + 1;
    let rows = (long / spacing).round() as u32 + back + 1;
    let mut rig = GarmentRig {
        pins_baked: true,
        ..Default::default()
    };
    for r in 0..rows {
        for c in 0..columns {
            let out = (r as f32 - back as f32) * spacing;
            rig.rest
                .push(along * out + Vec3::Z * (c as f32 * spacing - wide * 0.5));
            rig.freedom.push(f32::from(r > back));
            if r + 1 < rows && c + 1 < columns {
                let a = r * columns + c;
                // Diagonals both ways, so that it does not twist.
                rig.triangles.extend(if (r + c) % 2 == 0 {
                    [
                        [a, a + columns, a + 1],
                        [a + 1, a + columns, a + columns + 1],
                    ]
                } else {
                    [
                        [a, a + columns, a + columns + 1],
                        [a, a + columns + 1, a + 1],
                    ]
                });
            }
        }
    }
    rig
}

/// Where the middle of a strip's free end comes to rest.
fn tip(rig: &GarmentRig, garment: Garment) -> Vec3 {
    tip_from(rig, garment, vec![])
}

/// The same, let go at `start` (empty: as it is at rest).
fn tip_from(rig: &GarmentRig, garment: Garment, start: Vec<Vec3>) -> Vec3 {
    let (mut w, p) = support::world(Physics::default(), 5);
    let garment = Garment {
        pin_top: 0.0,
        max_distance: 10.0,
        gust: 0.0,
        damping: 6.0,
        substeps: 16,
        iterations: 24,
        ..garment
    };
    let e = w.spawn((garment,)).unwrap();
    p.set_garment_rig(e, 1, rig.clone()).unwrap();
    let pose = GarmentPose {
        targets: rig.rest.clone(),
        start,
        normals: vec![Vec3::Y; rig.rest.len()],
        scale: 1.0,
        capsules: vec![],
    };
    for _ in 0..300 {
        p.set_garment_pose(e, pose.clone());
        w.step().unwrap();
    }
    let out = |p: &Vec3| p.x.max(-p.y);
    let far = rig.rest.iter().map(out).fold(0.0f32, f32::max);
    let end: Vec<Vec3> = (rig.rest.iter().zip(p.garment_points(e).unwrap().points))
        .filter(|(rest, _)| out(rest) > far - 1e-4)
        .map(|(_, now)| now)
        .collect();
    end.iter().sum::<Vec3>() / end.len() as f32
}

/// The same strip cut across the warp.
fn across(rig: GarmentRig) -> GarmentRig {
    let warp = vec![Vec3::Z; rig.rest.len()];
    GarmentRig { warp, ..rig }
}

/// Peirce's cantilever: a strip pushed over an edge until its tip lies 41.5°
/// below it is twice its bending length, the cube root of its flexural
/// rigidity over its weight.
#[test]
fn a_strip_bends_over_an_edge_as_its_rigidity_says_at_any_spacing() {
    let density = 0.5;
    let mut wrong = Vec::new();
    for (length, spacing, weft) in [
        (0.06f32, 0.02f32, false),
        (0.06, 0.01, false),
        (0.1, 0.02, false),
        (0.1, 0.02, true),
    ] {
        let bending = density * GRAVITY * length * length * length;
        let rig = strip(Vec3::X, 2.0 * length, 0.04, spacing, 2);
        // The other way bends eight times as hard, to twice the length.
        let (rig, bend_warp, bend_weft) = if weft {
            (across(rig), 8.0 * bending, bending)
        } else {
            (rig, bending, 8.0 * bending)
        };
        let garment = Garment {
            density,
            bend_warp,
            bend_weft,
            warp: 5000.0,
            weft: 5000.0,
            shear: 500.0,
            ..Default::default()
        };
        // What an edge bends is the cloth half a spacing to each side of it,
        // so the last held row holds the strip from half a spacing behind it.
        let tip = tip(&rig, garment) + Vec3::X * (spacing * 0.5);
        let angle = atan2(-tip.y, tip.x);
        let long = 2.0 * length + spacing * 0.5;
        let measured = long * cbrt(cos(angle * 0.5) / (8.0 * -tip.y / tip.x));
        let what =
            format!("a bending length of {length} m is {measured} m at {spacing} m, weft {weft}");
        println!("{what}");
        if off(measured, length) {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A strip that hangs by its end stretches under its own weight w by w·L²/2k,
/// and never past what its fabric gives.
#[test]
fn a_strip_stretches_under_its_weight_as_its_stiffness_says() {
    let (density, long, pull) = (1.0, 0.4, 5.0);
    let mut wrong = Vec::new();
    for (stiffness, spacing, weft) in [
        (1500.0f32, 0.04f32, false),
        (1500.0, 0.02, false),
        (4000.0, 0.04, false),
        (4000.0, 0.04, true),
    ] {
        let rig = strip(Vec3::NEG_Y, long, 0.08, spacing, 0);
        let (rig, warp, weft_by) = if weft {
            (across(rig), 3.0 * stiffness, stiffness)
        } else {
            (rig, stiffness, 3.0 * stiffness)
        };
        let garment = Garment {
            density,
            warp,
            weft: weft_by,
            gravity_scale: pull,
            ..Default::default()
        };
        let by = -tip(&rig, garment).y - long;
        let should = density * GRAVITY * pull * long * long / (2.0 * stiffness);
        let what =
            format!("{stiffness} N/m gives {by} m of {should} m at {spacing} m, weft {weft}");
        println!("{what}");
        if off(by, should) {
            wrong.push(what);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let garment = Garment {
        density,
        warp: 20.0,
        max_stretch: 0.1,
        gravity_scale: pull,
        ..Default::default()
    };
    let by = -tip(&strip(Vec3::NEG_Y, long, 0.08, 0.04, 0), garment).y - long;
    assert!(
        (0.05..0.1001).contains(&(by / long)),
        "it gave {}",
        by / long
    );
}

/// The control to the cantilever: cotton bends over 19 mm, which points 5 cm
/// apart cannot show. A strip folds at the edge instead of curving over it, so
/// it hangs nearer the edge than cotton does, by no more than 7 mm in 10 cm.
#[test]
fn points_farther_apart_than_cloth_bends_over_fold_it_at_the_edge() {
    let cotton = || Garment {
        fabric: FABRIC_COTTON,
        ..Default::default()
    };
    let reach = |spacing: f32| tip(&strip(Vec3::X, 0.1, 0.1, spacing, 2), cotton()).x;
    let (fine, coarse) = (reach(0.00625), reach(0.05));
    println!("cotton reaches {fine} m, and {coarse} m with its points 5 cm apart");
    assert!((0.0..0.007).contains(&(fine - coarse)), "{fine} {coarse}");
}

/// Cloth crumpled up by its pins falls open, however far apart its points are.
/// They lie unevenly, as an imported garment's do: of triangles as stiff
/// pressed together as pulled, it stays hung up in its folds.
#[test]
fn crumpled_cloth_falls_open() {
    for spacing in [0.05, 0.03] {
        let mut rig = strip(Vec3::NEG_Y, 0.6, 0.6, spacing, 0);
        // From -1 to 1, another for each point and axis.
        let noise = |i: usize, axis: u32| {
            let h = (i as u32 * 3 + axis + 1).wrapping_mul(0x9e37_79b9);
            ((h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b) >> 16) as f32 / 32768.0 - 1.0
        };
        for (i, p) in rig.rest.iter_mut().enumerate() {
            if p.y < 0.0 {
                *p += Vec3::new(0.0, noise(i, 1), noise(i, 2)) * (0.36 * spacing);
            }
        }
        let crumpled = |(i, p): (usize, &Vec3)| {
            let up = if p.y < -0.25 { -0.5 - p.y } else { p.y };
            Vec3::new(0.0, up, p.z * 0.7) + Vec3::new(noise(i, 3), noise(i, 4), noise(i, 5)) * 0.04
        };
        let start: Vec<Vec3> = rig.rest.iter().enumerate().map(crumpled).collect();
        let garment = Garment {
            fabric: FABRIC_COTTON,
            ..Default::default()
        };
        let fell = tip_from(&rig, garment, start).y;
        println!("at {spacing} m, 0.6 m of crumpled cotton hangs {fell} m down");
        assert!(fell < -0.6, "{fell}");
    }
}
