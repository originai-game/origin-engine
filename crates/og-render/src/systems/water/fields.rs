use super::*;

impl WaterRenderer {
    /// The FFT seas of this frame's distinct sea surfaces (up to 4 distinct
    /// wind/swell/choppiness/shore configurations), planned at `seconds` for
    /// [`WaterRenderer::encode_fields`]. Returns one `Option<(fft_index, FftSea)>`
    /// per entry in `waters`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fft_seas(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        waters: &[Water],
        cascades: u32,
        seconds: f64,
        camera: &crate::Camera,
        origin: Vec3,
        caustic_grid: &wgpu::Buffer,
    ) -> Vec<Option<(usize, FftSea)>> {
        use crate::ocean_fft::FftOcean;
        const MAX_SEAS: usize = 4;
        let mut assigned = vec![None; waters.len()];
        if !self.compute {
            return assigned;
        }
        // Collect distinct sea keys in scene order (first water with each key drives it).
        type Key = (Vec2, f32, f32, u32, usize);
        let mut distinct: Vec<(Key, usize, og_env::ocean::Ocean)> = Vec::new();
        for (idx, w) in waters.iter().enumerate() {
            let Some(sea) = ocean(w) else {
                continue;
            };
            let shore_id = w
                .shore
                .as_ref()
                .map_or(0, |s| Arc::as_ptr(&s.field) as usize);
            let key: Key = (w.wind, w.swell, w.choppiness, cascades, shore_id);
            if !distinct.iter().any(|(k, ..)| *k == key) && distinct.len() < MAX_SEAS {
                distinct.push((key, idx, sea));
            }
        }
        if distinct.is_empty() {
            self.ffts.clear();
            return assigned;
        }
        // Reuse matching FftOcean entries (by exact key first, else matching cascades)
        // to preserve persistent foam and avoid reallocating GPU textures.
        let mut prev = std::mem::take(&mut self.ffts);
        let mut next: Vec<(FftOcean, FftSea)> = Vec::with_capacity(distinct.len());
        let mut pending: Vec<Option<(FftOcean, FftSea)>> =
            (0..distinct.len()).map(|_| None).collect();
        for (di, (key, ..)) in distinct.iter().enumerate() {
            if let Some(pos) = prev.iter().position(|(_, f)| f.key == *key) {
                pending[di] = Some(prev.remove(pos));
            }
        }
        for (di, (key, wi, sea)) in distinct.iter().enumerate() {
            let entry = if let Some(found) = pending[di].take() {
                found
            } else {
                let water = &waters[*wi];
                let mut fft =
                    if let Some(pos) = prev.iter().position(|(f, _)| f.cascades() == cascades) {
                        prev.remove(pos).0
                    } else {
                        FftOcean::new(device, cascades)
                    };
                let built = sea_spectrum(water, sea, cascades);
                fft.set_spectrum(queue, &built);
                let mut tiles = [0.0; 3];
                for (t, c) in tiles.iter_mut().zip(&built.cascades) {
                    *t = c.size;
                }
                let mut bands = [0.0; 4];
                for (b, c) in bands.iter_mut().zip(&built.cascades) {
                    *b = (c.band.lo.max(1e-6) * c.band.hi).sqrt() as f32;
                }
                let info = FftSea {
                    key: *key,
                    bands,
                    tiles,
                    tail: built.tail_slope_variance as f32,
                    foam: foam_thresholds(water),
                };
                (fft, info)
            };
            next.push(entry);
        }
        self.ffts = next;

        let world = |v: Vec3| glam::DVec2::new(f64::from(v.x), f64::from(v.z));
        let mut total_steps = 0u32;
        let mut planned_caustics = false;
        for (fi, (_, wi, _)) in distinct.iter().enumerate() {
            let water = &waters[*wi];
            let (fft, info) = &mut self.ffts[fi];
            let info = *info;
            let foam_sea = crate::ocean_fft::foam::FoamSea {
                cascades: cascade_uv(Some(info), origin),
                bands: info.bands,
                wind: water.wind,
                thresholds: info.foam.laid,
                gains: [info.foam.gains[0], info.foam.gains[1]],
                least_gain: FOAM_GAIN,
                streaks: water.foam_streaks,
            };
            let steps = fft.advance(
                device,
                queue,
                seconds,
                world(camera.position) + world(origin),
                world(origin),
                &foam_sea,
                &|at| ocean_gpu(water, at, origin).1,
                (shore_view(&self.shores, &self.no_shore, water), &|at| {
                    shore_gpu(water, at)
                }),
            );
            total_steps = total_steps.saturating_add(steps as u32);
            // W2: the first sea with caustics writes its curvature about the camera.
            if !planned_caustics && water.caustics > 0.0 && self.compute && !self.caustics_left_out
            {
                let pass = self
                    .caustics
                    .get_or_insert_with(|| CausticsPass::new(device));
                let params = CausticsGpu {
                    grid: self::caustic_grid(camera.position, origin),
                    sea: [fft.cascades() as f32, 0.0, 0.0, 0.0],
                    cascades: cascade_uv(Some(info), origin),
                    swell: ocean_gpu(water, seconds, origin).1,
                };
                pass.plan(device, queue, &fft.view, &params, caustic_grid);
                planned_caustics = true;
            }
        }
        self.foam_steps = total_steps;

        for (idx, w) in waters.iter().enumerate() {
            if ocean(w).is_none() {
                continue;
            }
            let shore_id = w
                .shore
                .as_ref()
                .map_or(0, |s| Arc::as_ptr(&s.field) as usize);
            let key: Key = (w.wind, w.swell, w.choppiness, cascades, shore_id);
            let fi = distinct.iter().position(|(k, ..)| *k == key).unwrap_or(0);
            assigned[idx] = Some((fi, self.ffts[fi].1));
        }
        assigned
    }

    /// Records the compute [`WaterRenderer::prepare`] planned, in the
    /// frame's encoder before any pass that draws water or reads the
    /// caustics: every active sea's fields and foam, its caustics, the wakes,
    /// each rippling surface's ripples. Answers the GPU queries they wrote.
    pub(crate) fn encode_fields(
        &mut self,
        encoder: &mut crate::Encoder,
    ) -> Option<std::ops::Range<u32>> {
        let q0 = encoder.used();
        for (fft, _) in &mut self.ffts {
            fft.encode(encoder);
        }
        if let Some(caustics) = &mut self.caustics {
            caustics.encode(encoder);
        }
        if let Some(wakes) = &mut self.wakes {
            wakes.encode(encoder);
        }
        if let Some(pipe) = &self.pool_pipeline {
            for pools in self.rivers.iter_mut().filter_map(|m| m.pools.as_mut()) {
                pools.encode(encoder, pipe);
            }
        }
        if let Some(pipes) = &self.ripple_pipelines {
            for ripples in self.slots.iter_mut().filter_map(|s| s.ripples.as_mut()) {
                ripples.encode(encoder, pipes);
            }
        }
        // Each sea's clipmap grid, after the wakes its waves carry (sea_grid_fill): the fills this frame's
        // prepare planned, once (a frame without water prepares none).
        let fills = std::mem::take(&mut self.grid_fills);
        if let (Some((_, none, fill)), false) = (&self.grid, fills.is_empty()) {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sea grid"),
                timestamp_writes: None,
            });
            pass.set_pipeline(fill.wait());
            for (read, out, [x, y, z]) in &fills {
                pass.set_bind_group(0, none, &[]);
                pass.set_bind_group(1, read, &[]);
                pass.set_bind_group(2, out, &[]);
                pass.dispatch_workgroups(*x, *y, *z);
            }
        }
        (encoder.timed() && encoder.used() > q0).then(|| q0..encoder.used())
    }

    /// The drawn sea's height at `points` (frame xz) as the last frame drew
    /// its first sea (`probe_sea` in water_sea.wgsl): submitted, into a buffer to
    /// map, per point (the drawn height, the sea's function there, what the
    /// vertices leave out of it, the wakes' share). None without a sea that
    /// frame.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn probe_sea(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        points: &[Vec2],
    ) -> Option<wgpu::Buffer> {
        use crate::deferred::AsModule;
        let group = self.last_sea.as_ref()?;
        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let io_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water probe"),
            entries: &[storage(0, true), storage(1, false)],
        });
        let empty = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water probe"),
            entries: &[],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water probe"),
            bind_group_layouts: &[Some(&empty), Some(&self.layout), Some(&io_layout)],
            immediate_size: 0,
        });
        let pipeline = crate::traffic::create_compute_pipeline(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("water probe"),
                layout: Some(&pl),
                module: self.module.module(),
                entry_point: Some("probe_sea"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        let input: Vec<[f32; 2]> = points.iter().map(|p| p.to_array()).collect();
        let input = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("water probe in"),
                contents: bytemuck::cast_slice(&input),
                usage: wgpu::BufferUsages::STORAGE,
            },
        );
        let size = (points.len().max(1) * 16) as u64;
        let output = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water probe out"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        );
        let read = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water probe read"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let io = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water probe"),
            layout: &io_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        let none = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water probe"),
            layout: &empty,
            entries: &[],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("water probe"),
        });
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &none, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.set_bind_group(2, &io, &[]);
            pass.dispatch_workgroups((points.len() as u32).div_ceil(64), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &read, 0, size);
        queue.submit([encoder.finish()]);
        Some(read)
    }
}
