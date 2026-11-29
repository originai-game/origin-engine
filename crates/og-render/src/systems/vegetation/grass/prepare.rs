//! A frame's grass: each field's chunks planned, generated and uploaded.

use super::*;

impl GrassRenderer {
    /// A field's buffers holding at least `slices` slices (made again,
    /// larger, when not).
    fn field_gpu(&mut self, device: &wgpu::Device, slot: usize, slices: u32) {
        if self.fields.get(slot).is_some_and(|f| f.slice_cap >= slices) {
            return;
        }
        let slice_cap = slices.next_power_of_two().clamp(64, MAX_SLICES);
        let blade_cap = (slice_cap * SLICE).min(MAX_BLADES);
        let make = |label, size: u64, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let uniform = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let generator = make(
            "grass generate",
            std::mem::size_of::<GenGpu>() as u64,
            uniform,
        );
        let draw = make("grass", std::mem::size_of::<DrawGpu>() as u64, uniform);
        let slices_buf = make("grass slices", slice_cap as u64 * 16, storage);
        let scratch = make(
            "grass scratch",
            slice_cap as u64 * SLICE as u64 * 16,
            wgpu::BufferUsages::STORAGE,
        );
        let counts = make(
            "grass counts",
            slice_cap as u64 * 12,
            wgpu::BufferUsages::STORAGE,
        );
        let (gen_instances, draw_instances);
        let _instances_tex;
        let _instances_buf;
        if self.vertex_storage {
            _instances_buf = Some(make(
                "grass blades",
                (blade_cap as u64 + 1) * 16,
                wgpu::BufferUsages::STORAGE,
            ));
            _instances_tex = None;
            let buf = _instances_buf.as_ref().expect("created above");
            gen_instances = buf.as_entire_binding();
            draw_instances = buf.as_entire_binding();
        } else {
            _instances_tex = Some(crate::gpu::data_texture::DataTexture::new(
                device,
                "grass blades",
                wgpu::TextureFormat::Rgba32Uint,
                blade_cap + 1,
                wgpu::TextureUsages::STORAGE_BINDING,
            ));
            _instances_buf = None;
            let tex = _instances_tex.as_ref().expect("created above");
            gen_instances = wgpu::BindingResource::TextureView(&tex.view);
            draw_instances = wgpu::BindingResource::TextureView(&tex.view);
        }
        let draws = make(
            "grass draws",
            60,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let mut gen_entries: Vec<_> = [&generator, &self.tile, &slices_buf, &scratch, &counts]
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect();
        gen_entries.push(wgpu::BindGroupEntry {
            binding: 5,
            resource: gen_instances,
        });
        gen_entries.push(wgpu::BindGroupEntry {
            binding: 6,
            resource: draws.as_entire_binding(),
        });
        gen_entries.push(wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::TextureView(&self.wind_field),
        });
        gen_entries.push(wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::TextureView(&self.trample),
        });
        let gen_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grass generate"),
            layout: &self.gen_layout,
            entries: &gen_entries,
        });
        let draw_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grass"),
            layout: &self.draw_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: draw.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: draw_instances,
                },
            ],
        });
        let f = FieldGpu {
            generator,
            draw,
            slices: slices_buf,
            slices_held: Default::default(),
            draws,
            slice_cap,
            blade_cap,
            gen_group,
            draw_group,
        };
        if slot < self.fields.len() {
            self.fields[slot] = f;
        } else {
            self.fields.push(f);
        }
    }

    /// Plans this frame's fields over the drawn terrains and writes their
    /// uniforms and slices.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        terrain: &dyn GroundGpu,
        terrain_draws: &[impl GroundDraw],
        view: GrassView,
        frustum: &crate::frame::Frustum,
        textures: &dyn Fn(crate::TextureHandle) -> Option<&'t wgpu::TextureView>,
    ) -> GrassFrame {
        let mut frame = GrassFrame::default();
        let previous = self.last_tick.unwrap_or(scene.frame.tick);
        self.last_tick = (!scene.world.grass.is_empty()).then_some(scene.frame.tick);
        let wind = crate::wind::field_gpu(
            scene.atmosphere.wind,
            scene.frame.tick,
            previous,
            scene.frame.tick_rate,
            scene.frame.origin,
            view.wind_grid,
        );
        let l = scene
            .lighting
            .light
            .direction_to_light
            .normalize_or(Vec3::Y);
        let sun_on = scene.lighting.light.intensity > 0.0;
        // Where a blade's shadow lands, per metre of its height.
        let reach = Vec3::new(-l.x, -l.y, -l.z) / l.y.max(0.2);
        let lod_rows = LOD_ROWS;
        // The clearings nearest the camera, in the frame's space.
        let mut clearings: Vec<(f32, (glam::Mat4, Vec3))> = scene
            .world
            .scatter_clearings
            .iter()
            .filter_map(|c| {
                let d = c.transform.w_axis.truncate().distance_squared(view.camera);
                c.local().map(|l| (d, l))
            })
            .collect();
        og_core::sort::sort_by(&mut clearings, |a, b| a.0.total_cmp(&b.0));
        clearings.truncate(crate::scatter_place::MAX_CLEARINGS);
        let mut clearing = [[[0.0; 4]; 4]; crate::scatter_place::MAX_CLEARINGS];
        let mut clearing_half = [[0.0; 4]; crate::scatter_place::MAX_CLEARINGS];
        for (i, (_, (m, half))) in clearings.iter().enumerate() {
            clearing[i] = m.to_cols_array_2d();
            clearing_half[i] = half.extend(0.0).to_array();
        }
        // Nearest planar/sea waters and river/lake OBBs for `Grass.avoidWater`.
        let any_avoid_water = scene.world.grass.iter().any(|d| d.grass.avoid_water > 0.0);
        let mut planar_waters: Vec<(f32, Mat4, Vec2)> = Vec::new();
        let mut water_obbs: Vec<(f32, [f32; 4], [f32; 4])> = Vec::new();
        if any_avoid_water {
            let cam_xz = Vec2::new(view.camera.x, view.camera.z);
            for w in &scene.world.water {
                if let Some(r) = &w.river {
                    let pts = r.points();
                    let widths = r.widths();
                    let mut i = 0usize;
                    while i + 1 < pts.len() {
                        let a = pts[i];
                        let mut j = i + 1;
                        let mut max_w = widths[i].max(widths[j]);
                        let mut max_y = a.y.max(pts[j].y);
                        let dir0 = Vec2::new(pts[j].x - a.x, pts[j].z - a.z).normalize_or_zero();
                        while j + 1 < pts.len() {
                            let next = pts[j + 1];
                            let chord = Vec2::new(next.x - a.x, next.z - a.z);
                            if chord.length() > 14.0 {
                                break;
                            }
                            let step =
                                Vec2::new(next.x - pts[j].x, next.z - pts[j].z).normalize_or_zero();
                            if dir0.dot(step) < 0.96 {
                                break;
                            }
                            j += 1;
                            max_w = max_w.max(widths[j]);
                            max_y = max_y.max(next.y);
                        }
                        let b = pts[j];
                        let mid = (a + b) * 0.5;
                        let d = Vec2::new(b.x - a.x, b.z - a.z);
                        let len = d.length();
                        let yaw = d.y.atan2(d.x);
                        let half_len = len * 0.5 + max_w * 0.25;
                        let half_w = max_w * 0.5;
                        let dist2 = (Vec2::new(mid.x, mid.z) - cam_xz).length_squared();
                        water_obbs.push((
                            (dist2.sqrt() - half_len.max(half_w)).max(0.0),
                            [mid.x, max_y, mid.z, yaw],
                            [half_len, half_w, 0.0, 0.0],
                        ));
                        i = j;
                    }
                } else if let Some(mf) = &w.mesh_field {
                    let (lo, hi) = mf.bounds_xz();
                    let mid = (lo + hi) * 0.5;
                    let half = (hi - lo) * 0.5;
                    let dist = (cam_xz.clamp(lo, hi) - cam_xz).length();
                    water_obbs.push((
                        dist,
                        [mid.x, mf.mean_y(), mid.y, 0.0],
                        [half.x, half.y, 0.0, 0.0],
                    ));
                } else if w.mesh.is_none() && w.transform.determinant().abs() > 1e-12 {
                    let dist = if w.endless {
                        0.0
                    } else {
                        w.transform.w_axis.truncate().distance_squared(view.camera)
                    };
                    let half = if w.endless {
                        Vec2::splat(1e30)
                    } else {
                        w.size * 0.5
                    };
                    planar_waters.push((dist, w.transform.inverse(), half));
                }
            }
            og_core::sort::sort_by(&mut planar_waters, |a, b| a.0.total_cmp(&b.0));
            planar_waters.truncate(crate::scatter_place::MAX_WATERS);
            og_core::sort::sort_by(&mut water_obbs, |a, b| a.0.total_cmp(&b.0));
            water_obbs.truncate(MAX_WATER_BOXES);
        }
        let mut water_mat = [[[0.0; 4]; 4]; crate::scatter_place::MAX_WATERS];
        let mut water_half = [[0.0; 4]; crate::scatter_place::MAX_WATERS];
        for (i, (_, m, half)) in planar_waters.iter().enumerate() {
            water_mat[i] = m.to_cols_array_2d();
            water_half[i] = [half.x, half.y, 0.0, 0.0];
        }
        let mut water_obb_pose = [[0.0; 4]; MAX_WATER_BOXES];
        let mut water_obb_half = [[0.0; 4]; MAX_WATER_BOXES];
        for (i, (_, pose, half)) in water_obbs.iter().enumerate() {
            water_obb_pose[i] = *pose;
            water_obb_half[i] = *half;
        }
        for d in &scene.world.grass {
            let g = d.grass;
            let Some(t) = scene.world.terrains.get(d.terrain) else {
                continue;
            };
            let Some(k) = terrain_draws
                .iter()
                .position(|td| td.terrain() == d.terrain)
            else {
                continue;
            };
            let td = &terrain_draws[k];
            let Some((size, range)) = terrain.extent_of(t.terrain.index()) else {
                continue;
            };
            if !g.usable() || (g.layer as usize) >= t.layers.len().max(1) {
                continue;
            }
            let Some(terrain_layout) = terrain.group_layout(td.arrayed()) else {
                continue;
            };
            let a = usize::from(td.arrayed());
            if self.generate[a].is_none() {
                self.generate[a] = Some(self.make_generate(device, terrain_layout, td.arrayed()));
            }
            // Its blades are generated each frame and drawn from that: while
            // the generate pipelines are not ready the field is left out, so
            // no pass draws blades nothing generated (gpu/deferred.rs).
            if self.generate[a]
                .as_ref()
                .is_some_and(|g| g.ready().is_none())
            {
                continue;
            }
            // Its draw pipelines are made the first frame it is in the
            // scene, as its generate pipelines are, not when its first
            // blades come in reach: a cold driver compiles them for over a
            // second, a stall in the frame the camera reaches the field.
            if self.pipelines.is_none() {
                self.pipelines = Some(self.make_pipelines(device));
            }
            let cast = g.cast_shadows && scene.lighting.light.cast_shadows && sun_on;
            // With its shadow: the box swept along the sun's reach.
            let shadow = reach * g.tallest() * f32::from(u8::from(cast));
            let visible = |lo: Vec3, hi: Vec3| {
                frustum.intersects_box(lo.min(lo + shadow), hi.max(hi + shadow))
            };
            let Plan { slices, density } = plan(
                &g,
                &PlanView {
                    model: t.transform,
                    size,
                    range,
                    camera: view.camera,
                    orthographic: view.frame.orthographic,
                    visible: &visible,
                },
            );
            if slices.is_empty() {
                continue;
            }
            let slot = frame.fields.len();
            self.field_gpu(device, slot, slices.len() as u32);
            let f = &mut self.fields[slot];
            let along = horizontal_scale(t.transform);
            let layout = FieldLayout::new(&g, along);
            let lod = DistanceLod::for_radius(g.distance);
            let extent = g.distance + g.tallest() * 4.0 + CHUNK;
            let origin = view.camera.extend(extent).to_array();
            let planes = frustum.planes();
            let generator = GenGpu {
                planes: std::array::from_fn(|i| {
                    planes.get(i).copied().unwrap_or(Vec4::ZERO).to_array()
                }),
                eye: view
                    .camera
                    .extend(f32::from(u8::from(view.frame.orthographic)))
                    .to_array(),
                origin,
                lod: [lod.lod_start[0], lod.lod_start[1], lod.band, lod.radius],
                lod_density: [
                    lod.density_at[0],
                    lod.density_at[1],
                    lod.mid_range,
                    lod.fade_start,
                ],
                field: [
                    layout.candidates,
                    layout.density,
                    layout.tile,
                    layout.tiles_per_side as f32,
                ],
                chunk: [layout.chunk, g.layer as f32, seed_bits(g.seed), lod.widest],
                shape: [
                    g.tallest(),
                    g.height_variation.clamp(0.0, 1.0),
                    g.lean,
                    g.clump_lean,
                ],
                clump: [
                    g.clump_size.max(0.05) / along,
                    g.tufts.clamp(0.0, 1.0),
                    HEIGHT_RANGE,
                    g.widest(),
                ],
                shadow: reach.extend(f32::from(u8::from(cast))).to_array(),
                motion: [
                    g.sway.max(0.0),
                    g.stiffness.clamp(0.0, 1.0),
                    density,
                    g.recovery.max(0.0),
                ],
                trample: view.trample,
                kinds: kinds_gen(&g),
                maps: [
                    f32::from(u8::from(g.type_map.is_some())),
                    f32::from(u8::from(g.density_map.is_some())),
                    f32::from(u8::from(g.height_map.is_some())),
                    clearings.len() as f32,
                ],
                clearing,
                clearing_half,
                water_avoid: [
                    g.avoid_water.max(0.0),
                    planar_waters.len() as f32,
                    water_obbs.len() as f32,
                    0.0,
                ],
                water: water_mat,
                water_half,
                water_obb_pose,
                water_obb_half,
                counts: [
                    slices.len() as u32,
                    f.blade_cap,
                    lod_rows[0],
                    lod_rows[1] | (lod_rows[2] << 8),
                ],
                wind,
            };
            let proj = view.frame.proj;
            let per_pixel = 2.0 / (proj.y_axis.y.abs().max(1e-6) * view.height.max(1) as f32);
            let [base_color, tip_color, dry_color, variation] = look_gpu(&g);
            let draw = DrawGpu {
                view_proj: view.frame.view_proj.to_cols_array_2d(),
                prev_view_proj: view.prev_view_proj.to_cols_array_2d(),
                eye: generator.eye,
                forward: view.frame.forward.extend(per_pixel).to_array(),
                origin,
                limits: [
                    HEIGHT_RANGE,
                    MIN_WIDTH_PX,
                    TURN_TO_EYE,
                    // Without the weather on surfaces no snow lies on it.
                    if self
                        .off
                        .contains(crate::pipeline_features::Features::WEATHER)
                    {
                        0.0
                    } else {
                        snow_weight(scene)
                    },
                ],
                sun: l.extend(f32::from(u8::from(sun_on))).to_array(),
                shape: [
                    g.tallest(),
                    g.widest(),
                    g.curve.clamp(0.0, 1.0),
                    g.flutter.max(0.0),
                ],
                base_color,
                tip_color,
                dry_color,
                variation,
                rows: [lod_rows[0], lod_rows[1], lod_rows[2], 0],
                // The canopy the sun crosses to reach a blade's lower part
                // (grass.wgsl grass_canopy).
                canopy: {
                    let [extinction, top] = canopy(&g);
                    [extinction, top, 0.0, 0.0]
                },
                kinds: kinds_draw(&g),
                wind,
            };
            crate::traffic::write_buffer(queue, &f.generator, 0, bytemuck::bytes_of(&generator));
            crate::traffic::write_buffer(queue, &f.draw, 0, bytemuck::bytes_of(&draw));
            let bytes: &[u8] = bytemuck::cast_slice(&slices);
            f.slices_held.write_all(queue, &f.slices, bytes);
            let view_of =
                |m: Option<crate::TextureHandle>| m.and_then(textures).unwrap_or(&self.white);
            let maps = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("grass maps"),
                layout: &self.maps_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view_of(g.type_map)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(view_of(g.density_map)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(view_of(g.height_map)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.map_sampler),
                    },
                ],
            });
            frame.fields.push(GrassField {
                slot,
                maps,
                terrain_draw: k,
                arrayed: td.arrayed(),
                slices: slices.len() as u32,
                cast,
                // A level starts half a dither band before its distance;
                // a blade there reaches up to its length towards the
                // camera and throws its shadow `shadow` further.
                shades_from: lod.lod_start.map(|d| {
                    let blade = g.tallest() * (1.0 + g.lean.abs() + g.clump_lean.abs());
                    d - lod.band * 0.5 - blade - shadow.length()
                }),
            });
        }
        frame
    }
}
