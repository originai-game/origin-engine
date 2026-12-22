//! Compare a private live_reference.py handoff (directory argument) with
//! the generator alone and the input-driven MuJoCo loop. No baked poses
//! or actions are fed to either run.
#![allow(clippy::disallowed_methods)]
use og_anim::motion::ogm::{
    Onnx,
    live::{Generator, Input, Live, Source},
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
    let policy = Onnx::parse(&read("policy.onnx")).unwrap();
    let source = Source::parse(&read("generator.npz")).unwrap();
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
            velocity: glam::DVec2::from_slice(v),
            facing,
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
