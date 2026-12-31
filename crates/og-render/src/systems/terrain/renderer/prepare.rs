//! A frame's terrain: the blocks each view draws and what they read.

use super::*;
pub(crate) use crate::visibility::bounds::world_sphere;

impl TerrainRenderer {
    /// Uploads what changed and lays out this frame's levels for every
    /// terrain around `camera`. `textures` resolves a layer's texture
    /// handle to its view and revision (`None`: not a texture of this
    /// scene).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mips: &mut crate::mips::MipGenerator,
        scene: &crate::RenderScene,
        camera: Vec3,
        far: f32,
        target_height: u32,
        view_proj: Mat4,
        prev_view_proj: Mat4,
        textures: impl Fn(TextureHandle) -> Option<(&'t wgpu::TextureView, u64, bool)>,
    ) -> Result<Vec<TerrainDraw>, crate::RenderError> {
        self.forget_undrawn(scene);
        // A frame can be planned and left (draw_frame.rs, while the browser
        // compiles): what it was to write is written by the next.
        if std::mem::take(&mut self.unwritten) {
            for slot in &mut self.slots {
                slot.corners_content = None;
                if let Some(far) = &mut slot.far {
                    far.forget();
                }
            }
        }
        self.seams = self
            .features
            .contains(crate::pipeline_features::Features::SEAM)
            // (A captured frame has every feature, whatever it draws.)
            && scene.has_seams();
        if scene.world.terrains.is_empty() {
            self.uploads = 0;
            self.resident = 0;
            return Ok(Vec::new());
        }
        let view = TerrainView {
            camera,
            far,
            ..TerrainView::of(&scene.frame.camera, target_height)
        };
        self.sync(device, queue, scene, view)?;
        // Each terrain's clipmap from this view, and the ring sizes they draw
        // with in the index buffer (built again, all of them one after
        // another, when a new size is needed: rarely, ring sizes being few).
        let clipmaps: Vec<Option<TerrainClipmap>> = (0..scene.world.terrains.len())
            .map(|i| {
                // One not shown yet may still be measured beside the frame.
                let shown = scene.world.terrains[i].visible;
                shown.then(|| scene.terrain_clipmap(i, &view)).flatten()
            })
            .collect();
        let missing = |have: &[(u32, RingRanges)]| {
            clipmaps
                .iter()
                .flatten()
                .any(|c| !have.iter().any(|(n, _)| *n == c.ring))
        };
        if self.indices.as_ref().is_none_or(|(_, have)| missing(have)) {
            let mut rings: Vec<u32> = self
                .indices
                .as_ref()
                .map(|(_, have)| have.iter().map(|(n, _)| *n).collect())
                .unwrap_or_default();
            rings.extend(clipmaps.iter().flatten().map(|c| c.ring));
            rings.sort_unstable();
            rings.dedup();
            let mut idx = Vec::new();
            let mut have = Vec::new();
            for n in rings {
                let (i, r) = ring_indices(n);
                have.push((n, r.shifted(idx.len() as u32)));
                idx.extend(i);
            }
            let buffer = crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("terrain indices"),
                    contents: bytemuck::cast_slice(&idx),
                    usage: wgpu::BufferUsages::INDEX,
                },
            );
            self.indices = Some((buffer, have));
        }
        while self.slots.len() < scene.world.terrains.len() {
            self.slots.push(Slot {
                uniform: crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("terrain"),
                        size: std::mem::size_of::<TerrainGpu>() as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                ),
                levels: crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("terrain levels"),
                        size: LEVEL_STRIDE * MAX_TERRAIN_LEVELS as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                ),
                group: None,
                maps: None,
                corners: None,
                corners_content: None,
                corner_level_keys: [None; MAX_TERRAIN_LEVELS],
                uniform_hash: None,
                levels_hash: None,
                far: None,
            });
        }
        if self.marks.write(device, queue, scene, camera) {
            for slot in &mut self.slots {
                slot.corners = None;
            }
        }
        let mut draws = Vec::with_capacity(scene.world.terrains.len());
        for (ti, t) in scene.world.terrains.iter().enumerate() {
            if !t.visible {
                continue;
            }
            let di = t.terrain.index();
            let Some(Some(data)) = self.datas.get(di) else {
                return Err(crate::RenderError::InvalidHandle(format!("terrain {di}")));
            };
            let top = data.layout.levels - 1;
            let (ttx, ttz) = data.layout.tiles(top);
            let top_in = (0..ttz).all(|z| {
                (0..ttx).all(|x| data.by_tile.contains_key(&data.layout.index(top, x, z)))
            });
            if !top_in {
                // A streamed terrain whose top level has not arrived: nothing to draw yet.
                continue;
            }
            // Its layers, or the default ground's for none.
            let defaults;
            let tlayers: &[crate::TerrainLayer] = if t.layers.is_empty() {
                defaults = crate::TerrainLayer::defaults();
                &defaults
            } else {
                &t.layers
            };
            // The layers' maps, packed again only for the kind (albedo or normal) that changed.
            let count = tlayers.len().min(MAX_TERRAIN_LAYERS);
            let mut albedo_key: KindKey = [None; MAX_TERRAIN_LAYERS];
            let mut normal_key: KindKey = [None; MAX_TERRAIN_LAYERS];
            let mut maps: MapsKey = [None; 2 * MAX_TERRAIN_LAYERS];
            // Each layer's image's shape: its albedo's, else its normal map's.
            let mut shapes = [[1; 2]; MAX_TERRAIN_LAYERS];
            for (i, l) in tlayers.iter().take(MAX_TERRAIN_LAYERS).enumerate() {
                if let Some((view, ..)) = l.albedo.or(l.normal).and_then(&textures) {
                    shapes[i] = lowest_terms([view.texture().width(), view.texture().height()]);
                }
                if let Some(h) = l.albedo {
                    let Some((_, revision, _)) = textures(h) else {
                        return Err(crate::RenderError::InvalidHandle(format!(
                            "terrain layer {i} texture {}",
                            h.index()
                        )));
                    };
                    albedo_key[i] = Some((h, revision));
                    maps[i] = Some((h, revision));
                }
                if let Some(h) = l.normal {
                    let Some((_, revision, _)) = textures(h) else {
                        return Err(crate::RenderError::InvalidHandle(format!(
                            "terrain layer {i} texture {}",
                            h.index()
                        )));
                    };
                    normal_key[i] = Some((h, revision));
                    maps[MAX_TERRAIN_LAYERS + i] = Some((h, revision));
                }
            }
            let slot = &mut self.slots[ti];
            if slot
                .maps
                .as_ref()
                .is_none_or(|m| !m.matches(&albedo_key, &normal_key))
            {
                let prev = slot.maps.as_ref();
                slot.maps = Some(self.packer.pack(
                    device,
                    queue,
                    mips,
                    albedo_key,
                    normal_key,
                    prev,
                    |h| textures(h).map(|(v, _, ra)| (v, ra)),
                ));
            }
            let packed = slot.maps.as_ref().expect("packed above");
            let mut layers = [LayerGpu::default(); MAX_TERRAIN_LAYERS];
            for (i, l) in tlayers.iter().take(MAX_TERRAIN_LAYERS).enumerate() {
                // Its slices of the arrays in slope.w and altitude.w.
                let slices = packed.layers[i];
                let bits = layer_bits(
                    slices.albedo.is_some(),
                    slices.normal.is_some(),
                    slices.two_channel,
                ) | (u32::from(l.surface_only) << 3)
                    | (u32::from(slices.normal.is_some() && slices.normal_ra) << 4);
                let at = |slice: Option<u32>| slice.unwrap_or(0) as f32;
                layers[i] = LayerGpu {
                    color: l.color.extend(l.roughness.clamp(0.04, 1.0)).to_array(),
                    mapping: [
                        1.0 / l.tile.max(1e-3),
                        f32::from(l.triplanar),
                        l.normal_strength,
                        bits as f32,
                    ],
                    slope: [
                        l.slope[0],
                        l.slope[1],
                        l.slope_fade.max(0.0),
                        at(slices.albedo),
                    ],
                    altitude: [
                        l.altitude[0],
                        l.altitude[1],
                        l.altitude_fade.max(0.0),
                        at(slices.normal),
                    ],
                    offset: layer_offset(scene.frame.origin, l, shapes[i]),
                    ..layer_look(l, shapes[i], scene)
                };
            }
            let lay = data.layout;
            let model = t.transform;
            let n3 = glam::Mat3::from_mat4(model).inverse().transpose();
            let mut pyramid = [[0.0f32; 4]; MAX_TERRAIN_PYRAMID as usize];
            for k in 0..lay.levels {
                let (x, z) = lay.tiles(k);
                pyramid[k as usize] = [lay.first(k) as f32, x as f32, z as f32, 0.0];
            }
            let gpu = TerrainGpu {
                model: model.to_cols_array_2d(),
                normal: [
                    n3.x_axis.extend(0.0).to_array(),
                    n3.y_axis.extend(0.0).to_array(),
                    n3.z_axis.extend(0.0).to_array(),
                ],
                origin: model.w_axis.truncate().extend(count as f32).to_array(),
                extent: [lay.size.x, lay.size.y, lay.columns as f32, lay.rows as f32],
                params: [
                    t.height_blend.max(0.0),
                    f32::from(lay.control > 0),
                    f32::from(lay.holes),
                    f32::from(t.horizon_shadows),
                ],
                tiles: [
                    lay.tile as f32,
                    lay.control as f32,
                    lay.levels as f32,
                    lay.pages.max(1) as f32,
                ],
                displace: {
                    let across = horizontal_scale(model);
                    let up = model.y_axis.truncate().length().max(1e-6);
                    let reach = if t.displaces() {
                        t.displacement_distance / across
                    } else {
                        0.0
                    };
                    let lift = if self
                        .off
                        .contains(crate::pipeline_features::Features::WEATHER)
                    {
                        0.0
                    } else {
                        crate::terrain::snow_lift(scene)
                    };
                    [reach, up, up / across, lift]
                },
                view_proj: view_proj.to_cols_array_2d(),
                prev_view_proj: prev_view_proj.to_cols_array_2d(),
                pyramid,
                layers,
                quality: scene.frame.quality.terrain.uniform(),
                far: [
                    tlayers
                        .iter()
                        .take(MAX_TERRAIN_LAYERS)
                        .map(|l| l.macro_relief.clamp(0.0, 1.0))
                        .sum::<f32>()
                        / count.max(1) as f32,
                    horizontal_scale(model),
                ],
                expose_soil: f32::from(t.expose_soil),
                damp: t.moisture.open as f32 / og_cover::fixed::ONE as f32,
                water: {
                    let weather = !self
                        .off
                        .contains(crate::pipeline_features::Features::WEATHER);
                    let level = if weather {
                        crate::terrain::flood(scene)
                    } else {
                        0.0
                    };
                    [level, 0.0, 0.0, 0.0]
                },
                ring: {
                    let ring = data.capacity * lay.heights_side() * lay.heights_rows();
                    let laid = data.laid.as_ref().map_or(0, |_| ring + lay.ring_words());
                    [ring, lay.halo, lay.ring_channels(), laid]
                },
                track: [
                    t.tracks.bright,
                    t.tracks.smooth,
                    t.tracks.depth,
                    t.tracks.loose,
                ],
                track_edge: [t.tracks.ragged, t.tracks.wet, f32::from(lay.tracks), 0.0],
            };
            let slot = &mut self.slots[ti];
            let uniform_bytes = bytemuck::bytes_of(&gpu);
            let uniform_hash = hash_bytes(&[uniform_bytes]);
            if slot.uniform_hash != Some(uniform_hash) {
                crate::traffic::write_buffer(queue, &slot.uniform, 0, uniform_bytes);
                slot.uniform_hash = Some(uniform_hash);
            }

            // The levels are laid out in the terrain's own space: the camera
            // brought into it, the far plane by the terrain's horizontal scale.
            let clipmap = clipmaps[ti].clone().expect("a drawn terrain is laid out");
            let ranges = &self
                .indices
                .as_ref()
                .expect("made above")
                .1
                .iter()
                .find(|(n, _)| *n == clipmap.ring)
                .expect("its ring is in the buffer")
                .1;
            let unit = clipmap.unit;
            let lo = -lay.size * 0.5;
            let cam = clipmap.camera;
            let n = clipmap.ring;
            let list = clipmap.levels;
            // The camera's height in the terrain's space (the displacement's reach).
            let eye_y = model.inverse().transform_point3(camera).y;
            let morph_width = clipmap.morph_width;
            let corner_count = (n + 1) * (n + 1);
            let level_bytes_len = LEVEL_STRIDE as usize * list.len().max(1);
            self.level_scratch.clear();
            self.level_scratch.resize(level_bytes_len, 0);
            let mut out = Vec::with_capacity(list.len());
            // Each level's layout as its shadow sees it: not the camera's
            // continuous position, which moves its morph and relief alone.
            let mut layouts = Vec::with_capacity(list.len());
            // Per-level base fingerprint of fields `terrain_corners.wgsl` reads
            // (excluding `morph_start`, `morph_width`, and coarse offsets).
            let mut corner_bases = [0u64; MAX_TERRAIN_LEVELS];
            let (hmin, hmax) = data.range;
            let resident = resident_boxes(data);
            for (k, l) in list.iter().enumerate() {
                let g = LevelGpu {
                    center: [
                        l.center[0] as f32,
                        l.center[1] as f32,
                        l.step as f32,
                        k as f32,
                    ],
                    grid: [
                        n as f32,
                        l.morph_start,
                        if l.morph { morph_width } else { 0.0 },
                        0.0,
                    ],
                    camera: [cam.x, cam.y, unit, eye_y],
                    corners: {
                        let coarse = list.get(k + 1).map_or([0.0; 2], |c| c.center);
                        [
                            coarse[0] as f32,
                            coarse[1] as f32,
                            (k as u32 * corner_count) as f32,
                            ((k as u32 + 1).min(list.len() as u32 - 1) * corner_count) as f32,
                        ]
                    },
                };
                let at = k * LEVEL_STRIDE as usize;
                self.level_scratch[at..at + std::mem::size_of::<LevelGpu>()]
                    .copy_from_slice(bytemuck::bytes_of(&g));
                layouts.push(hash_bytes(&[
                    bytemuck::bytes_of(&g.center),
                    bytemuck::bytes_of(&g.grid),
                    bytemuck::bytes_of(&g.corners),
                    bytemuck::bytes_of(&[g.camera[2]]),
                ]));
                corner_bases[k] = hash_bytes(&[
                    bytemuck::bytes_of(&g.center),
                    bytemuck::bytes_of(&[g.grid[0], g.corners[2], g.camera[2]]),
                ]);
                let ring = match l.hole {
                    None => &ranges.variants[0],
                    Some((ox, oz)) => &ranges.variants[1 + (ox + 2 * oz) as usize],
                };
                let mut blocks = [Vec::new(), Vec::new()];
                for ((mut a, mut b), r) in level_blocks(l, n, unit, lay.size, (hmin, hmax))
                    .into_iter()
                    .zip(&ring.blocks)
                {
                    (a.y, b.y) = block_range(&resident, a, b).unwrap_or((hmin, hmax));
                    let (lo, hi) = world_box(model, a, b);
                    // A block wholly off the terrain clamps to its
                    // edge: zero-area triangles, never drawn.
                    let off = a.x >= b.x || a.z >= b.z;
                    let r = if off { r.start..r.start } else { r.clone() };
                    blocks[usize::from(self.marks.touch(lo, hi))].push((r, lo, hi));
                }
                // Bounds: the level's square on the terrain, its height range.
                let half = n as f64 * 0.5 * l.step;
                let a = Vec2::new(
                    ((l.center[0] - half).max(0.0) * unit as f64) as f32,
                    ((l.center[1] - half).max(0.0) * unit as f64) as f32,
                );
                let b = Vec2::new(
                    ((l.center[0] + half) * unit as f64).min(lay.size.x as f64) as f32,
                    ((l.center[1] + half) * unit as f64).min(lay.size.y as f64) as f32,
                );
                let box_min = Vec3::new(lo.x + a.x, hmin, lo.y + a.y);
                let box_max = Vec3::new(lo.x + b.x, hmax, lo.y + b.y);
                let (center, radius) = world_sphere(model, box_min, box_max);
                out.push(LevelDraw {
                    offset: (k as u64 * LEVEL_STRIDE) as u32,
                    center,
                    radius,
                    blocks,
                    skirt: ranges.skirt_of(l, n, lay.size / unit),
                });
            }
            let levels_hash = hash_bytes(&[&self.level_scratch]);
            if slot.levels_hash != Some(levels_hash) {
                crate::traffic::write_buffer(queue, &slot.levels, 0, &self.level_scratch);
                slot.levels_hash = Some(levels_hash);
            }
            // The corner cache: linear storage buffer on Tier::Full
            // (`Caps::VERTEX_STORAGE`), or a data texture on Compat.
            let needed = corner_count * list.len().max(1) as u32;
            let mut corners_reallocated = false;
            if slot
                .corners
                .as_ref()
                .is_none_or(|(have, ..)| have.capacity() < needed)
            {
                corners_reallocated = true;
                let (backing, read, write) = if self.vertex_storage {
                    let cap = needed.next_power_of_two().max(64);
                    let buffer = crate::traffic::create_buffer(
                        device,
                        &wgpu::BufferDescriptor {
                            label: Some("terrain corners"),
                            size: u64::from(cap) * 16,
                            usage: wgpu::BufferUsages::STORAGE,
                            mapped_at_creation: false,
                        },
                    );
                    let (read, write) = corner_groups(
                        device,
                        [&self.corners_layout, &self.corners_write_layout],
                        buffer.as_entire_binding(),
                        &self.marks.buffer,
                    );
                    (CornersBacking::Buffer { buffer, cap }, read, write)
                } else {
                    let texture = crate::gpu::data_texture::DataTexture::new(
                        device,
                        "terrain corners",
                        CORNERS_FORMAT,
                        needed,
                        wgpu::TextureUsages::STORAGE_BINDING,
                    );
                    let view = wgpu::BindingResource::TextureView(&texture.view);
                    let (read, write) = corner_groups(
                        device,
                        [&self.corners_layout, &self.corners_write_layout],
                        view,
                        &self.marks.buffer,
                    );
                    (CornersBacking::Texture(texture), read, write)
                };
                slot.corners = Some((backing, read, write));
            }
            let key: GroupKey = (di, data.generation, maps);
            self.far.albedo(device, di, data, &mut slot.far);
            let far = slot.far.as_mut().expect("made above");
            let packed = slot.maps.as_ref().expect("packed above");
            let control = data.control.as_ref().map_or(&self.white_array, |c| &c.1);
            let level = wgpu::BufferBinding {
                buffer: &slot.levels,
                offset: 0,
                size: wgpu::BufferSize::new(std::mem::size_of::<LevelGpu>() as u64),
            };
            let entries = [
                (0, slot.uniform.as_entire_binding()),
                (1, wgpu::BindingResource::Buffer(level)),
                (2, data.heights.as_entire_binding()),
                (3, wgpu::BindingResource::TextureView(&data.normals_view)),
                (4, wgpu::BindingResource::TextureView(control)),
                (5, wgpu::BindingResource::TextureView(&packed.albedo)),
                (6, wgpu::BindingResource::TextureView(&packed.normal)),
                (7, wgpu::BindingResource::Sampler(&self.layer_sampler)),
                (8, wgpu::BindingResource::Sampler(&self.map_sampler)),
                (9, data.table.as_entire_binding()),
            ]
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
            let group_changed = slot.group.as_ref().is_none_or(|(k, _)| *k != key);
            if group_changed {
                let mut all = entries.to_vec();
                all.push(wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::TextureView(&far.view),
                });
                all.push(wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&self.rock_detail),
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("terrain"),
                    layout: &self.layout,
                    entries: &all,
                });
                slot.group = Some((key, group));
            }
            // Every pass draws its levels from the corner cache and the far
            // albedo the frame fills first: while their pipelines are not
            // ready the terrain is left out, so no pass draws from an
            // unfilled cache (gpu/deferred.rs).
            let corners_ready = self.passes.corners.ready().is_some();
            let far_ready = self.far.ready();
            if !corners_ready || !far_ready {
                slot.corners_content = None;
                slot.corner_level_keys = [None; MAX_TERRAIN_LEVELS];
                continue;
            }
            // What the far albedo's blend reads beyond each tile: the
            // layers' look and maps, the height blend, the quality, and the
            // world-space transform (origin-invariant so render-origin shifts
            // do not invalidate baked far albedo tiles).
            let look = far_look_hash(
                &gpu.layers,
                &gpu.params,
                &gpu.quality,
                &gpu.far,
                &gpu.model,
                scene.frame.origin,
                &maps,
            );
            let far_bake = self.far.bake(
                device,
                queue,
                data,
                far,
                look,
                scene.frame.origin,
                key,
                &entries,
            );
            // Fingerprint the terrain's content: everything
            // `terrain_corners.wgsl` reads but its levels (and not
            // view_proj/prev_view_proj, so camera rotation alone does
            // not invalidate the cache): heights, edits, streamed pages,
            // layers, snow and flood. Without the streamed pages it is the
            // surface its shadow is of, however finely that is drawn: a page
            // that comes, fades in or goes turns the level drawn there.
            let (surface, content) = {
                use std::hash::{Hash, Hasher};
                let mut h = std::hash::DefaultHasher::new();
                di.hash(&mut h);
                data.generation.hash(&mut h);
                data.revision.hash(&mut h);
                key.0.hash(&mut h);
                key.1.hash(&mut h);
                key.2.hash(&mut h);
                bytemuck::bytes_of(&gpu.model).hash(&mut h);
                bytemuck::bytes_of(&gpu.normal).hash(&mut h);
                bytemuck::bytes_of(&gpu.origin).hash(&mut h);
                bytemuck::bytes_of(&gpu.extent).hash(&mut h);
                bytemuck::bytes_of(&gpu.params).hash(&mut h);
                bytemuck::bytes_of(&gpu.tiles).hash(&mut h);
                bytemuck::bytes_of(&gpu.displace).hash(&mut h);
                bytemuck::bytes_of(&gpu.pyramid).hash(&mut h);
                bytemuck::bytes_of(&gpu.layers).hash(&mut h);
                bytemuck::bytes_of(&gpu.quality).hash(&mut h);
                bytemuck::bytes_of(&gpu.water).hash(&mut h);
                let surface = h.finish();
                data.table_rev.hash(&mut h);
                (surface, h.finish())
            };
            // Per-level corner-cache invalidation: `corner_bases[k]` excludes
            // `morph_start`, and when surface displacement is active only levels
            // whose used corners can fall within `reach` depend on continuous
            // camera position/height.
            let content_key = (content, corner_count, needed);
            if corners_reallocated || group_changed || slot.corners_content != Some(content_key) {
                slot.corners_content = Some(content_key);
                slot.corner_level_keys = [None; MAX_TERRAIN_LEVELS];
            }
            let reach = gpu.displace[0];
            let cam_pos = [cam.x, cam.y, eye_y];
            let mut corners_dirty_mask = 0u32;
            // The marks in the ground each level's used corners stand in: none
            // past the displacement's reach.
            let mut marks_in = [0u64; MAX_TERRAIN_LEVELS];
            debug_assert!(list.len() <= MAX_TERRAIN_LEVELS);
            for (k, l) in list.iter().enumerate() {
                let finer = k.checked_sub(1).map(|p| &list[p]);
                let in_reach =
                    level_in_displacement_reach(reach, cam, unit, lay.size, l.step, finer);
                if in_reach {
                    let across = Vec2::splat(n as f32 * 0.5 * l.step as f32 * unit);
                    let middle = lo + Vec2::from(l.center.map(|v| v as f32)) * unit;
                    let (a, b) = (middle - across, middle + across);
                    let (a, b) =
                        world_box(model, Vec3::new(a.x, hmin, a.y), Vec3::new(b.x, hmax, b.y));
                    let scale = model.x_axis.truncate().length();
                    let ring = [level_hole(unit, l.step, finer), reach].map(|r| r * scale);
                    marks_in[k] = self.marks.hash([a, b], camera, ring);
                }
                let level_key = if in_reach {
                    hash_bytes(&[
                        bytemuck::bytes_of(&[corner_bases[k], 1u64, marks_in[k]]),
                        bytemuck::bytes_of(&cam_pos),
                    ])
                } else {
                    hash_bytes(&[bytemuck::bytes_of(&[corner_bases[k], 0u64])])
                };
                if slot.corner_level_keys[k] != Some(level_key) {
                    slot.corner_level_keys[k] = Some(level_key);
                    corners_dirty_mask |= 1u32 << k;
                }
            }
            slot.corner_level_keys[list.len()..].fill(None);
            let shadow_parts = if t.cast_shadows {
                out.iter()
                    .zip(&layouts)
                    .zip(marks_in)
                    .map(|((l, &layout), marks)| {
                        let sphere = l.center.extend(l.radius).to_array();
                        let hash = hash_bytes(&[
                            bytemuck::bytes_of(&[content, layout, marks]),
                            bytemuck::bytes_of(&sphere),
                        ]);
                        crate::shadow_cache::Part {
                            hash,
                            surface,
                            sphere: (l.center, l.radius),
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };
            self.unwritten |= corners_dirty_mask != 0 || far_bake.is_some();
            let (_, corners, corners_write) = slot.corners.as_ref().expect("made above");
            draws.push(TerrainDraw {
                group: slot.group.as_ref().expect("made above").1.clone(),
                corners: corners.clone(),
                corners_write: corners_write.clone(),
                corner_count,
                corners_dirty_mask,
                has_holes: lay.holes,
                shares_prepass_depth: self.passes.shares_depth(),
                features: self.features_of(scene),
                levels: out,
                cast_shadows: t.cast_shadows,
                shadow_parts,
                content,
                surface,
                mirrored: crate::mirrors(&t.transform),
                terrain: ti,
                far_bake,
                stamps: Vec::new(),
                stamp_group: None,
            });
        }
        self.prepare_stamps(device, queue, scene, &mut draws);
        Ok(draws)
    }
}

