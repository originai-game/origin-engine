//! The water's and the 3D fluids' frame: the water's draws through the
//! scene copy and over the scene's depth, and as each due capture face draws
//! it; the fluids' bounding sphere, their frame and visual simulation, and
//! their draws in each due capture face, in that order.

use super::*;

pub(super) struct PrepareWaterAndFluidsInputs<'a> {
    pub scene: &'a RenderScene,
    pub cam: &'a frame::CameraFrame,
    pub scene_water: &'a [crate::WaterBody],
    pub reflections: &'a [camera::PlanarReflection],
    /// The camera's unjittered view projection a frame earlier.
    pub prev_view_proj: Mat4,
    /// The water refracts the transmission's mip-chained copy of the scene,
    /// blurred by its waves and depth (`WaterQuality::refraction_blur`).
    pub water_blur: bool,
    pub probe_frame: &'a probes::ProbeFrame,
    pub probe_faces: &'a [[frame::CameraFrame; 6]],
    pub fluids_3d: bool,
    pub face_fluid: bool,
}

pub(super) struct PrepareWaterAndFluidsOutputs {
    pub water_draws: Vec<water::WaterDraw>,
    pub face_water: Vec<Vec<water::WaterDraw>>,
    pub fluid_frame: Option<fluid3d::Fluid3dFrame>,
    pub face_fluids: Vec<Option<fluid3d::Fluid3dFrame>>,
}

