//! The kernel's contracts: an area decides its interior as any larger one
//! does (its ground cropped to it), and the GPU places what the CPU does,
//! to the bit.

#![feature(custom_test_frameworks, test)]
#![test_runner(gpu_tests::run)]
use wgpu as gpu_wgpu;
#[path = "../../../tests/gpu.rs"]
mod gpu_tests;

mod scene;

use og_cover::grid::{self, Area};
use scene::Scene;

#[test]
fn areas_whose_margin_covers_the_reach_place_what_one_area_does() {
    let s = Scene::new();
    let reach = grid::reach(&s.rules) as i32 + 4 * 256;
    let whole = Area {
        lo: [-60 * 256, -60 * 256],
        hi: [60 * 256, 60 * 256],
    };
    let key = |c: &grid::Copy| (c.rule, c.z, c.x);
    let mut one =
        grid::place(&s.ground, &s.rules, &s.rasters(), whole.grown(reach), whole).unwrap();
    let mut tiles = Vec::new();
    for tz in 0..3 {
        for tx in 0..3 {
            let step = 40 * 256;
            let own = Area {
                lo: [whole.lo[0] + tx * step, whole.lo[1] + tz * step],
                hi: [whole.lo[0] + (tx + 1) * step, whole.lo[1] + (tz + 1) * step],
            };
            // Each tile's ground cropped to its area decides it alike.
            let area = own.grown(reach);
            tiles.extend(
                grid::place(&s.ground.crop(area), &s.rules, &s.rasters(), area, own).unwrap(),
            );
        }
    }
    one.sort_by_key(key);
    tiles.sort_by_key(key);
    assert!(one.len() > 300, "{} placed", one.len());
    assert!((0..s.rules.len() as u32).all(|r| one.iter().any(|c| c.rule == r)));
    // Edges and clusters shrink some copies.
    assert!(
        one.iter()
            .any(|c| c.edge > 0 && c.edge < og_cover::fixed::ONE)
    );
    assert_eq!(tiles, one);
    for (i, a) in one.iter().enumerate() {
        if let Some(p) = s.rules[a.rule as usize].presence {
            let local = og_cover::rules::presence(&s.ground, &s.rasters(), p.layers, a.x, a.z);
            assert!(
                a.edge <= local,
                "edge spread beyond root habitat: {a:?}, local {local}"
            );
        }
        for b in &one[i + 1..] {
            let least = if a.rule == b.rule {
                a.radius.max(b.radius)
            } else {
                s.rules[a.rule as usize]
                    .footprint
                    .max(s.rules[b.rule as usize].footprint)
            };
            let (dx, dz) = (i64::from(a.x - b.x), i64::from(a.z - b.z));
            assert!(
                dx * dx + dz * dz >= i64::from(least) * i64::from(least),
                "{a:?} and {b:?}"
            );
        }
    }
}

/// Every bit of a rule's seed places, and a seed below 65536 places what it
/// did before the high bits counted (the sum recorded then).
#[test]
fn a_rules_whole_seed_places_and_small_seeds_keep_their_copies() {
    let s = Scene::new();
    let own = Area {
        lo: [-60 * 256, -60 * 256],
        hi: [60 * 256, 60 * 256],
    };
    let placed = |seed: u32| {
        let rules: Vec<_> = s
            .rules
            .iter()
            // Litter came after the sums were.
            .filter(|r| r.fallen.is_none())
            .map(|r| og_cover::rules::Rule { seed, ..r.clone() })
            .collect();
        let area = own.grown(grid::reach(&rules) as i32);
        let copies = grid::place(&s.ground, &rules, &s.rasters(), area, own).unwrap();
        copies.iter().fold(copies.len() as u32, |h, c| {
            [c.rule, c.x as u32, c.z as u32, c.radius, c.edge, c.draw]
                .into_iter()
                .fold(h, og_cover::fixed::mix)
        })
    };
    assert_eq!(
        [0, 7, 65_535].map(placed),
        [3_460_266_579, 1_975_676_018, 3_320_995_957]
    );
    assert_ne!(placed(0x1234_0007), placed(0xabcd_0007));
    assert_ne!(placed(0x1234_0007), placed(7));
}

#[test]
#[ignore = "requires GPU"]
fn the_gpu_places_what_the_cpu_does_to_the_bit() {
    let s = Scene::new();
    let own = Area {
        lo: [-50 * 256, -40 * 256],
        hi: [45 * 256, 55 * 256],
    };
    let area = own.grown(grid::reach(&s.rules) as i32);
    let cpu = grid::place_cells(&s.ground, &s.rules, &s.rasters(), area).unwrap();
    let job = og_cover::gpu::job(&s.ground, &s.rules, &s.table, area, own).unwrap();
    let (cells, copies, shapes) = scene::run_gpu(&s, &job);
    let mut kept = 0;
    for (k, (li, g, want)) in cpu.iter().enumerate() {
        assert_eq!(job.order[k], *li);
        let base = job.gpu.rules[k].place[0] as usize;
        let got = &cells[base..base + g.cells()];
        let differ = want.iter().zip(got).filter(|(a, b)| a != b).count();
        assert_eq!(
            differ,
            0,
            "rule {li}: {differ} of {} cells differ",
            g.cells()
        );
        let seed = grid::rule_seed(&s.rules[*li]);
        for (slot, cell) in want.iter().enumerate() {
            let cpu_copy = grid::owned(g, cell, slot, own, seed);
            let gpu_copy = copies[base + slot];
            match cpu_copy {
                None => assert_eq!(gpu_copy, [0; 4]),
                Some(c) => {
                    kept += 1;
                    assert_eq!(
                        gpu_copy,
                        [c.x as u32, c.z as u32, c.radius | (c.edge << 15), c.draw]
                    );
                    let want = og_cover::copy::shape(&s.rules[*li], &s.ground, &s.rasters(), &c);
                    let got = shapes[base + slot];
                    let near = |a: f32, b: f32| (a - b).abs() <= 1e-4 * (1.0 + a.abs());
                    assert!(near(got[1], want.y), "{got:?} {want:?}");
                    assert!(
                        (0..4).all(|i| near(got[4 + i], want.rotation[i])),
                        "{got:?} {want:?}"
                    );
                    assert!(
                        (0..3).all(|i| near(got[8 + i], want.scale[i])),
                        "{got:?} {want:?}"
                    );
                    let x = (c.x - own.lo[0]) as f32 / 256.0;
                    assert!(near(got[0], x) && near(got[2], (c.z - own.lo[1]) as f32 / 256.0));
                }
            }
        }
    }
    assert!(kept > 200, "{kept} copies");
}