/// The groups of the corner cache `corners`, by their layouts: to read it,
/// and to write it from the marks in the ground.
fn corner_groups(
    device: &wgpu::Device,
    [read, write]: [&wgpu::BindGroupLayout; 2],
    corners: wgpu::BindingResource<'_>,
    marks: &wgpu::Buffer,
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let group = |layout, entries: &[wgpu::BindGroupEntry]| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain corners"),
            layout,
            entries,
        })
    };
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    let written = [
        entry(0, corners.clone()),
        entry(1, marks.as_entire_binding()),
    ];
    (group(read, &[entry(1, corners)]), group(write, &written))
}

/// Origin-invariant fingerprint of what `terrain_far_bake.wgsl` reads beyond
/// each tile: layer shading (excluding origin-derived UV/hex/detail offsets),
/// params, quality, far settings, world-space transform, and packed layer maps.
pub(super) fn far_look_hash(
    layers: &[LayerGpu],
    params: &[f32; 4],
    quality: &[f32; 4],
    far: &[f32; 2],
    model: &[[f32; 4]; 4],
    origin: Vec3,
    maps: &MapsKey,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    for &layer in layers {
        let LayerGpu {
            color,
            mapping,
            slope,
            altitude,
            offset,
            look,
            hex: _,
            hex_base: _,
            detail,
            macro_color,
            shape,
            // Drawn from its marks alone, never in the far albedo.
            pressed: _,
        } = layer;
        bytemuck::bytes_of(&color).hash(&mut h);
        bytemuck::bytes_of(&mapping).hash(&mut h);
        bytemuck::bytes_of(&slope).hash(&mut h);
        bytemuck::bytes_of(&altitude).hash(&mut h);
        offset[3].to_bits().hash(&mut h);
        bytemuck::bytes_of(&look).hash(&mut h);
        detail[3].to_bits().hash(&mut h);
        bytemuck::bytes_of(&macro_color).hash(&mut h);
        bytemuck::bytes_of(&shape).hash(&mut h);
    }
    bytemuck::bytes_of(params).hash(&mut h);
    bytemuck::bytes_of(quality).hash(&mut h);
    bytemuck::bytes_of(far).hash(&mut h);
    bytemuck::bytes_of(&model[0]).hash(&mut h);
    bytemuck::bytes_of(&model[1]).hash(&mut h);
    bytemuck::bytes_of(&model[2]).hash(&mut h);
    model[3][3].to_bits().hash(&mut h);
    for a in 0..3 {
        let v = f64::from(model[3][a]) + f64::from(origin[a]);
        let canon = if v == 0.0 { 0.0f64 } else { v };
        canon.to_bits().hash(&mut h);
    }
    maps.hash(&mut h);
    h.finish()
}

