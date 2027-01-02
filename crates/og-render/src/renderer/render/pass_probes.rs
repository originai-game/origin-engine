//! Probes render pass.
//!
//! Its plan step lists the reflection probes' meshes: each due capture's
//! six faces culled (a face with a depth prepass keeps its whole list),
//! and their transparent meshes back to front from the probe. Its bind
//! step makes each face's particle and line groups.

use super::draw_ctx::DepthLayer;
use super::*;

#[derive(Default)]
struct StaticDraws {
    key: u64,
    rigid: DrawList,
    moving: DrawList,
}

pub(super) struct ProbesPlan<'f> {
    complete: &'f std::cell::Cell<bool>,
    pub(super) scene: &'f RenderScene,
    pub(super) probe_frame: &'f probes::ProbeFrame,
    pub(super) face_depth: bool,
    pub(super) face_water: &'f [Vec<water::WaterDraw>],
    pub(super) face_fluids: &'f [Option<fluid3d::Fluid3dFrame>],
    pub(super) probe_faces: &'f [[frame::CameraFrame; 6]],
    pub(super) active_probes: &'f [ReflectionProbe],
    pub(super) face_groups: &'f [wgpu::BindGroup],
    pub(super) fx_group: &'f wgpu::BindGroup,
    pub(super) probe_lists: &'f [DrawList],
    backgrounds: &'f [StaticDraws],
    pub(super) probe_skinned: &'f [Vec<Batch>],
    pub(super) terrain_indices: Option<&'f wgpu::Buffer>,
    pub(super) terrain_draws: &'f [terrain::TerrainDraw],
    pub(super) scatter_batches: &'f scatter::ScatterBatches,
    pub(super) probe_blended: &'f [DrawList],
    pub(super) face_boards: &'f [sprites::Billboards],
    pub(super) glow_fx_group: &'f wgpu::BindGroup,
    pub(super) face_particle_groups: &'f [Option<wgpu::BindGroup>],
    pub(super) particle_frame: &'f particles_gpu::ParticleFrame,
    pub(super) line_frame: &'f lines::LineFrame,
    pub(super) face_line_groups: &'f [wgpu::BindGroup],
    pub(super) face_sprites: &'f [Vec<sprites::SpriteRun>],
    /// Each pass's view of the meshlet dispatch (0: none), and the
    /// frame's batches it draws.
    pub(super) meshlet_views: &'f [u32],
    pub(super) batches: &'f [Batch],
}

