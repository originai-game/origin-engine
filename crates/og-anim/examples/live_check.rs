//! Compare a private live_reference.py handoff (directory argument) with
//! the generator alone and the input-driven MuJoCo loop. With --stepwise
//! restore the previous physics state and action before each step so small
//! inference differences cannot accumulate through contact.
//! With --falls check trace_falls.npz, including the motor targets while
//! the policy is paused during recovery.
#![allow(clippy::disallowed_methods)]
use og_anim::motion::ogm::{
    Onnx,
    live::{Gait, Generator, Input, Live, Source},
    reference::arrays,
};
use og_mujoco::{Data, Model};
use std::{path::PathBuf, sync::Arc, time::Instant};

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("live_check handoff-dir"));
    let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let scene = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .find(|e| e.path().extension().is_some_and(|s| s == "xml"))
        .unwrap();
    let model = Arc::new(Model::from_xml(&std::fs::read(scene.path()).unwrap()).unwrap());
    let source = Source::parse(&read("generator.npz")).unwrap();
    let falls = std::env::args().any(|s| s == "--falls");
    if falls || dir.join("trace.npz").exists() {
        if falls || dir.join("policy.onnx").exists() {
            return closed_loop(
                &source,
                model,
                &Onnx::parse(&read("policy.onnx")).unwrap(),
                &read(if falls {
                    "trace_falls.npz"
                } else {
                    "trace.npz"
                }),
                falls,
            );
        }
        let Source::Live(db) = source else {
            panic!("expected generator")
        };
        let initial = if dir.join("manifest.json").exists() {
            let manifest: serde_json::Value =
                serde_json::from_slice(&read("manifest.json")).unwrap();
            manifest["start"].as_u64().map(|i| i as usize)
        } else {
            None
        };
        let generator = match initial {
            Some(i) => Generator::at(db.clone(), i),
            None => Generator::new(db.clone()),
        };
        return trace(generator, db.joints, model, &read("trace.npz"));
    }
    let policy = Onnx::parse(&read("policy.onnx")).unwrap();
    let mut tracker = source.tracker(&model, &policy).unwrap();
    let Source::Live(db) = source else {
        panic!("expected generator")
    };
    let mut g = Generator::new(db.clone());
    let stream = arrays(&read("stream.npz")).unwrap();
    let live = arrays(&read("live.npz")).unwrap();
    let get = |key: &str| &stream.iter().find(|a| a.0 == key).unwrap().2;
    assert_eq!(get("velocity").len(), 2 * get("facing").len());
    let inputs: Vec<_> = get("velocity")
        .as_chunks::<2>()
        .0
        .iter()
        .zip(get("facing"))
        .map(|(v, &facing)| Input {
            gait: Gait::Unrestricted,
            velocity: glam::DVec2::from_slice(v),
            facing,
            ..Default::default()
        })
        .collect();
    let n = db.joints + 7;
    let error = |pose: &[f64], rows: &[f64], k: usize| {
        pose.iter()
            .zip(&rows[k * n..(k + 1) * n])
            .map(|(a, b)| {
                assert!(a.is_finite());
                (a - b).abs()
            })
            .fold(0., f64::max)
    };
    let mut mismatch = 0;
    assert_eq!(g.frame(), get("start")[0] as usize);
    let mut max = error(&g.pose(), get("qpos"), 0);
    let mut searches = vec![];
    for (t, &cmd) in inputs.iter().enumerate() {
        let start = Instant::now();
        g.step(cmd);
        if t % 6 == 0 {
            searches.push(start.elapsed().as_secs_f64() * 1000.);
        }
        let want = get("frame")[t + 1] as usize;
        if want != g.frame() {
            if mismatch == 0 {
                println!("first mismatch {}: {} vs {want}", t + 1, g.frame());
            }
            mismatch += 1;
        }
        max = max.max(error(&g.pose(), get("qpos"), t + 1));
    }
    let timing = |mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        println!(
            "mean {:.3} p95 {:.3} p99 {:.3} max {:.3} ms",
            times.iter().sum::<f64>() / times.len() as f64,
            times[times.len() * 95 / 100],
            times[times.len() * 99 / 100],
            times.last().unwrap()
        );
    };
    print!(
        "stream {} steps, {mismatch} mismatches, max error {max:e}, search: ",
        inputs.len()
    );
    timing(searches);
    let mut data = Data::new(model);
    let mut run = Live::start(db, &mut data, &mut tracker, inputs[0]);
    let reference = &live.iter().find(|a| a.0 == "reference").unwrap().2;
    let physics = &live.iter().find(|a| a.0 == "physics").unwrap().2;
    let mut target = error(run.current(), reference, 0);
    let mut actual = 0f64;
    let mut falls = vec![];
    let mut times = vec![];
    let mut roots = 0.;
    let mut joints = 0.;
    let mut mae = 0.;
    for (t, &cmd) in inputs.iter().enumerate() {
        let start = Instant::now();
        let tick = run.tick(&mut data, &mut tracker, &policy, cmd);
        times.push(start.elapsed().as_secs_f64() * 1000.);
        if tick.end.is_some() {
            falls.push(t);
        }
        roots += tick.root_error;
        joints += tick.joint_error;
        target = target.max(error(run.current(), reference, t + 1));
        actual = actual.max(error(data.qpos(), physics, t));
        mae += data
            .qpos()
            .iter()
            .zip(&physics[t * n..])
            .map(|(a, b)| (a - b).abs())
            .sum::<f64>();
    }
    let len = inputs.len() as f64;
    print!(
        "live max reference {target:e}, physics max {actual:e}, MAE {:.3e}, root {:.5} m joints {:.5} rad falls {falls:?}, full tick: ",
        mae / (len * n as f64),
        roots / len,
        joints / len
    );
    timing(times);
    assert!(mismatch == 0 && max < 1e-4 && target < 1e-4 && actual < 1e-3 && falls.is_empty());

    // A fall resets the physics onto the committed pose, not the start
    // of the database. The generator clock must keep advancing.
    data.qpos_mut()[2] += 3.;
    data.forward();
    let fall = run.tick(&mut data, &mut tracker, &policy, Input::default());
    assert_eq!(fall.end, Some(og_anim::motion::ogm::track::End::Fell));
    assert_eq!(data.qpos(), run.current());
    assert!(tracker.last.iter().all(|&x| x == 0.));
    let next = run.tick(&mut data, &mut tracker, &policy, Input::default());
    assert_eq!(next.frame, inputs.len() + 2);
    assert_eq!(next.end, None);
}