/// A hash of `parts`, in order.
pub(crate) fn hash_bytes(parts: &[&[u8]]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    for p in parts {
        p.hash(&mut h);
    }
    h.finish()
}

/// A layer's `mapping.w` (terrain.wgsl `TerrainLayerGpu`): which maps it
/// has, and whether its normal map holds x and y alone (its callers add 8
/// for a surface-only layer).
fn layer_bits(albedo: bool, normal: bool, two_channel: bool) -> u32 {
    u32::from(albedo) | (u32::from(normal) << 1) | (u32::from(normal && two_channel) << 2)
}

/// Every resident tile's square in the terrain's space (grown by one of
/// its level's samples: its border) and its height range.
pub(super) fn resident_boxes(data: &GpuData) -> Vec<(Vec2, Vec2, (f32, f32))> {
    let lay = &data.layout;
    let cell = lay.cell();
    let lo = -lay.size * 0.5;
    data.slots
        .iter()
        .flatten()
        .filter_map(|st| {
            let (k, tx, tz) = lay.locate(st.tile)?;
            let span = (lay.tile * lay.step(k)) as f32;
            let border = lay.step(k) as f32;
            let a = Vec2::new(tx as f32 * span - border, tz as f32 * span - border);
            let b = a + Vec2::splat(span + 2.0 * border);
            Some((lo + a * cell, lo + b * cell, st.data.range))
        })
        .collect()
}