impl Renderer {
    pub(super) fn encode_probes(&self, plan: &ProbesPlan<'_>, cx: &mut EncodeCx<'_, '_>) {
        let &ProbesPlan {
            complete,
            scene,
            probe_frame,
            face_depth,
            face_water,
            face_fluids,
            probe_faces,
            active_probes,
            face_groups,
            fx_group,
            probe_lists,
            backgrounds,
            probe_skinned,
            terrain_indices,
            terrain_draws,
            scatter_batches,
            probe_blended,
            face_boards,
            glow_fx_group,
            face_particle_groups,
            particle_frame,
            line_frame,
            face_line_groups,
            face_sprites,
            meshlet_views,
            batches,
        } = plan;
        let (ctx, stats, encoder, sky_group) =
            (cx.ctx, &mut *cx.stats, &mut *cx.encoder, cx.sky_group);
        // Each due probe's six faces from its position, then
        // its filtering (`probes.rs`).
        let clear = match scene.lighting.background() {
            Background::Color(c) => wgpu::Color {
                r: c.x as f64,
                g: c.y as f64,
                b: c.z as f64,
                a: 1.0,
            },
            Background::Sky | Background::Procedural => wgpu::Color::BLACK,
        };
        // During play the main camera still has valid reflections. Startup
        // and scripted preparation must instead wait for the whole scene.
        let _staged = (!self.awaiting_display && !scene.frame.prepare_scripted)
            .then(crate::deferred::Skipping::staged);
        let skipped = crate::deferred::skipped_now();
        let sky = match scene.lighting.background() {
            _ if scene.atmosphere.clouds.is_some() => self.sky.sky_look_pipeline.get(),
            Background::Sky => self.sky.sky_pipeline.get(),
            Background::Procedural => self.sky.sky_look_pipeline.get(),
            Background::Color(_) => None,
        };
        // One that left something out is not kept for the next probe.
        let whole = self.sky.sky_look_pipeline.cell().poll().is_some();
        // A capture holds its light as it is, but for what undoes the meter: a
        // flame or a lit pane is as bright in it, next to the walls, as in the
        // picture, by night too.
        if let Some((buffer, stride)) = &self.probes.uniforms {
            let row = std::mem::offset_of!(crate::frame::FrameUniform, exposure) as u64;
            for face in 0..6 * probe_frame.due.len() as u64 {
                (self.post.exposure.pre).encode_weight(encoder, buffer, face * stride + row);
            }
            if let Some(roof) = self.air_roof(scene) {
                for (d, groups) in face_groups.as_chunks::<6>().0.iter().enumerate() {
                    let faces = (0..6).map(|face| (buffer, (6 * d as u64 + face) * stride));
                    roof.encode(encoder, &groups[0], faces);
                }
            }
        }
        for (d, &(slot, _)) in probe_frame.due.iter().enumerate() {
            let s = &self.probes.slots[slot];
            let faces = probe_frame.faces[d].clone();
            let tiles = self
                .probes
                .sky_tiles
                .as_ref()
                .filter(|_| faces.len() == 6)
                .zip(sky)
                .filter(|(t, _)| s.size * 3 <= t[0].texture().width());
            if let Some(([color, depth], pipeline)) = tiles {
                let n = s.size;
                let mut last = self.probes.tile_key.lock().unwrap();
                let key = (scene.lighting.environment_map.is_none()
                    && matches!(scene.lighting.background(), Background::Procedural))
                .then(|| og_core::hash::hash_words([self.probes.sky_keys[d], n as u64]));
                if key.is_none() || key != *last {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("probe skies"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: color,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(clear),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: depth,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR),
                                store: wgpu::StoreOp::Discard,
                            }),
                            stencil_ops: None,
                        }),
                        ..Default::default()
                    });
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(1, sky_group, &[]);
                    for i in 0..6u32 {
                        let (x, y) = (i % 3 * n, i / 3 * n);
                        pass.set_viewport(x as f32, y as f32, n as f32, n as f32, 0., 1.);
                        pass.set_scissor_rect(x, y, n, n);
                        pass.set_bind_group(0, &face_groups[6 * d + i as usize], &[]);
                        pass.draw(0..3, 0..1);
                        stats.draw_calls += 1;
                    }
                    drop(pass);
                    *last = key.filter(|_| whole);
                }
                for i in 0..6u32 {
                    let mut src = color.texture().as_image_copy();
                    src.origin = wgpu::Origin3d {
                        x: i % 3 * n,
                        y: i / 3 * n,
                        z: 0,
                    };
                    let mut dst = s.capture.as_image_copy();
                    dst.origin.z = i;
                    encoder.copy_texture_to_texture(
                        src,
                        dst,
                        wgpu::Extent3d {
                            width: n,
                            height: n,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
            // The faces' depth and copy (probes.rs `FaceTargets`),
            // and the water drawn through them.
            let targets = face_depth.then(|| self.probes.targets_of(slot));
            let mut saved = s.backgrounds.lock().unwrap();
            for face in faces.clone() {
                let before_face = crate::deferred::skipped_now();
                let cam = &probe_faces[d][face];
                let k = 6 * d + face;
                let frustum = Frustum::from_view_proj(cam.view_proj);
                let water = face_water.get(d).filter(|w| {
                    self.world
                        .water
                        .get()
                        .is_some_and(|x| x.in_probe_face(w, &frustum))
                });
                let fluid = face_fluids.get(k).and_then(Option::as_ref);
                let split = water.is_some() || fluid.is_some();
                // Scattered copies near the box only: farther,
                // a blade is under a texel of the face.
                let near = probes::near_box(active_probes[probe_frame.due[d].1].bounds());
                let scattered = |c: Vec3, r: f32| near(c, r) && frustum.intersects_sphere(c, r);
                // Only the split pass and soft particles consume linear depth.
                // Keep the planned mesh lists identical even on a face
                // that needs neither.
                let pre = targets.filter(|_| split || particle_frame.probe_depth(&frustum));
                let shared = pre.filter(|_| post::shares_prepass_depth(true, self.samples));
                let bg = &backgrounds[k];
                let mut list = &probe_lists[k];
                let mut color_loaded = false;
                // Reuse radiance only with fixed lighting, and only a prefix so
                // coplanar opaque draws still win in submission order.
                let cache = &mut saved[face];
                let light = self.probes.light_keys[d].filter(|_| {
                    (tiles.is_some() || matches!(scene.lighting.background(), Background::Color(_)))
                        && bg
                            .rigid
                            .ranges
                            .iter()
                            .zip(&list.ranges)
                            .all(|(a, b)| a == b)
                });
                let can_cache = !bg.rigid.ranges.is_empty()
                    && bg.rigid.ranges.iter().all(|&(i, _, _)| {
                        let b = &batches[i as usize];
                        if pre.is_some() {
                            self.prepass_pipeline_of(b, false).is_some()
                        } else {
                            light.is_some()
                                && b.lean
                                && self
                                    .lit_pipeline_of(b, false, false, false, false, false)
                                    .is_some()
                        }
                    });
                let key = og_core::hash::hash_words([
                    scene.id(),
                    bg.key,
                    if pre.is_some() {
                        0
                    } else {
                        light.unwrap_or_default()
                    },
                    clear.r.to_bits(),
                    clear.g.to_bits(),
                    clear.b.to_bits(),
                ]);
                let format = if pre.is_some() {
                    post::LINDEPTH_FORMAT
                } else {
                    crate::HDR_FORMAT
                };
                let refresh = can_cache
                    && cache
                        .as_ref()
                        .is_none_or(|b| b.key != key || b.image.texture().format() != format);
                if refresh {
                    if cache
                        .as_ref()
                        .is_none_or(|b| b.image.texture().format() != format)
                    {
                        *cache = Some(probes::BackgroundFace::new(
                            &self.device,
                            s.size,
                            format,
                            key,
                        ));
                    }
                    cache.as_mut().unwrap().key = key;
                }
                let cached = cache.as_ref().filter(|_| can_cache);
                if let Some(t) = pre {
                    if let Some(b) = cached {
                        if refresh {
                            let target = views::DepthPrepass {
                                gbuffer: t.prepass.gbuffer.clone(),
                                outline: t.prepass.outline.clone(),
                                motion_depth: t.prepass.motion_depth.clone(),
                                lindepth: b.image.clone(),
                                depth: b.depth.clone(),
                            };
                            stats.draw_calls += ctx.depth_prepass(
                                encoder,
                                "reflection probe face depth",
                                &target,
                                true,
                                DepthLayer::Static,
                                (&face_groups[k], fx_group),
                                &bg.rigid,
                                &[],
                                &frustum,
                                None,
                            );
                        }
                        b.restore(encoder, t.prepass.lindepth.texture(), 0, &t.prepass.depth);
                    }
                    stats.draw_calls += ctx.depth_prepass(
                        encoder,
                        "reflection probe face depth",
                        &t.prepass,
                        shared.is_some(),
                        if cached.is_some() {
                            DepthLayer::Overlay
                        } else {
                            DepthLayer::Full
                        },
                        (&face_groups[k], fx_group),
                        cached.map_or(list, |_| &bg.moving),
                        &probe_skinned[k],
                        &frustum,
                        Some((&scattered, scatter::ScatterView::Probe(d))),
                    );
                } else if let Some(b) = cached {
                    if refresh {
                        if tiles.is_some() {
                            let mut src = s.capture.as_image_copy();
                            src.origin.z = face as u32;
                            encoder.copy_texture_to_texture(
                                src,
                                b.image.texture().as_image_copy(),
                                b.image.texture().size(),
                            );
                        }
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("reflection probe face"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &b.image,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: if tiles.is_some() {
                                        wgpu::LoadOp::Load
                                    } else {
                                        wgpu::LoadOp::Clear(clear)
                                    },
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: Some(
                                wgpu::RenderPassDepthStencilAttachment {
                                    view: &b.depth,
                                    depth_ops: Some(wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR),
                                        store: wgpu::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            ..Default::default()
                        });
                        pass.set_bind_group(0, &face_groups[k], &[]);
                        pass.set_bind_group(2, fx_group, &[]);
                        ctx.draw_list(&mut pass, &bg.rigid, true, &mut None, None, Some(fx_group));
                        stats.draw_calls += bg.rigid.ranges.len() as u32;
                    }
                    b.restore(encoder, &s.capture, face as u32, &s.depth);
                    list = &bg.moving;
                    color_loaded = true;
                }
                let load_depth = shared.is_some()
                    || ctx.terrain_depth(
                        encoder,
                        &s.depth,
                        &face_groups[k],
                        &frustum,
                        (color_loaded, None),
                        &mut stats.draw_calls,
                    )
                    || color_loaded;
                // Its 3D fluids' depth, thickness and smoothing.
                if let (Some(f), Some(t), Some(fluid3d)) =
                    (fluid, targets, self.world.fluid3d.get())
                {
                    let views = fluid3d.face(t.size).views(
                        &t.prepass.lindepth,
                        t.copy.as_ref().expect("made with the fluids"),
                    );
                    stats.draw_calls += fluid3d.encode(encoder, f, &face_groups[k], &views);
                }
                let copy = targets
                    .filter(|_| split)
                    .map(|t| t.copy.as_ref().expect("made with the water"));
                let view = s.msaa.as_ref().unwrap_or(&s.faces[face]);
                // The face's pass; with water it ends after the
                // sky (`first`), keeping its colour and depth
                // (`keep`), and goes on over the face's copy.
                let begin = |encoder: &mut Encoder, first: bool, keep: bool| {
                    // Resolve straight into the water's copy. The later
                    // parts, which may read that copy, write the cube face.
                    let resolve_target = if s.msaa.is_none() {
                        None
                    } else if first && keep {
                        copy
                    } else {
                        Some(&s.faces[face])
                    };
                    encoder
                        .begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("reflection probe face"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view,
                                depth_slice: None,
                                resolve_target,
                                ops: wgpu::Operations {
                                    load: if first && tiles.is_none() && !color_loaded {
                                        wgpu::LoadOp::Clear(clear)
                                    } else {
                                        wgpu::LoadOp::Load
                                    },
                                    store: if resolve_target.is_none() || keep {
                                        wgpu::StoreOp::Store
                                    } else {
                                        wgpu::StoreOp::Discard
                                    },
                                },
                            })],
                            depth_stencil_attachment: Some(
                                wgpu::RenderPassDepthStencilAttachment {
                                    view: shared.map_or(&s.depth, |t| &t.prepass.depth),
                                    depth_ops: Some(wgpu::Operations {
                                        load: if first && !load_depth {
                                            wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR)
                                        } else {
                                            wgpu::LoadOp::Load
                                        },
                                        // Read for its distances below.
                                        store: wgpu::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                            multiview_mask: None,
                        })
                        .forget_lifetime()
                };
                let mut pass = begin(encoder, true, copy.is_some());
                pass.set_bind_group(0, &face_groups[k], &[]);
                pass.set_bind_group(2, fx_group, &[]);
                ctx.draw_list(&mut pass, list, true, &mut None, None, Some(fx_group));
                stats.draw_calls += list.ranges.len() as u32;
                stats.draw_calls += self.draw_meshlets(&mut pass, batches, meshlet_views[k]);
                // Skinned meshes in their pose, terrain and
                // scattered copies, as the main pass draws them.
                let skinned: Vec<Option<&wgpu::RenderPipeline>> = probe_skinned[k]
                    .iter()
                    .map(|b| self.lit_pipeline_of(b, true, false, false, false, false))
                    .collect();
                stats.draw_calls += ctx.draw_skinned(
                    &mut pass,
                    &probe_skinned[k],
                    false,
                    1,
                    3,
                    &skinned,
                    None,
                    None,
                );
                if let Some(indices) = terrain_indices
                    && let Some(t) = self.world.terrain.get()
                {
                    pass.set_bind_group(3, self.world.terrain_fx.group(false), &[]);
                    stats.draw_calls += terrain::draw_levels(
                        &mut pass,
                        terrain_draws,
                        t.passes(),
                        indices,
                        terrain::TerrainPass::Lit,
                        &frustum,
                    )
                    .0;
                }
                let (n, _) = self.world.scatter.get().map_or(Default::default(), |x| {
                    x.draw(
                        &mut pass,
                        scatter::ScatterPass::Lit,
                        scatter_batches,
                        |m| ctx.scatter_material(m),
                        |m| ctx.scatter_mesh(m),
                        scattered,
                        Some(fx_group),
                        scatter::ScatterView::Probe(d),
                        false,
                        None,
                        crowd_card::CardSource::Cpu,
                    )
                });
                // The terrain and the copies bind their own group 2.
                pass.set_bind_group(2, fx_group, &[]);
                stats.draw_calls += n;
                if let Some(sky) = sky.filter(|_| tiles.is_none()) {
                    pass.set_pipeline(sky);
                    pass.set_bind_group(1, sky_group, &[]);
                    pass.draw(0..3, 0..1);
                    stats.draw_calls += 1;
                }
                // Water and the 3D fluids over the opaque capture
                // and the sky, as the main pass draws them before
                // its transparents: through the copy of the face
                // drawn so far.
                if let Some(copy) = copy {
                    drop(pass);
                    let copy_face = |encoder: &mut Encoder| {
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: &s.capture,
                                mip_level: 0,
                                origin: wgpu::Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: face as u32,
                                },
                                aspect: wgpu::TextureAspect::All,
                            },
                            copy.texture().as_image_copy(),
                            wgpu::Extent3d {
                                width: s.size,
                                height: s.size,
                                depth_or_array_layers: 1,
                            },
                        );
                    };
                    if s.msaa.is_none() {
                        copy_face(encoder);
                    }
                    let over_water = water.is_some() && fluid.is_some();
                    pass = begin(encoder, false, over_water);
                    pass.set_bind_group(0, &face_groups[k], &[]);
                    if let Some(water) = water {
                        stats.draw_calls +=
                            self.world.water.get().map_or(Default::default(), |x| {
                                x.draw(&mut pass, water, self.frame_features, false, false)
                                    + x.draw_over(&mut pass, water, false)
                            });
                    }
                    // The fluid sees the water through it (pass_main.rs).
                    if over_water {
                        drop(pass);
                        copy_face(encoder);
                        pass = begin(encoder, false, false);
                        pass.set_bind_group(0, &face_groups[k], &[]);
                    }
                    if let Some(f) = fluid {
                        stats.draw_calls += self
                            .world
                            .fluid3d
                            .get()
                            .map_or(Default::default(), |x| x.draw(&mut pass, f, false));
                    }
                    pass.set_bind_group(2, fx_group, &[]);
                }
                // Transparent meshes and the billboards among
                // them, back to front from the probe, over the
                // opaque capture.
                stats.draw_calls += ctx.draw_blended(
                    &mut pass,
                    &probe_blended[k],
                    (&face_boards[k].0, &face_boards[k].1),
                    (fx_group, glow_fx_group),
                    None,
                    true,
                    false,
                );
                stats.draw_calls += ctx.draw_skinned(
                    &mut pass,
                    &probe_skinned[k],
                    true,
                    1,
                    3,
                    &skinned,
                    None,
                    None,
                );
                // Particles, lines and points, world sprites and
                // text, as the main pass draws them over its
                // scene (every layer; sprites unlit).
                if let Some(group) = &face_particle_groups[k] {
                    let groups = &self.rw.cache.sprite_groups;
                    let white = &self.sprite.white_sprite_group;
                    stats.draw_calls += self.particles.gpu.draw(
                        &mut pass,
                        particle_frame,
                        self.samples,
                        group,
                        u32::MAX,
                        false,
                        Some(&frustum),
                        particles_gpu::ParticlePart::All,
                        |_| None,
                        |t: Option<TextureHandle>| match t {
                            None => white,
                            Some(t) => groups[t.index()].as_ref().expect("made before the pass"),
                        },
                        |m: crate::MeshHandle| {
                            self.rw
                                .cache
                                .meshes
                                .get(m.index())
                                .filter(|g| g.full)
                                .map(|g| (g.vertex_slice(false), g.index_slice(), g.index_count))
                        },
                    );
                }
                let n = self.lines.draw_scene_with(
                    &mut pass,
                    line_frame,
                    &face_line_groups[k],
                    u32::MAX,
                    &|m| &self.rw.cache.materials[m].bind_group,
                    false,
                );
                if n > 0 {
                    stats.draw_calls += n;
                    pass.set_bind_group(0, &face_groups[k], &[]);
                }
                stats.draw_calls += ctx.draw_sprites(
                    &mut pass,
                    &face_sprites[k],
                    glow_fx_group,
                    &[],
                    None,
                    true,
                    false,
                );
                drop(pass);
                let (distance, _, range) = self.probes.distance.as_ref().expect("made when due");
                let depth = shared.map_or(&s.depth, |t| &t.prepass.depth);
                distance.encode(&self.device, encoder, depth, range, &s.faces[face]);
                if crate::deferred::skipped_now() != before_face && refresh {
                    *cache = None;
                }
            }
        }
        // Never publish a partially drawn cube. Keep the previous atlas and
        // retry the same face ranges once the requested pipelines are ready.
        if crate::deferred::skipped_now() != skipped {
            return;
        }
        complete.set(true);
        for (d, &(slot, _)) in probe_frame.due.iter().enumerate() {
            if probe_frame.faces[d].end < 6 {
                continue;
            }
            let s = &self.probes.slots[slot];
            // Its capture filtered into its layer of the reflection atlas.
            self.lights.ibl.record_probe_filter(
                encoder,
                &s.filter.1,
                self.lights.reflections.layers.layer(probe_frame.layer(d)),
            );
        }
    }
}