fn closed_loop(
    source: &Source,
    model: Arc<Model>,
    policy: &Onnx,
    bytes: &[u8],
    check_motors: bool,
) {
    let stepwise = std::env::args().any(|s| s == "--stepwise");
    let Source::Live(db) = source else {
        panic!("expected generator")
    };
    let rows = arrays(bytes).unwrap();
    let mut matched = true;
    let seeds: Vec<_> = rows
        .iter()
        .filter_map(|a| a.0.strip_prefix("velocity_"))
        .collect();
    assert!(!seeds.is_empty());
    for seed in seeds {
        let get = |key: &str| {
            let name = format!("{key}_{seed}");
            &rows.iter().find(|a| a.0 == name).unwrap().2
        };
        let (velocity, facing, crouch, jump, push) = (
            get("velocity"),
            get("facing"),
            get("crouch"),
            get("jump"),
            get("push"),
        );
        let input = |t: usize| Input {
            gait: Gait::Unrestricted,
            velocity: glam::DVec2::from_slice(&velocity[t * 2..]),
            facing: facing[t],
            crouch: crouch[t] != 0.,
            jump: jump[t] != 0.,
        };
        let mut tracker = source.tracker(&model, policy).unwrap();
        let mut data = Data::new(model.clone());
        let mut live = Live::start(db.clone(), &mut data, &mut tracker, input(0));
        let error = |a: &[f64], b: &[f64]| {
            assert_eq!(a.len(), b.len());
            a.iter()
                .zip(b)
                .map(|(x, y)| {
                    assert!(x.is_finite());
                    (x - y).abs()
                })
                .fold(0., f64::max)
        };
        println!(
            "{seed} start {} {}",
            error(data.qpos(), get("start_qpos")),
            error(data.qvel(), get("start_qvel"))
        );
        let mut max = [0f64; 4];
        let mut joint = 0f64;
        let mut root = 0f64;
        let mut ctrl = 0f64;
        let controls = check_motors.then(|| get("ctrl"));
        let mut discrete = [0usize; 5];
        let mut mismatches = 0;
        let mut recoveries = vec![];
        let mut falls = 0;
        let mut rises = 0;
        let mut upright = 0;
        let mut before_push = [0f64; 4];
        let first_push = push
            .as_chunks::<2>()
            .0
            .iter()
            .position(|&v| v != [0., 0.])
            .unwrap_or(facing.len());
        let mut times = Vec::new();
        for t in 0..facing.len() {
            if stepwise && t == 0 {
                data.qpos_mut().copy_from_slice(get("start_qpos"));
                data.qvel_mut().copy_from_slice(get("start_qvel"));
                data.forward();
            } else if stepwise {
                for (key, dst) in [
                    ("qpos", data.qpos_mut()),
                    ("action", tracker.last.as_mut_slice()),
                ] {
                    let n = dst.len();
                    dst.copy_from_slice(&get(key)[(t - 1) * n..t * n]);
                }
                let n = data.qvel().len();
                data.qvel_mut()
                    .copy_from_slice(&get("qvel")[(t - 1) * n..t * n]);
                data.forward();
            }
            for j in 0..2 {
                data.qvel_mut()[j] += push[t * 2 + j];
            }
            let start = Instant::now();
            let result = live.tick(&mut data, &mut tracker, policy, input(t));
            times.push(start.elapsed().as_secs_f64() * 1000.);
            let (frame, mode, settling, failed) = live.status();
            let recover = result.end == Some(og_anim::motion::ogm::track::End::Fell);
            if recover {
                recoveries.push(t);
                if falls == rises {
                    falls += 1;
                }
            }
            if failed || mode == og_anim::motion::ogm::live::Mode::Down {
                upright = 0;
            } else {
                upright += 1;
                if falls > rises && upright >= 60 {
                    rises += 1;
                }
            }
            let actual = [
                frame as f64,
                mode as usize as f64,
                settling.map_or(-1., |k| k as f64),
                f64::from(failed),
                f64::from(recover),
            ];
            let expected = ["frame", "mode", "settling", "failed", "recover"].map(|k| get(k)[t]);
            for i in 0..5 {
                discrete[i] += usize::from(actual[i] != expected[i]);
            }
            let q = data.qpos();
            let want = &get("qpos")[t * q.len()..(t + 1) * q.len()];
            root = root.max(glam::DVec3::from_slice(q).distance(glam::DVec3::from_slice(want)));
            joint = joint.max(error(&q[7..], &want[7..]));
            if let Some(values) = controls {
                let n = data.ctrl().len();
                ctrl = ctrl.max(error(data.ctrl(), &values[t * n..(t + 1) * n]));
            }
            if actual != expected {
                if t < first_push {
                    matched = false;
                }
                if mismatches == 0 {
                    println!("{seed} first mismatch {t} {actual:?} vs {expected:?}");
                }
                mismatches += 1;
            }
            for (i, (key, a)) in [
                ("qpos", data.qpos()),
                ("qvel", data.qvel()),
                ("action", tracker.last.as_slice()),
                ("reference", live.target()),
            ]
            .into_iter()
            .enumerate()
            {
                let e = error(a, &get(key)[t * a.len()..(t + 1) * a.len()]);
                if t == 0 {
                    println!("{seed} tick 0 {key} error {e:e}");
                }
                if t < first_push {
                    before_push[i] = before_push[i].max(e);
                }
                max[i] = max[i].max(e);
            }
        }
        times.sort_by(f64::total_cmp);
        let motors = controls.map_or(String::new(), |_| format!(" ctrl {ctrl:e}"));
        println!(
            "{seed} max joint {joint:e} rad root {root:e} m{motors} mismatches [frame mode settling failed recover] {discrete:?}"
        );
        println!(
            "{seed} falls {falls}, stood for 60 ticks {rises}, before push {first_push} max {before_push:?}"
        );
        println!(
            "{seed} mismatches {mismatches} max {max:?} recover {recoveries:?} mean {} p99 {} max {}",
            times.iter().sum::<f64>() / times.len() as f64,
            times[times.len() * 99 / 100],
            times.last().unwrap()
        );
        if stepwise {
            matched &= mismatches == 0 && ctrl < 1e-4 && max.iter().all(|&x| x < 1e-4);
        } else {
            // The independent loop is sensitive to roundoff at impact.
            // Compare it before the first push and report later events separately.
            matched &= before_push[0] < 1e-4 && before_push[3] < 1e-4;
        }
    }
    assert!(matched);
}