/// The heights a clipmap block from `a` to `b` (the terrain's space) can
/// draw: each point is drawn from a resident tile (the finest there, or
/// mixed with its parent while it fades in), so the union of the ranges
/// of the resident tiles it meets; `None` when it meets none.
pub(super) fn block_range(
    resident: &[(Vec2, Vec2, (f32, f32))],
    a: Vec3,
    b: Vec3,
) -> Option<(f32, f32)> {
    resident
        .iter()
        .filter(|(lo, hi, _)| lo.x <= b.x && hi.x >= a.x && lo.y <= b.z && hi.y >= a.z)
        .map(|(_, _, r)| *r)
        .reduce(|p, q| (p.0.min(q.0), p.1.max(q.1)))
}

/// The world box (min, max) around a box in the terrain's space.
pub(crate) fn world_box(model: Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    (0..8).fold((Vec3::MAX, Vec3::MIN), |(a, b), i| {
        let corner = Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        );
        let p = model.transform_point3(corner);
        (a.min(p), b.max(p))
    })
}

/// A layer's `offset`: its uv at the scene's origin ([`uv_offset`]), w its
/// displacement.
pub(super) fn layer_offset(origin: Vec3, l: &crate::TerrainLayer, [_, down]: [u32; 2]) -> [f32; 4] {
    let mut o = uv_offset(origin, l.tile, f64::from(down));
    o[3] = if l.displacement.is_finite() {
        l.displacement
    } else {
        0.0
    };
    o
}