pub(super) struct ProbesPass;

/// A frame's due probe faces: each face's lists and meshlet view (0:
/// none), and its particle and line groups over its own camera's
/// uniforms.
#[derive(Default)]
pub(super) struct ProbesFrame {
    pub complete: std::cell::Cell<bool>,
    backgrounds: Vec<StaticDraws>,
    pub lists: Vec<DrawList>,
    pub blended: Vec<DrawList>,
    pub views: Vec<u32>,
    pub particle_groups: Vec<Option<wgpu::BindGroup>>,
    pub line_groups: Vec<wgpu::BindGroup>,
}

/// What the probe faces' plan reads: the frame's culling, the due faces'
/// cameras and their probes, whether a face draws a depth prepass, the
/// meshlet batches and each face's billboards.
pub(super) struct ProbesIn<'a> {
    pub dynamic: &'a [bool],
    pub cull: &'a mut FrameCulling,
    pub seen: CullFrame<'a>,
    pub probe_faces: &'a [[frame::CameraFrame; 6]],
    pub active_probes: &'a [probes::ReflectionProbe],
    pub probe_frame: &'a probes::ProbeFrame,
    pub face_depth: bool,
    pub meshlet_all: &'a [u32],
    pub face_boards: &'a [sprites::Billboards],
}