impl Renderer {
    /// Prepares the frame's water and 3D fluid draws.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_water_and_fluids(
        &mut self,
        PrepareWaterAndFluidsInputs {
            scene,
            cam,
            scene_water,
            reflections,
            prev_view_proj,
            water_blur,
            probe_frame,
            probe_faces,
            fluids_3d,
            face_fluid,
        }: PrepareWaterAndFluidsInputs<'_>,
    ) -> PrepareWaterAndFluidsOutputs {
        let scene_depth = self
            .graph
            .try_view(GraphTarget::LinDepth)
            .unwrap_or(&self.post.far_depth);
        let reflection_views: Vec<(usize, &wgpu::TextureView)> = reflections
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                Some((r.0, self.graph.try_view(GraphTarget::Reflection(k as u8))?))
            })
            .collect();
        // The bodies through the scene's copy, over the view depth of what
        // lies under them (the prepass's before the water's prepass; far
        // without a prepass: the water counts as deep).
        let water_draws = match (
            self.graph.try_view(GraphTarget::SceneCopy),
            self.world.water.get_mut(),
        ) {
            (Some(copy), Some(water)) if !scene_water.is_empty() => {
                let (scene_color, blur_mips) = match &self.transmission {
                    Some((texture, view, _)) if water_blur => {
                        (view, texture.mip_level_count().saturating_sub(1))
                    }
                    _ => (copy, 0),
                };
                let traced = self.graph.order().contains(&FramePass::WaterPrepass)
                    && self.graph.order().contains(&FramePass::Ssr);
                let cache = &self.rw.cache;
                // The ribbon is shared by all draws. A due cube capture or
                // additional view may see any part of it at close range.
                let near = |matrix, height| crate::lod::pixel_distance(matrix, height) * 8.0 * 5e-4;
                let mut eyes = vec![(
                    scene.frame.camera.position,
                    near(cam.view_proj, self.height),
                )];
                if !scene.frame.views.is_empty() || !probe_frame.due.is_empty() {
                    eyes[0].1 = f32::INFINITY;
                } else {
                    eyes.extend(reflections.iter().map(|(_, camera, frame, _, size)| {
                        (camera.position, near(frame.view_proj, size.1))
                    }));
                }
                water.prepare(
                    &self.device,
                    &self.queue,
                    scene_water,
                    &water::WaterFrame {
                        scene,
                        eyes: &eyes,
                        seconds: water::seconds(scene),
                        screen: (self.width, self.height),
                        scene_color,
                        blur_mips,
                        under_depth: self
                            .graph
                            .try_view(GraphTarget::UnderDepth)
                            .unwrap_or(&self.post.far_depth),
                        gathered: self.graph.try_view(GraphTarget::WaterLight),
                        planar: &reflection_views,
                        traced,
                        motion: [cam.view_proj, prev_view_proj],
                        caustic_grid: &self.lights.caustic_grid,
                        mesh_buffers: &|h| {
                            cache.meshes.get(h.index()).filter(|m| m.full).map(|m| {
                                let base = m.pooled.map_or(0, |(at, _)| at / 64) as i32;
                                let first_index =
                                    m.pooled_indices.map_or(0, |(at, _)| (at / 4) as u32);
                                (
                                    m.vertices.clone(),
                                    m.indices.clone(),
                                    first_index,
                                    m.index_count,
                                    base,
                                )
                            })
                        },
                    },
                )
            }
            _ => Vec::new(),
        };
        // The bodies as each due capture's faces draw them, through the
        // face's copy and over its view depth.
        let face_water: Vec<Vec<water::WaterDraw>> = match self.world.water.get() {
            Some(water) if !water_draws.is_empty() => probe_frame
                .due
                .iter()
                .map(|&(slot, _)| {
                    let t = self.probes.targets_of(slot);
                    water.face_draws(
                        &self.device,
                        &self.queue,
                        &water::Face {
                            size: t.size,
                            below: t.copy.as_ref().expect("made with the water"),
                            depth: &t.prepass.lindepth,
                        },
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        // Its views only once the 3D fluids' renderer is made: they are
        // the 3D world's engine module's (resources.rs OnDemand).
        let fluid_frame = match self.world.fluid3d.get_mut() {
            Some(fluid3d) if fluids_3d => {
                fluid3d::views(&self.graph, scene_depth).and_then(|views| {
                    fluid3d.prepare(
                        &self.device,
                        &self.queue,
                        &scene.world.fluids_3d,
                        &fluid3d::Fluid3dCamera {
                            view: cam.view,
                            proj: cam.proj,
                            orthographic: cam.orthographic,
                        },
                        (self.width, self.height),
                        &views,
                        self.world.visual_fluids.is_some(),
                    )
                })
            }
            _ => None,
        };
        if let (Some(fluids), Some(fluid3d)) =
            (self.world.visual_fluids.as_mut(), self.world.fluid3d.get())
        {
            let slots = match fluid_frame {
                Some(_) => fluid3d.visual.as_slice(),
                None => &[],
            };
            // Another view, a mirror or a probe may look where the camera does not.
            let one_eye = scene.frame.views.is_empty()
                && scene.lighting.reflection_probes.is_empty()
                && reflections.is_empty();
            let view = frame::Frustum::from_view_proj(cam.view_proj);
            fluids.prepare(
                &self.device,
                &self.queue,
                slots,
                &scene.world.colliders,
                &scene.world.collider_motion,
                &scene.world.force_fields,
                scene.frame.tick,
                scene.frame.tick_rate,
                scene.frame.origin,
                fluid3d.instances(),
                &|at, radius| !one_eye || view.intersects_sphere(at, radius),
            );
        }
        // The 3D fluids as each due capture face draws them: the frame's
        // particles through the face camera into the face's own targets,
        // over its depth and through its copy (fluid3d.rs `camera_frame`).
        let face_fluids: Vec<Option<fluid3d::Fluid3dFrame>> =
            match (&fluid_frame, self.world.fluid3d.get()) {
                (Some(main), Some(fluid3d)) if face_fluid => {
                    let mut per_size: std::collections::HashMap<u32, usize> =
                        std::collections::HashMap::new();
                    probe_frame
                        .due
                        .iter()
                        .enumerate()
                        .flat_map(|(d, &(slot, _))| {
                            let t = self.probes.targets_of(slot);
                            probe_faces[d].iter().map(move |f| (t, f))
                        })
                        .map(|(t, f)| {
                            let slot_idx =
                                *per_size.entry(t.size).and_modify(|n| *n += 1).or_insert(0);
                            let targets = fluid3d.face(t.size);
                            let views = targets.views(
                                &t.prepass.lindepth,
                                t.copy.as_ref().expect("made with the fluids"),
                            );
                            fluid3d.camera_frame(
                                &self.device,
                                &self.queue,
                                &scene.world.fluids_3d,
                                main,
                                &fluid3d::Fluid3dCamera {
                                    view: f.view,
                                    proj: f.proj,
                                    orthographic: f.orthographic,
                                },
                                (t.size, t.size),
                                targets,
                                slot_idx,
                                &views,
                            )
                        })
                        .collect()
                }
                _ => Vec::new(),
            };
        PrepareWaterAndFluidsOutputs {
            water_draws,
            face_water,
            fluid_frame,
            face_fluids,
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{RiverForm, WaterBody, WaterForm};
    use og_env::river::River;
    use std::sync::Arc;

    /// A fall 12 m high into its pool, `flows` telling at each tick whether
    /// it runs: `look` is given the parcels, the spray and how many the
    /// pool's lattice has at each of `samples`.
    fn plunge(
        flows: impl Fn(u64) -> bool,
        wind: Vec3,
        samples: &[u64],
        mut look: impl FnMut(u64, &[[f32; 16]], &[[f32; 16]], usize),
    ) {
        use crate::visual_fluid::VisualFluids;
        use wgpu::BufferUsages as U;
        let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
        let (device, queue) = (renderer.device(), renderer.queue());
        let mut solver = VisualFluids::new(device);
        let points = [Vec3::Y * 12.0, Vec3::Z * 0.2, Vec3::Z * 18.0];
        let body = WaterBody {
            form: WaterForm::River(RiverForm {
                course: Arc::new(River::new(&points, 5.0, 2.0).unwrap()),
                mist: 1.0,
                fluids: Vec::new(),
                air: Vec::new(),
            }),
            ..WaterBody::default()
        };
        let air = og_env::air::Air {
            wind,
            ..Default::default()
        };
        let mut choice = crate::FallFluids::default();
        let f = choice
            .draw(
                &mut [body],
                false,
                (-Vec3::Y * 9.81, &air),
                (&crate::Camera::default(), 1080),
                (0, 60.0),
            )
            .remove(0);
        let mut slot = crate::fluid3d::VisualSlot {
            fluid: f.visual.unwrap(),
            first: 0,
            radius: f.radius,
            color: f.color,
            density: 1.0,
        };
        let n = slot.fluid.max_count;
        let bytes = u64::from(n + n.div_ceil(4)) * u64::from(crate::fluid3d::INSTANCE_VEC4S) * 16;
        let buffer = |size, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("plunge test"),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let instances = buffer(bytes, U::STORAGE | U::COPY_SRC);
        let read = buffer(bytes, U::MAP_READ | U::COPY_DST);
        let rate = slot.fluid.emit_rate;
        for tick in 0..=*samples.last().unwrap() {
            Arc::make_mut(&mut slot.fluid).emit_rate = if flows(tick) { rate } else { 0.0 };
            solver.prepare(
                device,
                queue,
                std::slice::from_ref(&slot),
                &[],
                &[],
                &Default::default(),
                tick,
                60.0,
                Vec3::ZERO,
                &instances,
                &|_, _| true,
            );
            let mut enc =
                crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
            solver.encode(&mut enc);
            let sample = samples.contains(&tick);
            if sample {
                enc.copy_buffer_to_buffer(&instances, 0, &read, 0, bytes);
            }
            queue.submit([enc.finish()]);
            if !sample {
                continue;
            }
            let slice = read.slice(..);
            crate::traffic::map_async(&slice, wgpu::MapMode::Read, |result| result.unwrap());
            renderer.wait_idle().unwrap();
            {
                let view = slice.get_mapped_range().unwrap();
                let (parcels, spray) =
                    bytemuck::cast_slice::<_, [f32; 16]>(&view).split_at(n as usize);
                look(tick, parcels, spray, slot.fluid.count as usize);
            }
            read.unmap();
        }
    }

    #[test]
    #[ignore = "requires GPU"]
    fn a_pool_nothing_falls_on_lies_still() {
        // Once it has settled. The pressure's own waves grew in it from the
        // second second on and threw it half a metre up.
        plunge(
            |_| false,
            Vec3::ZERO,
            &[140, 160, 180, 200, 300],
            |tick, parcels, _, _| {
                let pool = || parcels.iter().filter(|p| p[3] > 0.0);
                let square = |p: &[f32; 16]| Vec3::new(p[12], p[13], p[14]).length_squared();
                let speed = (pool().map(square).sum::<f32>() / pool().count() as f32).sqrt();
                let top = pool().map(|p| p[1]).fold(f32::MIN, f32::max);
                eprintln!("tick {tick}: {speed} m/s, up to {top} m");
                assert!(
                    speed < 0.2 && top < 0.1,
                    "tick {tick}: {speed} m/s, {top} m"
                );
            },
        );
    }

    #[test]
    #[ignore = "requires GPU"]
    fn plunge_transfers_momentum_and_keeps_the_pool_after_shutoff() {
        // The pool's lattice less what would stand in the channel's banks.
        let mut standing = 0;
        plunge(
            |tick| tick < 200,
            Vec3::ZERO,
            &[2, 75, 135, 480],
            |tick, parcels, spray, lattice| {
                let live = parcels.iter().filter(|p| p[3] > 0.0).count();
                let underwater = parcels.iter().filter(|p| p[3] > 0.0 && p[1] < -0.1);
                let down = underwater.clone().filter(|p| p[13] < -1.0).count();
                let up = underwater.filter(|p| p[13] > 0.25).count();
                let bubbles = spray.iter().filter(|p| p[3] > 0.0 && p[1] < -0.05).count();
                eprintln!(
                    "tick {tick}: standing {standing}, live {live}, down {down}, up {up}, bubbles {bubbles}"
                );
                match tick {
                    2 => {
                        standing = parcels.iter().filter(|p| p[3] > 0.0 && p[1] < 6.0).count();
                        assert!(standing > lattice * 4 / 5 && standing < lattice);
                    }
                    75 => assert!(live > standing && down == 0 && bubbles == 0),
                    135 => {
                        assert!(down > 0 && up > 0 && bubbles > 0);
                        // A fresh sheet still has a liquid core. In flight,
                        // some parcels have pinched off before first contact.
                        let jet = parcels.iter().filter(|p| p[15] < 0.);
                        assert!(jet.clone().any(|p| p[1] > 11. && p[8] < 0.1));
                        assert!(jet.clone().any(|p| p[1] > 1. && p[1] < 6. && p[8] == 1.));
                        // Bulk water must not bounce back above two pool depths.
                        let rebound = parcels
                            .iter()
                            .filter(|p| p[3] > 0.0 && p[1] > 1.0 && p[13] > 0.0)
                            .count();
                        assert!(rebound < standing / 100, "{rebound} rising parcels");
                    }
                    _ => {
                        assert_eq!((live, bubbles), (standing, 0));
                        // The pool lies in the river's channel, 5 m wide
                        // and half a metre deep mid-stream: a quarter of a
                        // metre from a bank its bed is 0.33 m down, and no
                        // water stands under it or beyond the banks.
                        let astray = parcels
                            .iter()
                            .filter(|p| p[3] > 0.0)
                            .filter(|p| p[0].abs() > 2.6 || (p[0].abs() > 2.25 && p[1] < -0.4))
                            .count();
                        assert_eq!(astray, 0);
                        // Water finds its level: 4.7 s after the lip
                        // stops, the surface at the rock and at the outlet
                        // 8 m on are within a wave of each other. With the
                        // grid's sums cut towards zero the pool stood half
                        // a metre higher at the rock, like sand.
                        let surface = |from: f32, to: f32| {
                            parcels
                                .iter()
                                .filter(|p| {
                                    p[3] > 0.0 && p[0].abs() < 1.5 && p[2] > from && p[2] < to
                                })
                                .map(|p| p[1])
                                .fold(f32::MIN, f32::max)
                        };
                        let tilt = surface(0.0, 1.5) - surface(6.5, 8.0);
                        eprintln!("tilt {tilt}");
                        assert!(tilt.abs() < 0.35, "{tilt} m");
                    }
                }
            },
        );
    }

    #[test]
    #[ignore = "requires GPU"]
    fn the_wind_takes_a_falls_spray_and_mist_along() {
        // How far across the fall the mist and the drops over the pool lie.
        let lie = |wind: f32| {
            let mut mean = [0.0; 2];
            plunge(
                |_| true,
                Vec3::X * wind,
                &[200],
                |_, _, spray, _| {
                    let over = spray.iter().filter(|p| p[3] > 0.0 && p[1] > 0.05);
                    for (kind, mean) in mean.iter_mut().enumerate() {
                        let kind = 1.0 + kind as f32;
                        let of = over.clone().filter(|p| p[15] >= kind && p[15] < kind + 1.0);
                        let (n, sum) = of.fold((0.0, 0.0), |(n, sum), p| (n + 1.0, sum + p[0]));
                        assert!(n > 20.0, "{n} of kind {kind}");
                        *mean = sum / n;
                    }
                },
            );
            mean
        };
        let (still, left, right) = (lie(0.0), lie(-8.0), lie(8.0));
        eprintln!("drops, mist: still {still:?}, left {left:?}, right {right:?}");
        for kind in 0..2 {
            assert!(left[kind] < still[kind] - 0.4 && right[kind] > still[kind] + 0.4);
        }
    }
}