/// An image's width and height, divided by what divides both.
fn lowest_terms([width, height]: [u32; 2]) -> [u32; 2] {
    let (mut a, mut b) = (width.max(1), height.max(1));
    while b > 0 {
        (a, b) = (b, a % b);
    }
    [width.max(1) / a, height.max(1) / a]
}

/// A layer's uv (in `tile`s) at the scene's origin, in f64 and without the
/// whole `repeat`s, so the layers sample the same texels wherever the origin
/// is (`origin.rs`): zero at the world's zero. An image of `a` by `b` in
/// lowest terms is `b / a` tiles long, so the fewest whole tiles in which it
/// repeats both ways are `b`.
pub(in super::super) fn uv_offset(origin: Vec3, tile: f32, repeat: f64) -> [f32; 4] {
    // The shader's own repeats per metre (`mapping.x`, f32).
    let k = f64::from(1.0 / tile.max(1e-3));
    let at = |o: f32| (f64::from(o) * k).rem_euclid(repeat) as f32;
    [at(origin.x), at(origin.y), at(origin.z), 0.0]
}

/// Whether any corner of a clipmap level of `step` that can be drawn (or read
/// as a coarser morph target by the `finer` one) may fall within `reach` metres of
/// the camera for surface displacement fade.
pub(super) fn level_in_displacement_reach(
    reach: f32,
    cam: Vec2,
    unit: f32,
    terrain_size: Vec2,
    step: f64,
    finer: Option<&crate::fields::ground::TerrainLevel>,
) -> bool {
    if reach <= 0.0 {
        return false;
    }
    let cam_m = cam * unit;
    let dx = (0.0f32 - cam_m.x).max(cam_m.x - terrain_size.x).max(0.0);
    let dz = (0.0f32 - cam_m.y).max(cam_m.y - terrain_size.y).max(0.0);
    if dx * dx + dz * dz >= reach * reach {
        return false;
    }
    let hole = level_hole(unit, step, finer);
    hole < reach
}

