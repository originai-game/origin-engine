//! Gameplay contracts and matched policy comparisons. No preferences are
//! inferred from the game's genre or from how often a policy wins.
use super::{ExperimentReq, Policy, SeedRunOutcome, VariantSummary};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Gameplay {
    /// Stop at the first sample meeting this threshold, including the anchor.
    pub goal: Goal,
    /// Numeric facts.* or probe path. A new high resets the stall clock.
    pub progress: String,
    pub max_stall_ticks: Option<u32>,
    pub risk: Option<Risk>,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Goal {
    pub target: String,
    pub at_least: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Risk {
    /// Each completed tick below this threshold counts as exposed.
    pub target: String,
    pub below: f64,
    /// Consecutive safe samples required to confirm recovery (default 1).
    pub stable_ticks: Option<std::num::NonZeroU32>,
    pub max_ticks: Option<u32>,
    /// No exposure or insufficient follow-up leaves this criterion unclear.
    pub max_recovery_ticks: Option<u32>,
}

fn access(policy: &Policy) -> &'static str {
    if !policy.instrument.is_empty()
        || policy
            .feedback
            .as_ref()
            .is_some_and(|f| !f.target.starts_with("facts."))
    {
        "instrument"
    } else if policy.feedback.is_some() {
        "facts"
    } else {
        "tape"
    }
}

// Compare duration only between finishers. For two misses, compare their
// high-water gains over the same time budget. Never break ties by name.
fn compare(a: &SeedRunOutcome, b: &SeedRunOutcome) -> &'static str {
    if !a.ok || !b.ok {
        return "unavailable";
    }
    let reached = |s: &SeedRunOutcome| s.booleans["gameplay.reached"];
    let performance = match (reached(a), reached(b)) {
        (true, true) => {
            b.numeric["gameplay.finishTicks"].total_cmp(&a.numeric["gameplay.finishTicks"])
        }
        (false, false) => a.numeric["gameplay.progress"].total_cmp(&b.numeric["gameplay.progress"]),
        (x, y) => x.cmp(&y),
    };
    let risk = b
        .numeric
        .get("gameplay.riskTicks")
        .partial_cmp(&a.numeric.get("gameplay.riskTicks"))
        .unwrap();
    use Ordering::*;
    match (performance, risk) {
        (Equal, Equal) => "tie",
        (Less, Greater) | (Greater, Less) => "tradeoff",
        (Greater, _) | (_, Greater) => "left",
        _ => "right",
    }
}

// Only group isolated key interventions. Listing the tested ticks avoids
// assuming a continuous window between two successful probes.
fn timing(req: &ExperimentReq, block: &[VariantSummary], policy: &Policy) -> Vec<Value> {
    let plain = |v: &super::VariantSpec| {
        v.commands.is_none() && v.table_patches.is_empty() && v.sets.is_empty()
    };
    if !plain(&req.variants[0]) || req.variants[0].decision.is_some() {
        return Vec::new();
    }
    let mut groups = BTreeMap::new();
    for (spec, variant) in req.variants.iter().zip(block) {
        let Some(step) = &spec.decision else { continue };
        if !plain(spec) {
            continue;
        }
        for (base, run) in block[0].seeds.iter().zip(&variant.seeds) {
            let samples = groups
                .entry((&step.key, step.down, run.seed))
                .or_insert_with(BTreeMap::new);
            let outcome = if !base.ok || !run.ok {
                "unavailable"
            } else if run.booleans["gameplay.reached"] {
                "reached"
            } else {
                "missed"
            };
            samples
                .entry(outcome)
                .or_insert_with(Vec::new)
                .push(step.tick);
        }
    }
    groups
        .into_iter()
        .map(|((key, down, seed), mut samples)| {
            for ticks in samples.values_mut() {
                ticks.sort_unstable();
                ticks.dedup();
            }
            json!({"policy":policy.name,"seed":seed,"key":key,"down":down,"ticks":samples})
        })
        .collect()
}

pub(super) fn report(req: &ExperimentReq, variants: &[VariantSummary]) -> Value {
    let width = req.variants.len();
    let mut results = Vec::new();
    let mut comparisons = Vec::new();
    let mut decisions = Vec::new();
    for (i, policy) in req.policies.iter().enumerate() {
        let block = &variants[i * width..(i + 1) * width];
        decisions.extend(timing(req, block, policy));
        for (j, v) in block.iter().enumerate() {
            let mut missed = Vec::new();
            let mut unclear = Vec::new();
            let mut lost = Vec::new();
            let mut gained = Vec::new();
            for (base, run) in block[0].seeds.iter().zip(&v.seeds) {
                let g = &run.evidence["gameplay"];
                match g["outcome"].as_str().filter(|_| run.ok) {
                    Some("met") => {}
                    Some("missed") => missed.push(json!({"seed":run.seed,"criteria":g["missed"]})),
                    _ => unclear.push(run.seed),
                }
                if j > 0 && base.ok && run.ok {
                    match (
                        base.booleans["gameplay.reached"],
                        run.booleans["gameplay.reached"],
                    ) {
                        (true, false) => lost.push(run.seed),
                        (false, true) => gained.push(run.seed),
                        _ => {}
                    }
                }
            }
            let outcome = if !missed.is_empty() {
                "missed"
            } else if !unclear.is_empty() {
                "unclear"
            } else {
                "met"
            };
            results.push(json!({
                "policy":policy.name, "access":access(policy), "variant":v.name,
                "attempted":v.runs, "observed":v.succeeded, "paired":v.paired,
                "reached":v.booleans.get("gameplay.reached").map(|s|s.true_count),
                "outcome":outcome, "missed":missed, "unclearSeeds":unclear,
                "lostGoalSeeds":lost, "gainedGoalSeeds":gained
            }));
            for (k, other) in req.policies[..i].iter().enumerate() {
                if access(other) != access(policy) {
                    continue;
                }
                let left = &variants[k * width + j];
                let mut buckets = BTreeMap::new();
                let mut reversals = Vec::new();
                for (s, (a, b)) in left.seeds.iter().zip(&v.seeds).enumerate() {
                    let result = compare(a, b);
                    buckets.entry(result).or_insert_with(Vec::new).push(a.seed);
                    if j > 0 {
                        let baseline = compare(&variants[k * width].seeds[s], &block[0].seeds[s]);
                        if matches!((baseline, result), ("left", "right") | ("right", "left")) {
                            reversals.push(a.seed);
                        }
                    }
                }
                comparisons.push(
                    json!({"variant":v.name,"left":other.name,"right":policy.name,"seeds":buckets,"reversedSeeds":reversals}),
                );
            }
        }
    }
    json!({"results":results,"comparisons":comparisons,"decisionTiming":decisions})
}
