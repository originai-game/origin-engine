//! Runs an `og-embodied/2` policy on its body in physics: og-physics'
//! articulation at the body's own rate (480 Hz for the quadrupeds, 960 for
//! the human), the policy acting every rate/`control_hz` steps
//! and its targets held between, the gait's phase advancing at its
//! frequency. No force but the servos', gravity and the ground's acts on
//! the body. Prints where it went: distance, speed, heading change, root
//! height and how upright it stayed, and the cost of a physics step and of
//! an action.
//!
//!     cargo run --release -p og-anim --features motion --example embodied_loop -- \
//!         body.json policy.safetensors seconds forward_speed yaw_rate [route]
//!
//! `body.json` is an og-physics `ArticulationDesc` (the body the policy was
//! trained on, its initial state included); the speeds are m/s and rad/s.
//! Without `route` the commands are constant. With it they follow the
//! training's human route: `forward_speed` from 0.5 s to 10 s, `yaw_rate`
//! from 2 s to 4 s, its opposite from 5 s to 7 s, and 0 otherwise; the
//! turn so far is also printed at 4, 7 and 10 s. Turns are unwrapped: a
//! full circle is 360°.

// A host tool: it reports wall-clock cost.
#![allow(clippy::disallowed_methods)]

use og_anim::motion::ogm::{Gait, Observation, Policy};
use og_core::glam::Vec3;
use og_physics::articulation::{Articulation, ArticulationDesc};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (body, policy, seconds, forward, yaw, route) = match &args[..] {
        [b, p, s, f, y] => (b, p, s, f, y, false),
        [b, p, s, f, y, r] if r == "route" => (b, p, s, f, y, true),
        _ => {
            eprintln!(
                "usage: embodied_loop body.json policy.safetensors seconds forward_speed yaw_rate [route]"
            );
            std::process::exit(2);
        }
    };
    let num = |s: &str| s.parse::<f32>().unwrap_or_else(|e| panic!("{s}: {e}"));
    let (seconds, forward, yaw) = (num(seconds), num(forward), num(yaw));
    let read = |p: &str| std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let desc: ArticulationDesc = serde_json::from_slice(&read(body)).expect("an ArticulationDesc");
    let p = Policy::parse(&read(policy)).unwrap_or_else(|e| panic!("{policy}: {e}"));
    let mut body = Articulation::new(&desc).expect("the body");
    assert_eq!(
        body.actuators(),
        p.actions(),
        "the policy drives every actuator"
    );
    let physics_hz = (1.0 / body.timestep()).round() as u32;
    let substeps = p.substeps(physics_hz).unwrap_or_else(|| {
        panic!(
            "{} Hz does not divide the body's {physics_hz} Hz",
            p.control_hz
        )
    });

    let up_w = body.up();
    let (start, start_rot) = body.root();
    // The body's own up at rest, and a level axis to measure turning by.
    let rest_up = start_rot.inverse() * up_w;
    let level = if up_w.z.abs() < 0.5 { Vec3::Z } else { Vec3::X };
    let side = up_w.cross(level);
    let heading = |r: og_core::glam::Quat| {
        let f = r * level;
        f.dot(side).atan2(f.dot(level)).to_degrees()
    };
    let (mut q, mut qd) = (Vec::new(), Vec::new());
    let mut gait = Gait::default();
    let (mut fell, mut up_min, mut height_sum, mut n) = (false, 1.0f32, 0.0f32, 0u32);
    let (mut act_time, mut step_time) = (0.0f64, 0.0f64);
    let actions = (seconds * p.control_hz as f32).round() as u32;
    let hz = p.control_hz;
    // The route's commands at tick k: whole and half seconds in ticks.
    let commands = |k: u32| {
        if !route {
            return (forward, yaw);
        }
        let f = if 2 * k >= hz && k < 10 * hz {
            forward
        } else {
            0.0
        };
        let y = if (2 * hz..4 * hz).contains(&k) {
            yaw
        } else if (5 * hz..7 * hz).contains(&k) {
            -yaw
        } else {
            0.0
        };
        (f, y)
    };
    let mut headings = Vec::new();
    let (mut turn, mut last_heading) = (0.0f32, heading(start_rot));
    for k in 0..actions {
        let (forward, yaw) = commands(k);
        let (at, rot) = body.root();
        let (lin, ang) = body.root_velocity();
        body.actuated(&mut q, &mut qd);
        let up = rot.inverse() * up_w;
        let o = Observation {
            up: up.into(),
            linear_velocity: (rot.inverse() * lin).into(),
            angular_velocity: ang.into(),
            root_height: at.dot(up_w),
            joints: &q,
            joint_velocities: &qd,
            forward_speed: forward,
            yaw_rate: yaw,
            jump: false,
            phase: gait.phase,
        };
        let t = std::time::Instant::now();
        let targets = p.act(&o);
        act_time += t.elapsed().as_secs_f64();
        body.set_targets(&targets);
        let t = std::time::Instant::now();
        for _ in 0..substeps {
            body.step();
        }
        step_time += t.elapsed().as_secs_f64();
        gait.advance(p.frequency, 1.0 / p.control_hz as f32);
        fell |= up.dot(rest_up) < 0.5;
        up_min = up_min.min(up.dot(rest_up));
        let (after, after_rot) = body.root();
        height_sum += after.dot(up_w);
        n += 1;
        // Unwrapped: a full circle is 360°, not 0°.
        let now = heading(after_rot);
        turn += (now - last_heading + 540.0).rem_euclid(360.0) - 180.0;
        last_heading = now;
        if route && [4, 7, 10].map(|s| s * hz).contains(&(k + 1)) {
            headings.push(format!("{} s {turn:.1}°", (k + 1) / hz));
        }
    }
    let (end, _) = body.root();
    let travel = end - start;
    let dist = (travel - up_w * travel.dot(up_w)).length();
    println!(
        "{} at {} Hz ({substeps} steps of {physics_hz} Hz an action), {seconds} s, forward {forward} m/s, yaw {yaw} rad/s{}: \
         fell {fell}, height {:.3} m, up min {:.3}, distance {:.3} m, speed {:.3} m/s, turn {:.1}°",
        p.family,
        p.control_hz,
        if route { " on the route" } else { "" },
        height_sum / n as f32,
        up_min,
        dist,
        dist / seconds,
        turn
    );
    if route {
        println!("  turned by {}", headings.join(", "));
    }
    println!(
        "  physics step {:.1} µs, action {:.1} µs",
        step_time * 1e6 / (actions * substeps) as f64,
        act_time * 1e6 / actions as f64
    );
}
