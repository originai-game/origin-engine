//! Multi-batch GPU cover placement plans (`CoverBatch`, `ChunkedCoverPlan`)
//! supporting more than [`MAX_RULES`] rules while preserving transitive
//! footprint and canopy dependencies.

use super::{Job, MAX_RASTERS, MAX_RULES, PASS_DARTS, PASS_EMIT, PASS_RESOLVE, Step, job};
use crate::grid::{Area, order};
use crate::raster::Raster;
use crate::rules::{Ground, MAX_LAYERS, Rule};

/// One GPU-sized batch (up to [`MAX_RULES`] rules) inside a [`ChunkedCoverPlan`].
pub struct CoverBatch {
    /// The uploadable GPU job for this batch.
    pub job: Job,
    /// Original caller rule indices in `rules` corresponding 1:1 with `job.order` slots.
    pub rule_indices: Vec<usize>,
    /// Number of leading slots in `job` carried solely as prior footprint/canopy
    /// context from earlier batches (already emitted earlier).
    pub context_prefix: usize,
}

impl CoverBatch {
    /// Dispatches for this batch: leading context rules run darts+resolve only
    /// when needed for footprint blocking (never emit), and owned rules
    /// `context_prefix..` run darts+resolve+emit.
    pub fn steps(&self) -> Vec<Step> {
        let mut out = Vec::new();
        let any_owned_footprint = self.job.gpu.rules[self.context_prefix..self.job.grids.len()]
            .iter()
            .any(|r| r.rules[0] > 0);
        for (k, g) in self.job.grids.iter().enumerate() {
            let is_context = k < self.context_prefix;
            let rule_footprint = self.job.gpu.rules[k].rules[0] > 0;
            if is_context && !rule_footprint && !any_owned_footprint {
                // Pure canopy context: `cover_rule` evaluates canopy analytically
                // from `cover_job.rules[k]` without reading `cover_cells`.
                continue;
            }
            let cells = g.cells() as u32;
            for round in 0..self.job.gpu.rules[k].ident[3] {
                for pass in [PASS_DARTS, PASS_RESOLVE] {
                    out.push(Step {
                        rule: k as u32,
                        round,
                        pass,
                        cells,
                    });
                }
            }
            if !is_context {
                out.push(Step {
                    rule: k as u32,
                    round: 0,
                    pass: PASS_EMIT,
                    cells,
                });
            }
        }
        out
    }

    /// Original caller rule indices emitted by this batch (excluding `context_prefix`).
    pub fn emitted_rule_indices(&self) -> &[usize] {
        &self.rule_indices[self.context_prefix..]
    }
}

/// Multi-batch GPU placement plan supporting more than [`MAX_RULES`] (8) rules
/// by deterministically chunking rules in placement order (`grid::order`) while
/// carrying transitive footprint/canopy dependencies as non-emitted leading
/// context slots in subsequent batches.
pub struct ChunkedCoverPlan {
    pub batches: Vec<CoverBatch>,
    /// Full placement order across all input rules (`grid::order(rules)`).
    pub order: Vec<usize>,
}

impl ChunkedCoverPlan {
    /// Builds a deterministic multi-batch plan for `rules` over `area`/`own`.
    /// Each batch fits within [`MAX_RULES`] and preserves exact CPU/GPU parity
    /// with [`crate::grid::place`].
    pub fn new(
        ground: &Ground,
        rules: &[Rule],
        table: &[Raster],
        area: Area,
        own: Area,
    ) -> Result<Self, String> {
        if table.len() > MAX_RASTERS || ground.layers.len() > MAX_LAYERS {
            return Err(format!(
                "a GPU placement takes up to {MAX_RASTERS} rasters and {MAX_LAYERS} layers"
            ));
        }
        let full_order = order(rules);
        if full_order.is_empty() {
            return Ok(Self {
                batches: Vec::new(),
                order: full_order,
            });
        }
        if full_order.len() <= MAX_RULES {
            let j = job(ground, rules, table, area, own)?;
            let rule_indices = j.order.clone();
            return Ok(Self {
                batches: vec![CoverBatch {
                    job: j,
                    rule_indices,
                    context_prefix: 0,
                }],
                order: full_order,
            });
        }

        // Compute transitive dependency closure in placement order:
        // - `footprint > 0` checks `max(self.footprint, earlier.footprint) > 0`
        //   against all earlier rules `0..p`.
        // - `footprint == 0` checks earlier rules with `footprint > 0`.
        // - `shade.is_some() || moisture.is_some()` reads earlier rules with
        //   `canopy > 0`.
        let n = full_order.len();
        let mut deps: Vec<Vec<usize>> = vec![Vec::new(); n];
        for p in 0..n {
            let r = &rules[full_order[p]];
            let reads_canopy = r.shade.is_some() || r.moisture.is_some();
            let mut set = vec![false; p];
            for q in 0..p {
                let earlier = &rules[full_order[q]];
                let direct = r.footprint > 0
                    || earlier.footprint > 0
                    || (reads_canopy && earlier.canopy > 0);
                if direct {
                    set[q] = true;
                    for &tr in &deps[q] {
                        set[tr] = true;
                    }
                }
            }
            deps[p] = (0..p).filter(|&q| set[q]).collect();
        }

        let mut batches = Vec::new();
        let mut start = 0usize;
        while start < n {
            // Find the largest contiguous slice `start..end` whose union of
            // external context dependencies plus `end - start` fits in MAX_RULES.
            let mut best_end = start;
            let mut best_context: Vec<usize> = Vec::new();
            let mut union_mask = vec![false; n];
            for end in (start + 1)..=n {
                let p = end - 1;
                for &d in &deps[p] {
                    if d < start {
                        union_mask[d] = true;
                    }
                }
                let context_count = union_mask[..start].iter().filter(|&&b| b).count();
                let owned_count = end - start;
                if context_count + owned_count <= MAX_RULES {
                    best_end = end;
                    best_context = (0..start).filter(|&q| union_mask[q]).collect();
                } else {
                    break;
                }
            }
            if best_end == start {
                let req = deps[start].len();
                return Err(format!(
                    "rule {} requires {req} prior context rules, leaving no room inside MAX_RULES={MAX_RULES}",
                    full_order[start]
                ));
            }

            let context_prefix = best_context.len();
            let mut batch_order_pos = Vec::with_capacity(context_prefix + (best_end - start));
            batch_order_pos.extend_from_slice(&best_context);
            batch_order_pos.extend(start..best_end);

            let mut batch_rules = Vec::with_capacity(batch_order_pos.len());
            let mut rule_indices = Vec::with_capacity(batch_order_pos.len());
            for (slot_idx, &pos) in batch_order_pos.iter().enumerate() {
                let orig_idx = full_order[pos];
                let mut r = rules[orig_idx].clone();
                // Pin priority strictly descending by slot_idx so `job()` keeps
                // the exact global placement order inside this batch.
                r.priority = (MAX_RULES - slot_idx) as u32;
                batch_rules.push(r);
                rule_indices.push(orig_idx);
            }

            let j = job(ground, &batch_rules, table, area, own)?;
            debug_assert_eq!(j.order, (0..batch_rules.len()).collect::<Vec<_>>());
            batches.push(CoverBatch {
                job: j,
                rule_indices,
                context_prefix,
            });
            start = best_end;
        }

        Ok(Self {
            batches,
            order: full_order,
        })
    }
}
