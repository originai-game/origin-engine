//! Checks og-anim's `og-embodied/2` runtime against a case og-motion-train
//! wrote: a policy and its case (`obs [N, 15+2A]` already normalised,
//! `target [N, A]` the training's joint targets, rad). Prints the largest
//! difference, the rows run one at a time and as one batch (which must be
//! the same bits), and the step's cost.
//!
//!     cargo run --release -p og-anim --features motion --example embodied_case -- policy.safetensors case.safetensors
//!
//! It also rebuilds each row's input through `Policy::observe` from the
//! row's own fields and reports how far that lands from the row as written:
//! a check of the observation's order and units.

// A host tool: it reports the step's wall-clock cost.
#![allow(clippy::disallowed_methods)]

use og_anim::motion::ogm::{Observation, Policy};
use og_anim::motion::read_safetensors;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [policy, case] = &args[..] else {
        eprintln!("usage: embodied_case policy.safetensors case.safetensors");
        std::process::exit(2);
    };
    let read = |p: &str| std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let p = Policy::parse(&read(policy)).unwrap_or_else(|e| panic!("{policy}: {e}"));
    let (case, _) = read_safetensors(&read(case)).expect("the case");
    let (obs, target) = (&case["obs"], &case["target"]);
    let (n, a, w) = (obs.shape[0], p.actions(), p.inputs());
    assert_eq!(obs.shape, [n, w], "obs is [N, 15+2A]");
    assert_eq!(target.shape, [n, a], "target is [N, A]");
    println!(
        "{policy}: {} policy, h {} m, gait {} Hz, acting at {} Hz, {a} actuators, {n} rows",
        p.family, p.height, p.frequency, p.control_hz
    );
    let start = std::time::Instant::now();
    let alone: Vec<f32> = (0..n)
        .flat_map(|r| p.run(&obs.data[r * w..(r + 1) * w], 1))
        .collect();
    let per_row = start.elapsed().as_secs_f64() * 1e6 / n as f64;
    let batch = p.run(&obs.data, n);
    assert_eq!(alone, batch, "a batch is the same bits as each row alone");
    let (mut worst, mut at) = (0.0f32, (0, 0));
    for r in 0..n {
        for k in 0..a {
            let d = (batch[r * a + k] - target.data[r * a + k]).abs();
            if d > worst {
                (worst, at) = (d, (r, k));
            }
        }
    }
    println!(
        "  target max |Δ| {worst:.3e} rad (row {}, actuator {}); batch = alone; {per_row:.1} µs a row",
        at.0, at.1
    );
    // The rows' own fields, back through observe (units undone).
    let (speed, rate) = ((9.81 * p.height).sqrt(), (9.81 / p.height).sqrt());
    let mut built = Vec::new();
    let mut gap = 0.0f32;
    for r in 0..n {
        let x = &obs.data[r * w..(r + 1) * w];
        let joints = &x[10..10 + a];
        let velocities: Vec<f32> = x[10 + a..10 + 2 * a].iter().map(|v| v * rate).collect();
        let tail = &x[10 + 2 * a..];
        let phase = og_core::math::atan2(tail[3], tail[4]);
        let o = Observation {
            up: [x[0], x[1], x[2]],
            linear_velocity: [x[3] * speed, x[4] * speed, x[5] * speed],
            angular_velocity: [x[6] * rate, x[7] * rate, x[8] * rate],
            root_height: x[9] * p.height,
            joints,
            joint_velocities: &velocities,
            forward_speed: tail[0] * speed,
            yaw_rate: tail[1] * rate,
            jump: tail[2] > 0.5,
            phase,
        };
        built.clear();
        p.observe(&o, &mut built);
        for (b, v) in built.iter().zip(x) {
            gap = gap.max((b - v).abs());
        }
    }
    println!("  observe from the rows' fields: max |Δ| {gap:.3e} against the rows");
}
