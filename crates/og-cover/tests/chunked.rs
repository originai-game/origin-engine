//! Integration tests for [`og_cover::gpu::ChunkedCoverPlan`].

use og_cover::fixed::ONE;
use og_cover::gpu::{ChunkedCoverPlan, MAX_RULES, PASS_DARTS, PASS_EMIT};
use og_cover::grid::{self, Area};
use og_cover::raster::{Rasters, Texels};
use og_cover::rules::{Ground, Moisture, Rule, Water};

struct EmptyTexels;
impl Texels for EmptyTexels {
    fn texel(&self, _raster: u32, _c: u32, _r: u32) -> u32 {
        0
    }
}

fn flat_ground() -> Ground {
    Ground {
        height: None,
        hole: None,
        layers: Vec::new(),
        clearings: Vec::new(),
        water: Water::default(),
        moisture: Moisture::default(),
    }
}

fn make_rule(seed: u32, priority: u32, radius_m: u32, footprint_m: u32, canopy: u32) -> Rule {
    Rule {
        kind: seed as u16,
        seed,
        priority,
        radius: [radius_m * 256, radius_m * 256],
        rounds: 2,
        footprint: footprint_m * 256,
        canopy,
        ..Rule::default()
    }
}

#[test]
fn chunked_cover_plan_12_independent_rules_matches_cpu_place_bit_for_bit() {
    let ground = flat_ground();
    let rules: Vec<Rule> = (0..12u32)
        .map(|i| make_rule(100 + i, 12 - i, 4 + (i % 3), 0, 0))
        .collect();
    let own = Area {
        lo: [0, 0],
        hi: [32 * 256, 32 * 256],
    };
    let area = own.grown(grid::reach(&rules) as i32);

    let plan = ChunkedCoverPlan::new(&ground, &rules, &[], area, own).unwrap();
    assert_eq!(plan.batches.len(), 2);
    assert_eq!(plan.batches[0].context_prefix, 0);
    assert_eq!(plan.batches[0].emitted_rule_indices().len(), MAX_RULES);
    assert_eq!(plan.batches[1].context_prefix, 0);
    assert_eq!(plan.batches[1].emitted_rule_indices().len(), 4);

    // Verify bit-identical placement parity against single-pass CPU `grid::place`.
    let rasters = Rasters {
        table: &[],
        texels: &EmptyTexels,
    };
    let expected = grid::place(&ground, &rules, &rasters, area, own).unwrap();
    let mut combined = Vec::new();
    for batch in &plan.batches {
        let batch_rules: Vec<Rule> = batch
            .rule_indices
            .iter()
            .enumerate()
            .map(|(k, &idx)| {
                let mut r = rules[idx].clone();
                r.priority = (MAX_RULES - k) as u32;
                r
            })
            .collect();
        for mut c in grid::place(&ground, &batch_rules, &rasters, area, own).unwrap() {
            if (c.rule as usize) >= batch.context_prefix {
                c.rule = batch.rule_indices[c.rule as usize] as u32;
                combined.push(c);
            }
        }
    }
    assert!(!expected.is_empty());
    assert_eq!(combined, expected);
}

#[test]
fn chunked_cover_plan_carries_canopy_and_footprint_context_past_max_rules() {
    let ground = flat_ground();
    let mut rules = Vec::new();
    // 3 high-priority canopy trees with footprints (positions 0, 1, 2).
    for i in 0..3u32 {
        rules.push(make_rule(10 + i, 100 - i, 6, 3, ONE / 2));
    }
    // 10 understory species reading canopy shade (positions 3..13), > MAX_RULES total.
    for i in 0..10u32 {
        let mut r = make_rule(200 + i, 50 - i, 3, 0, 0);
        r.shade = Some([0, ONE as i32 / 8, ONE as i32, ONE as i32]);
        rules.push(r);
    }
    let own = Area {
        lo: [0, 0],
        hi: [32 * 256, 32 * 256],
    };
    let area = own.grown(grid::reach(&rules) as i32);

    let plan = ChunkedCoverPlan::new(&ground, &rules, &[], area, own).unwrap();
    assert_eq!(plan.batches.len(), 2);
    assert_eq!(plan.batches[0].context_prefix, 0);
    assert_eq!(
        plan.batches[0].emitted_rule_indices(),
        &[0, 1, 2, 3, 4, 5, 6, 7]
    );
    assert_eq!(plan.batches[1].context_prefix, 3);
    assert_eq!(
        plan.batches[1].rule_indices,
        vec![0, 1, 2, 8, 9, 10, 11, 12]
    );
    assert_eq!(plan.batches[1].emitted_rule_indices(), &[8, 9, 10, 11, 12]);

    // Context prefix rules in batch 1 must NOT schedule PASS_EMIT.
    let batch1_steps = plan.batches[1].steps();
    assert!(
        batch1_steps
            .iter()
            .filter(|s| s.pass == PASS_EMIT)
            .all(|s| s.rule >= 3)
    );
    // Footprint-blocking context rules (0, 1, 2) DO schedule darts+resolve.
    assert!(
        batch1_steps
            .iter()
            .any(|s| s.rule == 0 && s.pass == PASS_DARTS)
    );

    let rasters = Rasters {
        table: &[],
        texels: &EmptyTexels,
    };
    let expected = grid::place(&ground, &rules, &rasters, area, own).unwrap();
    let mut combined = Vec::new();
    for batch in &plan.batches {
        let batch_rules: Vec<Rule> = batch
            .rule_indices
            .iter()
            .enumerate()
            .map(|(k, &idx)| {
                let mut r = rules[idx].clone();
                r.priority = (MAX_RULES - k) as u32;
                r
            })
            .collect();
        for mut c in grid::place(&ground, &batch_rules, &rasters, area, own).unwrap() {
            if (c.rule as usize) >= batch.context_prefix {
                c.rule = batch.rule_indices[c.rule as usize] as u32;
                combined.push(c);
            }
        }
    }
    assert!(!expected.is_empty());
    assert_eq!(combined, expected);
}

#[test]
fn chunked_cover_plan_rejects_impossible_footprint_chain_instead_of_truncating() {
    let ground = flat_ground();
    // 9 rules all carrying footprints: rule 8 depends on all 8 earlier rules -> exceeds MAX_RULES.
    let rules: Vec<Rule> = (0..9u32)
        .map(|i| make_rule(300 + i, 20 - i, 4, 2, 0))
        .collect();
    let area = Area {
        lo: [0, 0],
        hi: [16 * 256, 16 * 256],
    };
    let err = ChunkedCoverPlan::new(&ground, &rules, &[], area, area)
        .err()
        .expect("9 mutually blocking footprint rules must fail explicitly");
    assert!(err.contains("MAX_RULES=8"), "unexpected error: {err}");
}
