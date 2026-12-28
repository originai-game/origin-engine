//! Wind pressure before the first wake step. Cull by bounds here; the
//! surface shader samples the actual height and shore at each wet cell.

use super::super::{draw::Shape, extent::surface, prepare::clip_drawn};
use super::{CELL, DisturbFrame, History};
use crate::fields::window;
use glam::{IVec2, Vec3Swizzles};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct WindStress {
    phase: [f32; 4],
    motors: [[f32; 4]; 3 * crate::wind_field::MAX_MOTORS],
}

pub(super) fn pack(
    frame: &DisturbFrame<'_>,
    history: History,
    target: IVec2,
    side: u32,
    seconds: f64,
) -> Option<WindStress> {
    let centre = window::corner_from(target, f64::from(CELL), frame.origin.xz().as_dvec2());
    let half = side as f32 * CELL * 0.5;
    let mut nearby = frame
        .motors
        .iter()
        .filter(|m| {
            m.strength.is_finite()
                && m.strength != 0.0
                && m.radius > 0.0
                && (m.position.xz() - centre).abs().max_element() < half + m.radius
                && frame.bodies.iter().enumerate().any(|(i, b)| {
                    if History::of(i, b) != history || b.disturbance <= 0.0 {
                        return false;
                    }
                    let (_, at, lo, hi) = surface(b);
                    let p = m.position.xz();
                    let flat = b.heights.is_none() && clip_drawn(b);
                    let dy = if flat { m.position.y - at.y } else { 0.0 };
                    p.distance_squared(p.clamp(lo, hi)) + dy * dy < m.radius * m.radius
                })
        })
        .collect::<Vec<_>>();
    if nearby.is_empty() {
        return None;
    }
    nearby.sort_by(|a, b| {
        a.position
            .distance_squared(frame.camera.position)
            .total_cmp(&b.position.distance_squared(frame.camera.position))
    });
    let mut motors = [[0.0; 4]; 3 * crate::wind_field::MAX_MOTORS];
    let count = nearby.len().min(crate::wind_field::MAX_MOTORS);
    for (rows, m) in motors.as_chunks_mut::<3>().0.iter_mut().zip(nearby) {
        rows[0] = m.position.extend(m.kind as u8 as f32).to_array();
        rows[1] = m.direction.extend(m.radius).to_array();
        rows[2] = [m.strength, m.band_width, 0.0, 0.0];
    }
    // 2.1 and 1.5 rad/m share a period of 2π/0.3 metres.
    let tau = std::f64::consts::TAU;
    let offset = |v: i32| ((f64::from(v) - 0.5) * f64::from(CELL)).rem_euclid(tau / 0.3) as f32;
    Some(WindStress {
        phase: [
            offset(target.x),
            offset(target.y),
            (seconds * 4.5).rem_euclid(tau) as f32,
            count as f32,
        ],
        motors,
    })
}

pub(super) fn raster(
    encoder: &mut crate::Encoder,
    view: &wgpu::TextureView,
    pipelines: &super::WaterPipelines,
    wind: &wgpu::BindGroup,
    bodies: &[(wgpu::BindGroup, Shape, Vec<u64>)],
    fluids: Option<&impl crate::fluid::FluidWater>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("water wind"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipelines.stress.wait());
    pass.set_bind_group(0, wind, &[]);
    for (group, shape, _) in bodies {
        pass.set_bind_group(1, group, &[]);
        shape.draw(&mut pass);
    }
    if let Some(fluids) = fluids {
        for (group, _, falls) in bodies {
            for (buffer, n) in falls.iter().filter_map(|&key| fluids.contacts(key)) {
                pass.set_pipeline(pipelines.plunge.wait());
                pass.set_bind_group(1, group, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..n);
            }
        }
    }
}

#[test]
fn wind_stress_tracks_the_motor_only_where_it_reaches_water() {
    use super::super::WaterBody;
    use crate::{Camera, WindMotor, WindMotorKind};
    use glam::Vec3;
    let bodies = [WaterBody::default()];
    let camera = Camera::default();
    let sample = |motors: &[WindMotor]| {
        let frame = DisturbFrame {
            bodies: &bodies,
            parted: &Default::default(),
            camera: &camera,
            motors,
            origin: Vec3::ZERO,
            side: 64,
            tick: 0,
            dt: 1.0 / 60.0,
        };
        pack(&frame, History::Slot(0), IVec2::ZERO, frame.side, 0.0)
    };
    let motor = WindMotor {
        kind: WindMotorKind::Directional,
        position: Vec3::new(0.25, 0.0, 0.25),
        direction: Vec3::X,
        radius: 2.0,
        strength: 12.0,
        ..Default::default()
    };
    let moved = |delta| WindMotor {
        position: motor.position + delta,
        ..motor
    };
    assert_eq!(sample(&[motor]).unwrap().motors[0], [0.25, 0.0, 0.25, 1.0]);
    assert_eq!(sample(&[moved(Vec3::X * 7.5)]).unwrap().motors[0][0], 7.75);
    assert!(sample(&[moved(Vec3::X * 11.0)]).is_none());
    assert!(sample(&[moved(Vec3::Y * motor.radius)]).is_none());
    let pair = sample(&[
        motor,
        WindMotor {
            strength: -motor.strength,
            ..motor
        },
    ])
    .unwrap();
    assert_eq!(pair.phase[3], 2.0);
    assert_eq!(pair.motors[2][0], -pair.motors[5][0]);
    assert!(sample(&[]).is_none());
}

#[test]
fn wind_only_history_ages_by_elapsed_ticks_after_the_motor_stops() {
    use super::{QUIET, plan, unstirred, wind_clock};

    let clock = wind_clock(100, 1.0 / 60.0);
    assert!(plan(Some((0, 100)), &clock).steps.is_empty());
    assert!(plan(Some((0, 101)), &clock).reset);
    let ticks = plan(Some((0, 97)), &clock);
    assert_eq!(ticks.steps.len(), 3);
    assert!(unstirred(QUIET - clock.dt, &ticks.steps, false, clock.dt) > QUIET);
}
