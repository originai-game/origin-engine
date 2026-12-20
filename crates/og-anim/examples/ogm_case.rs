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
//! Any further arguments are clips (`og-motion-clip/1`, such as a trained
//! policy's rollouts) checked against the model's skeleton, put on it by
//! joint names when theirs differs, and measured as drawn: their length,
//! travel and turn, the largest joint turn and root speed between frames,
//! and per contact joint how low it goes and how far it slides while its
//! contact says it is down. Then 64 characters are stepped as one batch.
//!
//!     cargo run --release -p og-anim --features motion --example ogm_case -- model.safetensors case-dir [clip.safetensors...]

// A host tool: it reports the step's wall-clock cost.
#![allow(clippy::disallowed_methods)]

use og_anim::motion::ogm::{Clip, File, Lmm, Skeleton, retarget};
use og_anim::motion::read_safetensors;
use og_core::glam::{Quat, Vec3};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, dir, clips @ ..] = &args[..] else {
        eprintln!("usage: ogm_case model.safetensors case-dir [clip.safetensors...]");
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
    for path in clips {
        let File::Clip(clip) = File::parse(&read(path)).expect("a clip") else {
            panic!("{path} is not og-motion-clip/1")
        };
        let same = clip.skeleton == lmm.skeleton && clip.rig == lmm.rig;
        let clip = if same {
            clip
        } else {
            retarget::clip_onto(&clip, &lmm.family, &lmm.rig, &lmm.skeleton)
                .unwrap_or_else(|e| panic!("{path}: {e}"))
        };
        measure(path, &clip, same);
    }
    batch(&lmm, frames, &get("trajectory").data, &get("styles").data);
}

/// A clip as drawn: its frames' joints, and how they move.
fn measure(path: &str, clip: &Clip, same: bool) {
    let dt = 1.0 / clip.fps;
    let frames: Vec<Vec<[f32; 3]>> = (0..clip.frames)
        .map(|t| forward(&clip.skeleton, clip.root[t], clip.frame(t)))
        .collect();
    let (mut turn, mut speed) = (0.0f32, 0.0f32);
    for t in 1..clip.frames {
        for (a, b) in clip.frame(t - 1).iter().zip(clip.frame(t)) {
            turn = turn.max(Quat::from_array(*a).angle_between(Quat::from_array(*b)));
        }
        let (a, b) = (
            Vec3::from_array(clip.root[t - 1]),
            Vec3::from_array(clip.root[t]),
        );
        speed = speed.max((b - a).length() / dt);
    }
    let first = Vec3::from_array(clip.root[0]);
    let last = Vec3::from_array(clip.root[clip.frames - 1]);
    let heading = |t: usize| {
        let f = Quat::from_array(clip.frame(t)[0])
            * retarget::quat(&clip.skeleton.rest[0]).conjugate()
            * Vec3::Z;
        og_core::math::atan2(f.x, f.z)
    };
    println!(
        "{path}: '{}' {} {} ({}), {} frames, {:.2} s; travel {:.3} m, turn {:.3} rad; max joint turn {:.3} rad/frame, root {:.2} m/s",
        clip.name,
        clip.family,
        clip.rig.name,
        if same {
            "the model's skeleton"
        } else {
            "retargeted onto the model's skeleton"
        },
        clip.frames,
        clip.duration(),
        Vec3::new(last.x - first.x, 0.0, last.z - first.z).length(),
        og_core::math::wrap_angle(heading(clip.frames - 1) - heading(0)),
        turn,
        speed
    );
    let c = clip.rig.contact_joints.len();
    for (k, &j) in clip.rig.contact_joints.iter().enumerate() {
        let (mut low, mut slide, mut down) = (f32::INFINITY, 0.0f32, 0);
        for t in 0..clip.frames {
            if clip.contacts[t * c + k] <= 0.5 {
                continue;
            }
            down += 1;
            low = low.min(frames[t][j][1]);
            if t > 0 && clip.contacts[(t - 1) * c + k] > 0.5 {
                let (a, b) = (frames[t - 1][j], frames[t][j]);
                slide = slide.max(((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt());
            }
        }
        println!(
            "  {:12} down {down:3} frames, lowest {:.3} m, slides up to {:.1} mm a frame",
            clip.skeleton.names[j],
            if down > 0 { low } else { f32::NAN },
            slide * 1e3
        );
    }
}

/// 64 characters stepped one at a time, then as one batch: the same bits, and each's cost.
fn batch(lmm: &Lmm, frames: usize, trajectory: &[f32], styles: &[f32]) {
    let s = lmm.styles();
    let n = 64;
    let starts: Vec<_> = (0..n)
        .map(|i| lmm.start(i as f32, 0.0, 0.1 * i as f64))
        .collect();
    let (mut alone, mut together) = (starts.clone(), starts);
    let steps = frames.min(60);
    let (mut one, mut many) = (0.0, 0.0);
    for t in 0..steps {
        let tr: Vec<[f32; 12]> = (0..n)
            .map(|i| {
                trajectory[((t + i) % frames) * 12..][..12]
                    .try_into()
                    .unwrap()
            })
            .collect();
        let st: Vec<&[f32]> = (0..n)
            .map(|i| &styles[((t + i) % frames) * s..][..s])
            .collect();
        let at = std::time::Instant::now();
        let a: Vec<_> = (0..n)
            .map(|i| lmm.step(&mut alone[i], &tr[i], st[i], true))
            .collect();
        one += at.elapsed().as_secs_f64();
        let at = std::time::Instant::now();
        let mut refs: Vec<_> = together.iter_mut().collect();
        let b = lmm.step_many(&mut refs, &tr, &st, true);
        many += at.elapsed().as_secs_f64();
        assert_eq!(a, b, "a batch is the same bits as each alone");
    }
    let per = |t: f64| t * 1e3 / (steps * n) as f64;
    println!(
        "  {n} characters: {:.3} ms a step each alone, {:.3} ms batched, the same bits",
        per(one),
        per(many)
    );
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