/// What the probe faces' bind reads beyond their frame.
pub(super) struct ProbesBindIn<'f> {
    pub scene: &'f RenderScene,
    pub batches: &'f [Batch],
    pub probe_frame: &'f probes::ProbeFrame,
    pub face_depth: bool,
    pub face_water: &'f [Vec<water::WaterDraw>],
    pub face_fluids: &'f [Option<fluid3d::Fluid3dFrame>],
    pub probe_faces: &'f [[frame::CameraFrame; 6]],
    pub active_probes: &'f [ReflectionProbe],
    /// The faces' frame groups (frame_binds.rs).
    pub face_groups: &'f [wgpu::BindGroup],
    pub fx_group: &'f wgpu::BindGroup,
    pub glow_fx_group: &'f wgpu::BindGroup,
    pub probe_skinned: &'f [Vec<Batch>],
    pub terrain_draws: &'f [terrain::TerrainDraw],
    pub scatter_batches: &'f scatter::ScatterBatches,
    pub face_boards: &'f [sprites::Billboards],
    pub face_sprites: &'f [Vec<sprites::SpriteRun>],
    pub particle_frame: &'f particles_gpu::ParticleFrame,
    pub line_frame: &'f lines::LineFrame,
}

impl Pass for ProbesPass {
    /// Each face's depth prepass: the three targets of the camera's. Its
    /// faces and filtering are render passes alone (a meshlet face draws
    /// the culling's lists, made in the culling's compute pass).
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Probes,
        name: "reflection-probes",
        needs: Caps::MRT,
    };
    type State = probes::Probes;
    type Frame = ProbesFrame;
    type PlanIn<'a> = ProbesIn<'a>;
    type UploadIn<'a> = ListsMoved;
    type BindIn<'f> = ProbesBindIn<'f>;
    type Plan<'f> = ProbesPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.probes
    }

    /// Culls and sorts each due probe face's meshes.
    fn plan(
        r: &mut Renderer,
        ProbesIn {
            cull,
            dynamic,
            seen,
            probe_faces,
            active_probes,
            probe_frame,
            face_depth,
            meshlet_all,
            face_boards,
        }: ProbesIn<'_>,
    ) -> ProbesFrame {
        let r = &*r;
        let batches = seen.batches;
        let meshlet_gpu = r.rw.visibility.meshlet.as_ref();
        // Reflection probes: each due capture's faces culled, their
        // transparent meshes sorted back to front from the probe (probes.rs).
        let mut lists: Vec<DrawList> = Vec::new();
        let mut backgrounds = Vec::new();
        let mut blended: Vec<DrawList> = Vec::new();
        let mut views: Vec<u32> = Vec::new();
        for (d, cams) in probe_faces.iter().enumerate() {
            let probe = &active_probes[probe_frame.due[d].1];
            let eye = probe.position;
            for (face, f) in cams.iter().enumerate() {
                if !probe_frame.faces[d].contains(&face) {
                    views.push(0);
                    lists.push(DrawList::default());
                    backgrounds.push(StaticDraws::default());
                    blended.push(DrawList::default());
                    continue;
                }
                let frustum = Frustum::from_view_proj(f.view_proj);
                // A face with a depth prepass keeps its list (the prepass
                // draws it).
                let view = if face_depth {
                    0
                } else {
                    cull.vis.meshlet_view(
                        meshlet_gpu,
                        batches,
                        meshlet_gpu::MeshletView::seen(
                            frustum.planes(),
                            meshlet_all.to_vec(),
                            eye,
                            f.view_proj,
                            probe.face_size(),
                        ),
                    )
                };
                views.push(view);
                lists.push(
                    r.cull(
                        batches,
                        seen.spheres,
                        &mut cull.transforms,
                        &mut cull.origins,
                        &mut cull.cull_inside,
                        &frustum,
                        !seen.gpu_cull,
                        |b| !b.transparent && !(view > 0 && (seen.in_meshlet)(b)),
                    )
                    .0,
                );
                let mut bg = StaticDraws::default();
                if probe.mode == probes::ProbeMode::Realtime
                    && r.samples == 1
                    && probe.face_size() <= crate::sky_capture::CAPTURE_SIZE
                {
                    bg.key = shadow_cache::view_key(
                        &f.view_proj.to_cols_array_2d(),
                        [0.; 4],
                        eye,
                        probe.face_size(),
                    );
                    for &(i, first, count) in &lists.last().unwrap().ranges {
                        let b = &batches[i as usize];
                        let m = &r.rw.cache.materials[b.material];
                        if dynamic[i as usize]
                            || !m.occluder
                            || b.reveal
                            || b.foliage
                            || b.reach.is_none()
                            || b.shader.is_some()
                            || b.simulated
                        {
                            bg.moving.ranges.push((i, first, count));
                            continue;
                        }
                        let records = &cull.transforms[first as usize..(first + count) as usize];
                        let transforms = shadow_cache::hash_words(
                            bytemuck::cast_slice::<_, u32>(records).iter().copied(),
                        );
                        bg.key = og_core::hash::hash_words([
                            bg.key,
                            b.mesh as u64,
                            r.rw.cache.meshes[b.mesh].revision,
                            b.material as u64,
                            m.revision,
                            b.faces.mirrored as u64,
                            b.compact as u64,
                            transforms,
                        ]);
                        bg.rigid.ranges.push((i, first, count));
                    }
                }
                backgrounds.push(bg);
                blended.push(
                    r.sort_transparent(
                        batches,
                        seen.spheres,
                        seen.submission,
                        &mut cull.transforms,
                        &mut cull.origins,
                        &frustum,
                        eye,
                        f.forward,
                        u32::MAX,
                        &sprites::depths(&face_boards[6 * d + face].0),
                        |_, _| {},
                    )
                    .0,
                );
            }
        }
        ProbesFrame {
            lists,
            backgrounds,
            blended,
            views,
            ..Default::default()
        }
    }

    /// The faces' lists after the uploaded records' move.
    fn upload(_: &mut Renderer, frame: &mut ProbesFrame, moved: ListsMoved) {
        moved.apply(
            frame
                .backgrounds
                .iter_mut()
                .flat_map(|b| [&mut b.rigid, &mut b.moving]),
        );
        moved.apply(frame.lists.iter_mut().chain(frame.blended.iter_mut()));
    }

    /// Each due face's particle and line groups, then the pass's plan
    /// while a capture is due.
    fn bind<'f>(
        r: &'f Renderer,
        frame: &'f mut ProbesFrame,
        ProbesBindIn {
            scene,
            batches,
            probe_frame,
            face_depth,
            face_water,
            face_fluids,
            probe_faces,
            active_probes,
            face_groups,
            fx_group,
            glow_fx_group,
            probe_skinned,
            terrain_draws,
            scatter_batches,
            face_boards,
            face_sprites,
            particle_frame,
            line_frame,
        }: ProbesBindIn<'f>,
    ) -> Option<ProbesPlan<'f>> {
        // Each due probe face's particle and line groups over its own
        // camera's uniforms (probes.rs), updating cached buffers in place;
        // soft particles fade against the face's own depth prepass.
        let mut cache = r
            .probes
            .face_cameras
            .lock()
            .expect("probe face camera cache");
        let has_particles = particle_frame.has_draws();
        (frame.particle_groups, frame.line_groups) = probe_faces
            .iter()
            .enumerate()
            .flat_map(|(d, cams)| {
                let (slot, i) = probe_frame.due[d];
                let size = active_probes[i].face_size();
                let position = active_probes[i].position;
                let depth = if face_depth {
                    &r.probes.targets_of(slot).prepass.lindepth
                } else {
                    &r.post.far_depth
                };
                cams.iter().map(move |f| (f, position, size, depth))
            })
            .enumerate()
            .map(|(k, (f, position, size, depth))| {
                let (particles, lines) =
                    views::camera_gpu(f, position, (size, size), scene.frame.css_height);
                if k >= cache.len() {
                    let particle_buf = crate::traffic::create_buffer(
                        &r.device,
                        &wgpu::BufferDescriptor {
                            label: Some("probe face particles"),
                            size: std::mem::size_of_val(&particles) as u64,
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        },
                    );
                    let line_buf = crate::traffic::create_buffer(
                        &r.device,
                        &wgpu::BufferDescriptor {
                            label: Some("probe face lines"),
                            size: std::mem::size_of_val(&lines) as u64,
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: false,
                        },
                    );
                    let line_group = r.lines.view_group(&r.device, &line_buf);
                    cache.push(probes::FaceCameraCache {
                        particle_buf,
                        line_buf,
                        line_group,
                        particle_group: None,
                    });
                }
                let entry = &mut cache[k];
                crate::traffic::write_buffer(
                    &r.queue,
                    &entry.particle_buf,
                    0,
                    bytemuck::bytes_of(&particles),
                );
                crate::traffic::write_buffer(
                    &r.queue,
                    &entry.line_buf,
                    0,
                    bytemuck::bytes_of(&lines),
                );
                let pg = has_particles.then(|| {
                    if let Some((cached_depth, bg)) = &entry.particle_group
                        && cached_depth == depth
                    {
                        return bg.clone();
                    }
                    let bg = r.particles.gpu.draw_group_of(
                        &r.device,
                        &entry.particle_buf,
                        depth,
                        &r.post.white,
                    );
                    entry.particle_group = Some((depth.clone(), bg.clone()));
                    bg
                });
                (pg, entry.line_group.clone())
            })
            .unzip();
        drop(cache);
        let frame = &*frame;
        (!probe_frame.due.is_empty()).then(|| ProbesPlan {
            complete: &frame.complete,
            meshlet_views: &frame.views,
            batches,
            scene,
            probe_frame,
            face_depth,
            face_water,
            face_fluids,
            probe_faces,
            active_probes,
            face_groups,
            fx_group,
            probe_lists: &frame.lists,
            backgrounds: &frame.backgrounds,
            probe_skinned,
            terrain_indices: r.world.terrain.get().and_then(|x| x.index_buffer()),
            terrain_draws,
            scatter_batches,
            probe_blended: &frame.blended,
            face_boards,
            glow_fx_group,
            face_particle_groups: &frame.particle_groups,
            particle_frame,
            line_frame,
            face_line_groups: &frame.line_groups,
            face_sprites,
        })
    }

    fn encode<'f>(_: &Self::State, plan: &ProbesPlan<'f>, _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        cx.ctx.r.encode_probes(plan, cx);
    }
}
