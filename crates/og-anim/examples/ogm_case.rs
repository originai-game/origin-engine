//! Checks og-anim's `og-lmm/1` runtime and its file readers against a case
//! og-motion-train's `ogm/lmm_reference.py` wrote: a model, and beside the
//! case its family's `rig.safetensors` (`og-rig/1`) and `clip.safetensors`
//! (`og-motion-clip/1`, the case's frames as a clip).
//!
//! A case (`case.safetensors`) holds the inputs of `T` steps from the idle
//! seed at the origin, FootLock on (`trajectory [T,12]`, `styles [T,S]`),
//! and what the reference answered (`world_pos [T,J,3]`, `world_rot
//! [T,J,3,3]`, `root_vel [T,3]`, `root_xz [T,2]`, `root_yaw [T]`,
//! `contacts [T,C]`). Prints the largest differences, and the clip's
//! forward kinematics against the case's positions.
//!
//!     cargo run --release -p og-anim --features motion --example ogm_case -- model.safetensors case-dir

// A host tool: it reports the step's wall-clock cost.
#![allow(clippy::disallowed_methods)]

use og_anim::motion::ogm::{File, Skeleton};
use og_anim::motion::read_safetensors;
use og_core::glam::{Quat, Vec3};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, dir] = &args[..] else {
        eprintln!("usage: ogm_case model.safetensors case-dir");
        std::process::exit(2);
    };
    let read = |p: &str| std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let File::Model(lmm) = File::parse(&read(model)).expect("the model") else {
        panic!("{model} is not og-lmm/1")
    };
    let (case, _) = read_safetensors(&read(&format!("{dir}/case.safetensors"))).expect("the case");
    let get = |k: &str| &case[k];
    let frames = get("trajectory").shape[0];
    let j = lmm.skeleton.len();
    let s = lmm.styles();
    let c = lmm.rig.contact_joints.len();
    println!(
        "{model}: family {}, rig {}, {j} joints, {s} styles, {c} contacts, {frames} frames",
        lmm.family, lmm.rig.name
    );
    let mut state = lmm.start(0.0, 0.0, 0.0);
    let mut worst = [0.0f64; 6];
    let mut at = [0usize; 6];
    let names = [
        "world_pos",
        "world_rot",
        "root_vel",
        "root_xz",
        "root_yaw",
        "contacts",
    ];
    let start = std::time::Instant::now();
    for t in 0..frames {
        let trajectory: [f32; 12] = get("trajectory").data[t * 12..t * 12 + 12]
            .try_into()
            .unwrap();
        let style = &get("styles").data[t * s..(t + 1) * s];
        let step = lmm.step(&mut state, &trajectory, style, true);
        let pos: Vec<f32> = step.world_pos.iter().flatten().copied().collect();
        let rot: Vec<f32> = step.world_rot.iter().flatten().flatten().copied().collect();
        let mine: [Vec<f32>; 6] = [
            pos,
            rot,
            step.root_vel.to_vec(),
            step.root_xz.to_vec(),
            vec![step.root_yaw as f32],
            step.contacts.clone(),
        ];
        for (k, (name, v)) in names.iter().zip(&mine).enumerate() {
            let per = v.len();
            let want = &get(name).data[t * per..(t + 1) * per];
            let d = v
                .iter()
                .zip(want)
                .map(|(a, b)| f64::from((a - b).abs()))
                .fold(0.0, f64::max);
            if d > worst[k] {
                (worst[k], at[k]) = (d, t);
            }
        }
    }
    let per_step = start.elapsed().as_secs_f64() * 1e3 / frames as f64;
    for (k, name) in names.iter().enumerate() {
        println!("  {name:9} max |Δ| {:.3e} (frame {})", worst[k], at[k]);
    }
    println!("  {per_step:.3} ms a step");

    for (what, file) in [("rig", "rig"), ("clip", "clip")] {
        let parsed = File::parse(&read(&format!("{dir}/{file}.safetensors"))).expect(what);
        let same = parsed.skeleton() == &lmm.skeleton && parsed.rig() == &lmm.rig;
        println!(
            "  {what}: {} ({}), skeleton and rig equal the model's: {same}",
            parsed.format(),
            parsed.family()
        );
        if let File::Clip(clip) = parsed {
            let mut fk = 0.0f32;
            for t in 0..clip.frames.min(frames) {
                let pos = forward(&clip.skeleton, clip.root[t], clip.frame(t));
                let want = &get("world_pos").data[t * j * 3..(t + 1) * j * 3];
                for (p, w) in pos.iter().flatten().zip(want) {
                    fk = fk.max((p - w).abs());
                }
            }
            println!(
                "  clip '{}' ({}), {} frames at {} fps: forward kinematics vs the case's world_pos max |Δ| {fk:.3e}",
                clip.name, clip.category, clip.frames, clip.fps
            );
        }
    }
}

/// The clip's world positions: the root at `root`, every other joint at
/// its parent's position plus the parent's rotation of its offset.
fn forward(skeleton: &Skeleton, root: [f32; 3], local: &[[f32; 4]]) -> Vec<[f32; 3]> {
    let n = skeleton.len();
    let mut pos = vec![Vec3::ZERO; n];
    let mut rot = vec![Quat::IDENTITY; n];
    for k in 0..n {
        let q = Quat::from_array(local[k]);
        match skeleton.parents[k] {
            -1 => (pos[k], rot[k]) = (Vec3::from_array(root), q),
            p => {
                let p = p as usize;
                rot[k] = rot[p] * q;
                pos[k] = pos[p] + rot[p] * Vec3::from_array(skeleton.offsets[k]);
            }
        }
    }
    pos.iter().map(|p| p.to_array()).collect()
}
