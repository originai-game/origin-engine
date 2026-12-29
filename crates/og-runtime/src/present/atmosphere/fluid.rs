//! Fluids drawn: og.Fluid2D as metaballs (a group as one surface) and
//! og.Fluid3D as a screen-space surface (a group's particles coloured by
//! their mix), from the physics' last step or simulated by the renderer.

use super::rgb;
use super::soft::visual;
use crate::host::wire::{FluidShading, record};
use crate::present::extract::{Hierarchy, RenderState};
use crate::present::fx::{read_rows, read_rows_over};
use glam::Vec3;
use og_ecs::{Entity, World};
use og_render::Metaballs;
use std::collections::BTreeMap;
use std::sync::Arc;

/// og.Fluid2D and og.Fluid3D into `rs.scene`.
// Rendering only: drawn fluid volumes.
#[allow(clippy::disallowed_methods)]
pub(super) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    let RenderState {
        scene,
        draw,
        ids,
        atmo,
        backend,
        ..
    } = rs;
    scene.sprite.metaballs.clear();
    ids.fluids.clear();
    let layouts = &draw.atmo;
    // The rivers' falls: their water in the air, under the world's gravity
    // and in its air.
    let gravity = layouts
        .physics
        .as_ref()
        .and_then(|p| p.gravity())
        .unwrap_or(Vec3::new(0.0, -9.81, 0.0));
    let height = backend.as_ref().map_or(1080, |b| b.size().1);
    let view = (&scene.frame.camera, height);
    let clock = (scene.frame.tick, scene.frame.tick_rate);
    let air = scene.atmosphere.air(scene.frame.origin);
    let toon = scene.look.stylise.material.toon;
    scene.world.fluids_3d =
        (atmo.falls).draw(&mut scene.world.water, toon, (gravity, &air), view, clock);
    let Some(physics) = layouts.physics.as_ref() else {
        return;
    };
    // Fluids as metaballs.
    for (e, v) in read_rows::<record::Fluid2D>(world, layouts.fluid.as_ref()) {
        if !v.visible {
            continue;
        }
        let Some(particles) = physics.fluid_particles(Entity::from_bits(e)) else {
            continue;
        };
        // A fluid sharing its group is drawn with the group as one surface,
        // its particles by their mix (og-physics' fluid_mix: its lane).
        let (group, lane, mix) = match physics.fluid_mix(Entity::from_bits(e)) {
            Some((lane, mix)) => (v.group, lane, Arc::from(mix)),
            None => (0, 0, Arc::from(Vec::new())),
        };
        ids.fluids.push(e);
        let body = rgb(&v.color);
        let peak = body.max_element();
        let rim = if v.custom_rim {
            rgb(&v.rim_color)
        } else if peak > 1e-4 {
            Vec3::new(
                (body.x / peak).max(0.0).powf(0.55),
                (body.y / peak).max(0.0).powf(0.55),
                (body.z / peak).max(0.0).powf(0.55),
            ) * (peak * 1.25)
        } else {
            Vec3::splat(0.15)
        };
        scene.sprite.metaballs.push(Metaballs {
            particles: Arc::from(particles),
            radius: v.radius * v.blob_scale,
            threshold: v.threshold,
            color: body.extend(v.opacity),
            rim,
            rim_width: v.rim_width,
            pixel_art: match v.shading {
                FluidShading::Smooth => Some(false),
                FluidShading::Pixel => Some(true),
                FluidShading::Auto => None,
            },
            layer: v.layer,
            z: h.world_of(e).transform_point3(Vec3::ZERO).z,
            group,
            lane,
            mix,
        });
    }
    // 3D fluids as a screen-space surface. A fluid sharing a group colours
    // its particles by their mix over the group's fluids' colours (lanes as
    // og-physics' fluid3d_mix gives them).
    let fluids3 = read_rows_over(world, layouts.fluid3d.as_ref(), || {
        // The hand read's size default (zero), not the IDL's (2, 1, 2).
        record::Fluid3D {
            size: Vec3::ZERO,
            ..Default::default()
        }
    });
    let mut lanes: BTreeMap<(u32, u32), Vec3> = BTreeMap::new();
    let mut mixes = BTreeMap::new();
    for (e, v) in &fluids3 {
        if let Some((lane, mix)) = physics.fluid3d_mix(Entity::from_bits(*e)) {
            lanes.insert((v.group, lane), rgb(&v.color));
            mixes.insert(*e, (v.group, mix));
        }
    }
    for (e, v) in &fluids3 {
        if !v.visible {
            continue;
        }
        let Some(particles) = physics.fluid3d_particles(Entity::from_bits(*e)) else {
            continue;
        };
        let radius = v.radius;
        // SIMULATION_VISUAL: the renderer's particles (the tick has none),
        // spawned and moved on the GPU from this.
        if visual(v.simulation) {
            let at = h.world_of(*e).transform_point3(Vec3::ZERO);
            let size = v.size;
            let count = v.count;
            let fluid = og_render::VisualFluid {
                key: *e,
                count,
                centre: at,
                size,
                bounds: v.bounds,
                cell: radius,
                max_count: v.max_count,
                // The solver's own are water at the component's defaults.
                stiffness: v.stiffness / 0.02,
                viscosity: v.viscosity / 0.4,
                gravity: physics.gravity().unwrap_or(Vec3::new(0.0, -9.81, 0.0)) * v.gravity_scale,
                wind: Vec3::ZERO,
                substeps: v.substeps,
                seed: v.seed,
                emit_rate: v.emit_rate,
                emit_at: at + v.emit_offset,
                emit_radius: v.emit_radius,
                emit_velocity: v.emit_velocity,
                sink: {
                    let half = v.sink_size * 0.5;
                    let c = at + v.sink_offset;
                    half.cmpgt(Vec3::ZERO).all().then_some((c - half, c + half))
                },
                lip: None,
                open: false,
                solids: Vec::new(),
            };
            // Each particle stands for the spawn box's volume over the
            // count, and is drawn at least as wide as that spacing.
            let volume = if count > 0 {
                (size.x * size.y * size.z).max(1e-6) / count as f32
            } else {
                radius.powi(3)
            };
            scene.world.fluids_3d.push(og_render::Fluid3d {
                particles: Arc::from(Vec::new()),
                colors: None,
                color: rgb(&v.color),
                scattered: None,
                opacity: v.opacity,
                radius: if count > 0 {
                    (radius * v.draw_scale).max(0.9 * volume.cbrt())
                } else {
                    radius * v.draw_scale
                },
                volume,
                reflectivity: v.reflectivity,
                refraction: v.refraction,
                smoothing: v.smoothing,
                visual: Some(Arc::new(fluid)),
            });
            continue;
        }
        let colors = mixes
            .get(e)
            .filter(|(_, mix)| mix.len() == particles.len())
            .map(|(group, mix)| {
                mix.iter()
                    .map(|m| {
                        (0..4u32)
                            .filter_map(|k| Some(*lanes.get(&(*group, k))? * m[k as usize]))
                            .sum::<Vec3>()
                    })
                    .collect::<Arc<[Vec3]>>()
            });
        scene.world.fluids_3d.push(og_render::Fluid3d {
            particles: Arc::from(particles),
            colors,
            color: rgb(&v.color),
            scattered: None,
            opacity: v.opacity,
            radius: radius * v.draw_scale,
            // The share of the volume each particle stands for: at rest
            // they sit about half the interaction radius apart.
            volume: (radius * 0.5).powi(3),
            reflectivity: v.reflectivity,
            refraction: v.refraction,
            smoothing: v.smoothing,
            visual: None,
        });
    }
}