fn trace(initial: Generator, joints: usize, model: Arc<Model>, bytes: &[u8]) {
    let rows = arrays(bytes).unwrap();
    let get = |key: &str| &rows.iter().find(|a| a.0 == key).unwrap().2;
    let mut scratch = Data::new(model.clone());
    assert_eq!(initial.frame(), get("start")[0] as usize);
    let n = joints + 7;
    let mut errors = [0f64; 3];
    let mut mismatch = 0;
    let mut compare = |g: &Generator, target: &[f64], i: usize, category: usize| {
        for (a, b) in g
            .grounded_pose(&mut scratch)
            .iter()
            .zip(&target[i * n..(i + 1) * n])
        {
            assert!(a.is_finite());
            errors[category] = errors[category].max((a - b).abs());
        }
    };
    for seed in 4001..=4003 {
        let stream = |key: &str| get(&format!("{key}_{seed}"));
        let mut g = initial.clone();
        let mut first = true;
        for t in 0..=3600 {
            if g.frame() != stream("frame")[t] as usize
                || g.mode() as usize != stream("mode")[t] as usize
            {
                if first {
                    println!(
                        "seed {seed} tick {t}: {} vs {}",
                        g.frame(),
                        stream("frame")[t]
                    );
                    first = false;
                }
                mismatch += 1;
            }
            compare(&g, stream("qpos"), t, 0);
            if t == 3600 {
                break;
            }
            let input = Input {
                gait: Gait::Unrestricted,
                velocity: glam::DVec2::from_slice(&stream("velocity")[t * 2..]),
                facing: stream("facing")[t],
                crouch: stream("crouch")[t] != 0.,
                jump: stream("jump")[t] != 0.,
            };
            g.step(input);
            if t % 30 == 0 {
                let mut f = g.clone();
                for k in 0..22 {
                    f.forecast_step(input);
                    compare(&f, stream("forecast_every_30"), t / 30 * 22 + k, 1);
                }
            }
        }
    }
    let mut data = Data::new(model);
    for k in 0..12 {
        let mut g = initial.clone();
        data.qpos_mut()
            .copy_from_slice(&get("recover_qpos_in")[k * n..(k + 1) * n]);
        data.qvel_mut()
            .copy_from_slice(&get("recover_qvel_in")[k * (n - 1)..(k + 1) * (n - 1)]);
        data.forward();
        g.recover(&data);
        let mut first = true;
        for t in 0..=420 {
            let i = k * 421 + t;
            if g.frame() != get("recover_frame")[i] as usize
                || g.mode() as usize != get("recover_mode")[i] as usize
            {
                if first {
                    println!(
                        "rise {k} tick {t}: {} vs {}",
                        g.frame(),
                        get("recover_frame")[i]
                    );
                    first = false;
                }
                mismatch += 1;
            }
            compare(&g, get("recover_qpos"), i, 2);
            if t < 420 {
                g.step(Input {
                    gait: Gait::Unrestricted,
                    velocity: glam::DVec2::X,
                    ..Default::default()
                });
            }
        }
    }
    println!("frame/mode mismatches {mismatch}, max error [stream, forecast, rise] {errors:?}");
    assert!(mismatch == 0 && errors.iter().all(|&v| v < 1e-4));
}
