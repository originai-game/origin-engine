//! Checks a tracking policy as the engine runs it (`ogm::Tracker`, MuJoCo
//! through og-mujoco) against training's reference implementation
//! (`track_rollout.py`):
//!
//! 1. With `trace=`: training's first-clip trace (`obs`, `actions`, `qpos`).
//!    The trace's actions are fed tick by tick; each tick's qpos must be the
//!    trace's bits, and the engine's own observation (and the policy's
//!    action on it) must agree with the trace's.
//! 2. The closed loop: every clip of the reference from its first frame,
//!    the policy acting on the engine's observations, until the clip ends
//!    or the body fails its limits; per clip the seconds tracked and the
//!    mean root and joint errors, as `track_rollout.py` prints them.
//!
//! Run it as:
//!
//!     cargo run --release -p og-anim --features motion --example track_check -- \
//!         scene.xml policy.onnx reference.npz [trace=trace.npz] [json=out.json]

// A host tool: wall-clock cost.
#![allow(clippy::disallowed_methods)]

use og_anim::motion::ogm::reference::arrays;
use og_anim::motion::ogm::track::End;
use og_anim::motion::ogm::{Onnx, Reference, Tracker};
use og_mujoco::{Data, Model};
use serde_json::json;
use std::sync::Arc;

fn read(p: &str) -> Vec<u8> {
    std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| {
        args.iter()
            .find_map(|a| a.strip_prefix(&format!("{k}=")).map(String::from))
    };
    let pos: Vec<&String> = args.iter().filter(|a| !a.contains('=')).collect();
    let [scene, policy, reference] = pos[..] else {
        panic!("usage: track_check scene.xml policy.onnx reference.npz [trace=..] [json=..]");
    };
    let model = Arc::new(Model::from_xml(&read(scene)).unwrap_or_else(|e| panic!("{scene}: {e}")));
    let policy = Onnx::parse(&read(policy)).unwrap_or_else(|e| panic!("{policy}: {e}"));
    let reference =
        Reference::parse(&read(reference)).unwrap_or_else(|e| panic!("{reference}: {e}"));
    let mut tracker = Tracker::new(&model, &policy, &reference).expect("the policy fits");
    let mut data = Data::new(model.clone());
    println!(
        "MuJoCo {} timestep {} s, {} physics steps per action, {} clips, {} frames at {} fps",
        og_mujoco::VERSION,
        model.timestep(),
        tracker.substeps,
        reference.starts.len(),
        reference.frames,
        reference.fps
    );
    let mut report = json!({});
    if let Some(path) = opt("trace") {
        let a = arrays(&read(&path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let get = |n: &str| {
            a.iter()
                .find(|x| x.0 == n)
                .unwrap_or_else(|| panic!("{path} has no {n}"))
        };
        let (obs, actions, qpos) = (get("obs"), get("actions"), get("qpos"));
        let (ticks, no, na, nq) = (qpos.1[0], obs.1[1], actions.1[1], qpos.1[1]);
        tracker.start(&mut data, &reference, 0);
        let (mut first_qpos_diff, mut obs_err, mut act_err) = (None, 0.0f64, 0.0f64);
        for k in 0..ticks {
            let t = tracker.frame + 1;
            let mine = tracker.observe(&data, &reference, t);
            let theirs = &obs.2[k * no..(k + 1) * no];
            for (m, o) in mine.iter().zip(theirs) {
                obs_err = obs_err.max((f64::from(*m) - o).abs());
            }
            let act = policy.run(&mine).expect("the policy runs");
            let given = &actions.2[k * na..(k + 1) * na];
            for (m, g) in act.iter().zip(given) {
                act_err = act_err.max((f64::from(*m) - g).abs());
            }
            tracker.apply(&mut data, &reference, t, given);
            tracker.frame = t;
            if first_qpos_diff.is_none() && data.qpos() != &qpos.2[k * nq..(k + 1) * nq] {
                first_qpos_diff = Some(k);
            }
        }
        let bytes: Vec<u8> = data.qpos().iter().flat_map(|x| x.to_le_bytes()).collect();
        let theirs: Vec<u8> = qpos.2[(ticks - 1) * nq..]
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        println!(
            "trace: {ticks} ticks, qpos {} (first differing tick {:?}); final qpos bits {} the trace's; obs max |Δ| {obs_err:.2e}; actions from the engine's obs max |Δ| {act_err:.2e}",
            if first_qpos_diff.is_none() {
                "bit-identical every tick"
            } else {
                "DIFFERS"
            },
            first_qpos_diff,
            if bytes == theirs {
                "equal"
            } else {
                "differ from"
            },
        );
        report["trace"] = json!({
            "ticks": ticks, "qpos_bit_identical": first_qpos_diff.is_none(),
            "first_differing_tick": first_qpos_diff, "obs_max_abs_diff": obs_err,
            "actions_max_abs_diff": act_err,
        });
    }
    let clock = std::time::Instant::now();
    let mut clips = Vec::new();
    let (mut tracked, mut total) = (0usize, 0usize);
    for c in 0..reference.starts.len() {
        tracker.start(&mut data, &reference, c);
        let frames = reference.clip(c).len() - 1;
        let (mut ticks, mut root, mut joint) = (0usize, Vec::new(), Vec::new());
        loop {
            let tick = tracker.tick(&mut data, &reference, &policy);
            ticks += 1;
            if tick.end == Some(End::Fell) {
                ticks -= 1;
                break;
            }
            root.push(tick.root_error);
            joint.push(tick.joint_error);
            if tick.end == Some(End::Done) {
                break;
            }
        }
        let mean = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
        let done = ticks == frames;
        tracked += ticks;
        total += frames;
        println!(
            "{:28} {:6.1}/{:6.1}s {} root {:?} m joint {:?} rad",
            reference.names[c],
            ticks as f64 / reference.fps,
            frames as f64 / reference.fps,
            if done { "done" } else { "FELL" },
            mean(&root).map(|x| (x * 1000.0).round() / 1000.0),
            mean(&joint).map(|x| (x * 1000.0).round() / 1000.0),
        );
        clips.push(json!({
            "clip": reference.names[c], "seconds": frames as f64 / reference.fps,
            "tracked_seconds": ticks as f64 / reference.fps, "completed": done,
            "root_error_m": mean(&root), "joint_error_rad": mean(&joint),
        }));
    }
    let wall = clock.elapsed().as_secs_f64();
    let completed = clips.iter().filter(|c| c["completed"] == true).count();
    println!(
        "{completed}/{} clips completed, tracked share {:.3}, {:.1} s simulated in {wall:.2} s wall",
        clips.len(),
        tracked as f64 / total as f64,
        total as f64 / reference.fps
    );
    report["clips"] = json!(clips);
    report["summary"] = json!({
        "clips": clips.len(), "completed": completed, "tracked_share": tracked as f64 / total as f64,
        "seconds": total as f64 / reference.fps, "wall_s": wall, "mujoco": og_mujoco::VERSION,
    });
    if let Some(out) = opt("json") {
        std::fs::write(
            &out,
            serde_json::to_string_pretty(&report).expect("json") + "\n",
        )
        .unwrap_or_else(|e| panic!("{out}: {e}"));
    }
}
