//! The local wind stress on the wet part of a disturbance grid. Only the
//! rectangle touched by motors travels to `press`, in the FFT's scratch
//! space: two pairs for its first cell and size, then (pressure, speed)
//! pairs in row order. Even the full square fits at two pairs per vec4.

use super::super::extent::rest_height;
use super::{CELL, DisturbFrame, History};
use crate::fields::window;
use glam::{IVec2, Vec2, Vec3, Vec3Swizzles};

pub(super) fn raster(
    frame: &DisturbFrame<'_>,
    history: History,
    target: IVec2,
    side: u32,
    seconds: f64,
) -> Vec<[f32; 2]> {
    let centre = window::corner_from(target, f64::from(CELL), frame.origin.xz().as_dvec2());
    let first = centre - Vec2::splat((side - 1) as f32 * 0.5 * CELL);
    let (mut lo, mut hi) = (IVec2::splat(side as i32), IVec2::ZERO);
    for m in frame.motors {
        if !(m.radius > 0.0 && m.strength != 0.0 && m.strength.is_finite()) {
            continue;
        }
        let p = m.position.xz() - first;
        let a = ((p - m.radius) / CELL).ceil().as_ivec2().max(IVec2::ZERO);
        let b = ((p + m.radius) / CELL)
            .ceil()
            .as_ivec2()
            .min(IVec2::splat(side as i32));
        if a.cmplt(b).all() {
            lo = lo.min(a);
            hi = hi.max(b);
        }
    }
    if !lo.cmplt(hi).all() {
        return Vec::new();
    }
    let size = hi - lo;
    let mut data = Vec::new();
    // Short travelling pressure ripples (about 3 m), carried along the
    // signed wind. Anchor their phase in world cells across view rebases.
    let phase = (seconds * 4.5).rem_euclid(std::f64::consts::TAU) as f32;
    for z in lo.y..hi.y {
        for x in lo.x..hi.x {
            let cell = IVec2::new(x, z);
            let p = first + cell.as_vec2() * CELL;
            let Some(y) = frame.bodies.iter().enumerate().find_map(|(i, b)| {
                (History::of(i, b) == history)
                    .then(|| rest_height(b, p))
                    .flatten()
            }) else {
                continue;
            };
            let point = Vec3::new(p.x, y, p.y);
            let air = frame
                .motors
                .iter()
                .fold(Vec3::ZERO, |v, m| v + m.at(point, Vec3::Y));
            let speed = air.length();
            if !speed.is_finite() || speed < 0.01 {
                continue;
            }
            if data.is_empty() {
                data.resize(2 + (size.x * size.y) as usize, [0.0; 2]);
                data[0] = lo.as_vec2().to_array();
                data[1] = size.as_vec2().to_array();
            }
            let pos = (target + cell - IVec2::splat(side as i32 / 2)).as_vec2() * CELL;
            let chop = Vec3::new(
                (2.1 * pos.x - phase.copysign(air.x)).sin(),
                1.0 + 0.4 * (1.5 * (pos.x + pos.y) - phase).sin(),
                (2.1 * pos.y - phase.copysign(air.z)).sin(),
            );
            let pressure = air.dot(chop) * (speed.min(20.0) / speed);
            data[2 + ((z - lo.y) * size.x + x - lo.x) as usize] = [pressure, speed.min(20.0)];
        }
    }
    data
}

#[test]
fn wind_stress_tracks_the_motor_only_where_it_reaches_water() {
    use super::super::WaterBody;
    use crate::{Camera, WindMotor, WindMotorKind};

    let bodies = [WaterBody::default()];
    let camera = Camera::default();
    let sample = |motors: &[WindMotor]| {
        let frame = DisturbFrame {
            bodies: &bodies,
            camera: &camera,
            motors,
            origin: Vec3::ZERO,
            side: 64,
            tick: 0,
            dt: 1.0 / 60.0,
        };
        raster(&frame, History::Slot(0), IVec2::ZERO, frame.side, 0.0)
    };
    let motor = WindMotor {
        kind: WindMotorKind::Directional,
        position: Vec3::new(0.25, 0.0, 0.25),
        direction: Vec3::X,
        radius: 2.0,
        strength: 12.0,
        ..Default::default()
    };
    let data = sample(&[motor]);
    assert_eq!(data[..2], [[28.0, 28.0], [8.0, 8.0]]);
    assert_eq!(data[2 + 4 * 8 + 4][1], 12.0);
    assert!(data[2 + 4 * 8 + 5][0] > 0.0);
    let moved = |delta| WindMotor {
        position: motor.position + delta,
        ..motor
    };
    let edge = sample(&[moved(Vec3::X * 7.5)]);
    assert_eq!(edge[0], [43.0, 28.0]);
    assert_eq!(edge[2 + 4 * 8 + 4][1], 12.0);
    assert_eq!(edge[2 + 4 * 8 + 5], [0.0; 2]); // dry bank at x = 8.25
    assert!(sample(&[moved(Vec3::X * 11.0)]).is_empty());
    assert!(sample(&[moved(Vec3::Y * motor.radius)]).is_empty());
    assert!(
        sample(&[
            motor,
            WindMotor {
                strength: -motor.strength,
                ..motor
            }
        ])
        .is_empty()
    );
    assert!(sample(&[]).is_empty());
}

#[test]
fn wind_only_history_ages_by_elapsed_ticks_after_the_motor_stops() {
    use super::{QUIET, plan, unstirred, wind_clock};

    let clock = wind_clock(100, 1.0 / 60.0);
    assert!(plan(Some((0, 100)), &clock).steps.is_empty());
    assert!(plan(Some((0, 101)), &clock).reset);
    let ticks = plan(Some((0, 97)), &clock);
    assert_eq!(ticks.steps.len(), 3);
    assert!(unstirred(QUIET - clock.dt, &ticks.steps, clock.dt) > QUIET);
}