/// How far round the camera (m) no corner of a level of `step` is used: the
/// `finer` one draws there, and has not begun to morph into it.
fn level_hole(unit: f32, step: f64, finer: Option<&crate::fields::ground::TerrainLevel>) -> f32 {
    finer.filter(|f| f.morph).map_or(0.0, |f| {
        (f.morph_start.max(0.0) * f.step as f32 - 4.0 * step as f32).max(0.0) * unit
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_look_hash_is_invariant_under_origin_shift() {
        let mut l0 = LayerGpu {
            color: [0.4, 0.5, 0.3, 0.8],
            mapping: [0.25, 1.0, 0.0, 3.0],
            slope: [0.0, 1.0, 0.1, 0.2],
            altitude: [-10.0, 100.0, 5.0, 0.5],
            offset: [0.0, 0.0, 0.0, 0.12],
            look: [0.5, 0.4, 0.3, 0.2],
            hex: [[0.0; 4]; 3],
            hex_base: [[0; 4]; 2],
            detail: [0.0, 0.0, 0.0, 0.25],
            macro_color: [0.2, 0.3, 0.4, 0.1],
            shape: [4.0, 0.15, 0.0, 0.0],
            pressed: [0.0; 4],
        };
        let params = [0.2, 0.0, 0.0, 0.0];
        let quality = [1.0, 0.5, 0.0, 0.0];
        let far = [200.0, 400.0];
        let maps: MapsKey = [None; 32];
        let origin0 = Vec3::ZERO;
        let model0 = Mat4::from_translation(Vec3::new(128.0, 16.0, -64.0)).to_cols_array_2d();

        let h0 = far_look_hash(&[l0], &params, &quality, &far, &model0, origin0, &maps);

        // Shift render origin by an exact grid multiple and update origin-derived fields.
        let delta = Vec3::new(4096.0, -512.0, 8192.0);
        let origin1 = origin0 + delta;
        let model1 =
            Mat4::from_translation(Vec3::new(128.0, 16.0, -64.0) - delta).to_cols_array_2d();
        let mut l1 = l0;
        let uv = uv_offset(origin1, 4.0, 1.0);
        l1.offset = [uv[0], uv[1], uv[2], l0.offset[3]];
        l1.hex = [[0.1, 0.2, 0.3, 0.4]; 3];
        l1.hex_base = [[12, -34, 56, 78]; 2];
        l1.detail = [0.7, 0.8, 0.9, l0.detail[3]];

        let h1 = far_look_hash(&[l1], &params, &quality, &far, &model1, origin1, &maps);
        assert_eq!(h0, h1);

        // Independent world-space terrain translation must invalidate the hash.
        let model_moved =
            Mat4::from_translation(Vec3::new(129.0, 16.0, -64.0) - delta).to_cols_array_2d();
        let h_moved = far_look_hash(&[l1], &params, &quality, &far, &model_moved, origin1, &maps);
        assert_ne!(h0, h_moved);

        // Non-origin layer field (e.g. color or displacement offset[3]) must invalidate.
        l0.offset[3] = 0.25;
        let h_disp = far_look_hash(&[l0], &params, &quality, &far, &model0, origin0, &maps);
        assert_ne!(h0, h_disp);
    }

    #[test]
    fn unsaid_beds_come_and_go_with_a_stylised_look() {
        let mut scene = crate::RenderScene::new();
        let unsaid = crate::TerrainLayer {
            tile: 5.0,
            ..Default::default()
        };
        let said = crate::TerrainLayer {
            bedding: Some(2.0),
            ..unsaid
        };
        let mut beds = |toon| {
            scene.look.stylise.material.toon = toon;
            [unsaid, said].map(|l| layer_look(&l, [1, 1], &scene).shape[2])
        };
        assert_eq!(beds(false), [1.5, 2.0]);
        assert_eq!(beds(true), [0.0, 2.0]);
        assert_eq!(beds(false), [1.5, 2.0]);
    }

    #[test]
    fn displacement_reach_excludes_coarse_levels_outside_reach() {
        let size = Vec2::new(2048.0, 2048.0);
        let cam = Vec2::new(1024.0, 1024.0);
        let unit = 1.0;
        let reach = 40.0;
        let fine = crate::fields::ground::TerrainLevel {
            center: [1024.0, 1024.0],
            step: 1.0,
            hole: None,
            morph: true,
            morph_start: 16.0,
        };
        let coarse_near = crate::fields::ground::TerrainLevel {
            center: [1024.0, 1024.0],
            step: 2.0,
            hole: Some((0, 0)),
            morph: true,
            morph_start: 32.0,
        };
        let coarse_far = crate::fields::ground::TerrainLevel {
            center: [1024.0, 1024.0],
            step: 4.0,
            hole: Some((0, 0)),
            morph: true,
            morph_start: 64.0,
        };
        let coarse_borderline = crate::fields::ground::TerrainLevel {
            center: [1024.0, 1024.0],
            step: 2.0,
            hole: Some((0, 0)),
            morph: true,
            morph_start: 24.0,
        };
        assert!(level_in_displacement_reach(
            reach, cam, unit, size, fine.step, None
        ));
        assert!(level_in_displacement_reach(
            reach,
            cam,
            unit,
            size,
            coarse_near.step,
            Some(&fine)
        ));
        // Previous level's morph_start * step = 32 * 2 = 64m, minus 4 * 4m = 48m >= 40m reach.
        assert!(!level_in_displacement_reach(
            reach,
            cam,
            unit,
            size,
            coarse_far.step,
            Some(&coarse_near)
        ));
        // Within 4 * step snap+coarse margin: 24 * 2 - 4 * 4 = 32m < 40m reach -> still in reach.
        assert!(level_in_displacement_reach(
            reach,
            cam,
            unit,
            size,
            coarse_far.step,
            Some(&coarse_borderline)
        ));
        // Displacement disabled: never in reach.
        assert!(!level_in_displacement_reach(
            0.0, cam, unit, size, fine.step, None
        ));
    }
}
