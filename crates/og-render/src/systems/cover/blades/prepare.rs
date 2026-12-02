//! A frame's grass: each field's chunks filled where the view needs them
//! and its draws listed.

use super::cache::{Chunk, fill_key};
use super::*;

/// The level-0 tiles of `layout` under the terrain-space rectangle
/// `a`..`b` (from its centre), and one sample around it.
fn level0_under(
    layout: &og_render_data::terrain_tiles::TerrainLayout,
    a: Vec2,
    b: Vec2,
) -> Vec<u32> {
    let half = layout.size * 0.5;
    let size = layout.cell() * layout.tile as f32;
    let (tx, tz) = layout.tiles(0);
    let pad = layout.cell();
    let lo = ((a - pad + half) / size).floor().max(Vec2::ZERO);
    let hi = ((b + pad + half) / size).floor();
    let mut out = Vec::new();
    for z in (lo.y as u32)..=((hi.y.max(0.0) as u32).min(tz - 1)) {
        for x in (lo.x as u32)..=((hi.x.max(0.0) as u32).min(tx - 1)) {
            out.push(layout.index(0, x, z));
        }
    }
    out
}

/// The scene's water surfaces as boxes the blades keep out of, in the
/// frame's space (each to its box's, its surface at the box's y 0, and its
/// half extents): planar waters, lakes by their outline's bounds, rivers by
/// runs of their course, in the scene's order.
fn water_boxes(scene: &crate::RenderScene) -> Vec<(Mat4, Vec3)> {
    let mut out = Vec::new();
    let turned =
        |mid: Vec3, yaw: f32| (Mat4::from_translation(mid) * Mat4::from_rotation_y(-yaw)).inverse();
    for w in &scene.world.water {
        if let crate::WaterForm::River(r) = &w.form {
            let pts = r.course.points();
            let widths = r.course.widths();
            let mut i = 0usize;
            while i + 1 < pts.len() {
                let a = pts[i];
                let mut j = i + 1;
                let mut max_w = widths[i].max(widths[j]);
                let mut max_y = a.y.max(pts[j].y);
                let dir0 = Vec2::new(pts[j].x - a.x, pts[j].z - a.z).normalize_or_zero();
                while j + 1 < pts.len() {
                    let next = pts[j + 1];
                    if Vec2::new(next.x - a.x, next.z - a.z).length() > 14.0 {
                        break;
                    }
                    let step = Vec2::new(next.x - pts[j].x, next.z - pts[j].z).normalize_or_zero();
                    if dir0.dot(step) < 0.96 {
                        break;
                    }
                    j += 1;
                    max_w = max_w.max(widths[j]);
                    max_y = max_y.max(next.y);
                }
                let b = pts[j];
                let d = Vec2::new(b.x - a.x, b.z - a.z);
                let mid = Vec3::new((a.x + b.x) * 0.5, max_y, (a.z + b.z) * 0.5);
                let half = Vec3::new(d.length() * 0.5 + max_w * 0.25, 1e6, max_w * 0.5);
                out.push((turned(mid, d.y.atan2(d.x)), half));
                i = j;
            }
        } else if let crate::WaterForm::Lake(crate::LakeForm {
            outline: crate::LakeOutline::Mesh { field: mf, .. },
            ..
        }) = &w.form
        {
            let (lo, hi) = mf.bounds_xz();
            let mid = (lo + hi) * 0.5;
            let half = (hi - lo) * 0.5;
            out.push((
                turned(Vec3::new(mid.x, mf.mean_y(), mid.y), 0.0),
                Vec3::new(half.x, 1e6, half.y),
            ));
        } else if let Some(half) = crate::water::rect_half(w)
            && w.transform.determinant().abs() > 1e-12
        {
            out.push((
                w.transform.inverse(),
                Vec3::new(half.x.min(1e6), 1e6, half.y.min(1e6)),
            ));
        }
    }
    out
}

impl GrassRenderer {
    /// Plans this frame's fields over the drawn terrains: fills the chunks
    /// the view needs and has not, lists the draws, and writes their
    /// uniforms.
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
        let now_s = scene.frame.render_time_s();
        let previous = self.last_time.unwrap_or(now_s);
        self.last_time = (!scene.world.grass.is_empty()).then_some(now_s);
        let wind = crate::wind::field_gpu_at(
            scene.atmosphere.wind,
            now_s,
            previous,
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
        let (sources, revisions) = scene.terrain_sources();
        let budget = crate::VegetationBudget::of(scene.frame.quality.vegetation);
        let distance = budget.blade_reach;
        let rows = [
            budget.blade_segments.clamp(1, LOD_ROWS[0]),
            LOD_ROWS[1],
            LOD_ROWS[2],
        ];
        // The clearings and waters the fill keeps blades out of, in the
        // frame's space (each to its box's, and its half extents), in the
        // scene's order: a chunk keeps what it was filled with.
        let clearings: Vec<(Mat4, Vec3)> = scene
            .world
            .scatter_clearings
            .iter()
            .filter_map(|c| c.local())
            .take(og_cover::rules::MAX_BOXES)
            .collect();
        let waters = water_boxes(scene);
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
            let di = t.terrain.index();
            let Some((size, range)) = terrain.extent_of(di) else {
                continue;
            };
            let Some(tiles) = sources.get(di).and_then(|s| s.layout().ok()) else {
                continue;
            };
            if !g.usable() {
                continue;
            }
            let Some(terrain_layout) = terrain.group_layout() else {
                continue;
            };
            if self.fill.is_none() {
                self.fill = Some(self.make_fill(device, terrain_layout));
            }
            // Its draw pipelines are made the first frame it is in the
            // scene, as its fill pipelines are, not when its first blades
            // come in reach: a cold driver compiles them for over a second.
            if self.pipelines.is_none() {
                self.pipelines = Some(self.make_pipelines(device));
            }
            // While the fill pipelines are not ready the field is left out,
            // so no pass draws chunks nothing filled (gpu/deferred.rs).
            if self.fill.as_ref().is_some_and(|f| f.ready().is_none()) {
                continue;
            }
            let cast = budget.blade_cascades > 0 && scene.lighting.light.cast_shadows && sun_on;
            let blades = g.density * budget.blade_density;
            // With its shadow: the box swept along the sun's reach.
            let shadow = reach * g.tallest() * f32::from(u8::from(cast));
            let visible = |lo: Vec3, hi: Vec3| {
                frustum.intersects_box(lo.min(lo + shadow), hi.max(hi + shadow))
            };
            let views = chunks(
                &g,
                blades,
                distance,
                &PlanView {
                    model: t.transform,
                    size,
                    range,
                    camera: view.camera,
                    orthographic: view.frame.orthographic,
                    visible: &visible,
                },
            );
            let along = horizontal_scale(t.transform);
            let layout = FieldLayout::new(blades, along);
            let mut lod = DistanceLod::for_radius(distance);
            lod.lod_start[1] = budget.strip_start.min(distance);
            let cells = layout.tiles_per_side * layout.tiles_per_side;
            // The share of the tile's points the densest spot keeps.
            let keep = (layout.density / layout.candidates).clamp(0.0, 1.0);
            let share_at = |near: f32| {
                if view.frame.orthographic {
                    1.0
                } else {
                    lod.falloff(near)
                }
            };
            let pages_of = |level: u32| (level_points(level, keep) * cells).div_ceil(PAGE);
            // The plan's share: halved while the drawn chunks at their
            // levels would not fit the pool, so the field still reaches
            // `distance`, thinner everywhere.
            let mut density = 1.0f32;
            let need = |density: f32| -> u32 {
                views
                    .iter()
                    .filter(|c| c.drawn)
                    .map(|c| share_at(c.near) * density)
                    .filter(|s| *s > 0.0)
                    .map(|s| pages_of(level_of(s)))
                    .sum()
            };
            while need(density) > POOL_BLADES / PAGE && density > 1.0 / 64.0 {
                density *= 0.5;
            }
            let pages = need(density) + need(density) / 4;
            let slot = frame.fields.len();
            let base = [
                layout.candidates,
                layout.density,
                layout.tile,
                layout.tiles_per_side as f32,
            ];
            let low = range.0 - 1.0;
            let span = range.1 - range.0 + 2.0;
            let mut fill = FillGpu {
                counts: [0; 4],
                field: base,
                chunk: [layout.chunk, g.layers as f32, seed_bits(g.seed), g.widest()],
                shape: [g.tallest(), g.height_variation.clamp(0.0, 1.0), 0.0, 0.0],
                clump: [
                    g.clump_size.max(0.05) / along,
                    g.tufts.clamp(0.0, 1.0),
                    low,
                    span,
                ],
                kinds: kinds_gen(&g),
                maps: [
                    f32::from(u8::from(g.type_map.is_some())),
                    f32::from(u8::from(g.density_map.is_some())),
                    f32::from(u8::from(g.height_map.is_some())),
                    0.0,
                ],
            };
            // Where blades grow: the placement kernel's chance (og-cover),
            // the same rule the cover field weighs this field by.
            let cover = crate::systems::cover::ground::ground_of(&tiles, &t.layers);
            let mut ground = cover.ground.clone();
            let to_terrain = |m: &Mat4| *m * t.transform;
            ground.clearings = clearings
                .iter()
                .map(|(m, half)| crate::cover_place::box_of(to_terrain(m), *half, size))
                .collect();
            ground.waters = waters
                .iter()
                .take(og_cover::rules::MAX_BOXES)
                .map(|(m, half)| crate::cover_place::box_of(to_terrain(m), *half, size))
                .collect();
            let mut rule = crate::systems::cover::field_inputs::rule_of(
                g.layers,
                crate::systems::cover::field_inputs::BLADE_EDGE,
                g.density.max(1e-3).sqrt().recip(),
                (0.0, 0.0),
                g.seed,
            );
            rule.avoid_water =
                (g.avoid_water > 0.0).then(|| og_cover::raster::height_of(g.avoid_water));
            let no_area = og_cover::grid::Area {
                lo: [0, 0],
                hi: [1, 1],
            };
            let Ok(job) = og_cover::gpu::job(&ground, &[rule], &cover.rasters, no_area, no_area)
            else {
                continue;
            };
            // Everything the fill reads but the terrain's tiles: a change
            // refills every chunk.
            let handle = |m: Option<crate::TextureHandle>| m.map_or(u64::MAX, |h| h.index() as u64);
            let key = fill_key(&[
                bytemuck::bytes_of(&fill),
                bytemuck::bytes_of(&job.gpu),
                bytemuck::bytes_of(&t.transform.to_cols_array()),
                &(di as u64).to_le_bytes(),
                &revisions[di].to_le_bytes(),
                &handle(g.type_map).to_le_bytes(),
                &handle(g.density_map).to_le_bytes(),
                &handle(g.height_map).to_le_bytes(),
            ]);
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
            // Without the weather on surfaces no snow lies on it.
            let snow = if self
                .off
                .contains(crate::pipeline_features::Features::WEATHER)
            {
                0.0
            } else {
                snow_weight(scene)
            };
            let cache = self.field_cache(
                device,
                slot,
                pages,
                FILL_SLICES.min(pages * PAGE / SLICE + 64),
            );
            if cache.key != key {
                cache.flush();
                cache.key = key;
            }
            cache.density = density;
            cache.frame += 1;
            let now = cache.frame;
            // Chunks out of reach go.
            let reached: std::collections::BTreeSet<[u32; 2]> =
                views.iter().map(|c| c.at).collect();
            let gone: Vec<[u32; 2]> = cache
                .chunks
                .keys()
                .filter(|at| !reached.contains(*at))
                .copied()
                .collect();
            for at in gone {
                cache.evict(at);
            }
            // The chunks to fill, nearest first, within the frame's budget.
            let mut jobs: Vec<[[u32; 4]; 2]> = Vec::new();
            let mut slices: Vec<[u32; 4]> = Vec::new();
            let half = size * 0.5;
            for c in views.iter().filter(|c| c.drawn) {
                let share = share_at(c.near) * density;
                if share <= 0.0 {
                    continue;
                }
                let level = level_of(share);
                let a = Vec2::new(c.at[0] as f32, c.at[1] as f32) * layout.chunk - half;
                let Some(under) =
                    terrain.level0_slots(di, &level0_under(&tiles, a, a + layout.chunk))
                else {
                    continue;
                };
                let tiles_key = fill_key(&[bytemuck::cast_slice(
                    &under.iter().map(|u| *u as u64).collect::<Vec<_>>(),
                )]);
                if let Some(held) = cache.chunks.get_mut(&c.at) {
                    held.seen = now;
                    if held.level <= level && held.tiles == tiles_key {
                        continue;
                    }
                }
                let points = level_points(level, keep);
                let candidates = points * cells;
                let n = candidates.div_ceil(SLICE);
                if slices.len() as u32 + n > cache.slice_cap {
                    continue;
                }
                cache.evict(c.at);
                let wanted = candidates.div_ceil(PAGE);
                let mut first = cache.take_pages(wanted);
                // Room from the chunks the view does not draw, longest unseen first.
                while first.is_none() {
                    let Some(old) = cache
                        .chunks
                        .iter()
                        .filter(|(_, h)| h.seen < now)
                        .min_by_key(|(at, h)| (h.seen, **at))
                        .map(|(at, _)| *at)
                    else {
                        break;
                    };
                    cache.evict(old);
                    first = cache.take_pages(wanted);
                }
                let (Some(first), Some(table)) = (first, cache.free_tables.pop()) else {
                    if let Some(first) = first {
                        cache.used[first as usize..(first + wanted) as usize].fill(false);
                    }
                    continue;
                };
                cache.chunks.insert(
                    c.at,
                    Chunk {
                        level,
                        first_page: first,
                        pages: wanted,
                        table,
                        tiles: tiles_key,
                        seen: now,
                    },
                );
                let job = jobs.len() as u32;
                jobs.push([
                    [c.at[0], c.at[1], first * PAGE, candidates],
                    [table, slices.len() as u32, n, points],
                ]);
                for s in 0..n {
                    let at = s * SLICE;
                    slices.push([job, at, SLICE.min(candidates - at), 0]);
                }
            }
            // The draws: each held chunk the view draws at each level of
            // detail its ground spans, the prefix its nearest point keeps.
            let mut records: Vec<[u32; 4]> = Vec::new();
            let mut draws_in: Vec<[u32; 4]> = Vec::new();
            let mut levels: Vec<u8> = Vec::new();
            let starts = [
                f32::NEG_INFINITY,
                lod.lod_start[0],
                lod.lod_start[1],
                f32::INFINITY,
            ];
            'draws: for c in views.iter().filter(|c| c.drawn) {
                let Some(held) = cache.chunks.get(&c.at) else {
                    continue;
                };
                let share = share_at(c.near) * density;
                if share <= 0.0 {
                    continue;
                }
                let points =
                    level_points(level_of(share), keep).min(level_points(held.level, keep));
                let corner = Vec2::new(c.at[0] as f32, c.at[1] as f32) * layout.chunk - half;
                for l in 0..3u32 {
                    let spans = if view.frame.orthographic {
                        l == 0
                    } else {
                        c.near < starts[l as usize + 1] + lod.band * 0.5
                            && c.far > starts[l as usize] - lod.band * 0.5
                    };
                    if !spans {
                        continue;
                    }
                    if records.len() as u32 >= MAX_DRAWS {
                        break 'draws;
                    }
                    records.push([
                        held.first_page * PAGE,
                        corner.x.to_bits(),
                        corner.y.to_bits(),
                        0,
                    ]);
                    draws_in.push([held.table, points, l, 0]);
                    levels.push(l as u8);
                }
            }
            if records.is_empty() && jobs.is_empty() {
                continue;
            }
            fill.counts = [
                jobs.len() as u32,
                2 * jobs.len() as u32,
                slices.len() as u32,
                MAX_CHUNKS * BUCKETS,
            ];
            let proj = view.frame.proj;
            let per_pixel = 2.0 / (proj.y_axis.y.abs().max(1e-6) * view.height.max(1) as f32);
            let [base_color, tip_color, dry_color, variation] = look_gpu(&g, distance);
            let [extinction, top] = canopy(&g);
            let draw = DrawGpu {
                view_proj: view.frame.view_proj.to_cols_array_2d(),
                prev_view_proj: view.prev_view_proj.to_cols_array_2d(),
                model: t.transform.to_cols_array_2d(),
                eye: view
                    .camera
                    .extend(f32::from(u8::from(view.frame.orthographic)))
                    .to_array(),
                forward: view.frame.forward.extend(per_pixel).to_array(),
                heights: [low, span, layout.chunk, density],
                lod: [lod.lod_start[0], lod.lod_start[1], lod.band, lod.radius],
                lod_density: [
                    lod.density_at[0],
                    lod.density_at[1],
                    lod.mid_range,
                    lod.fade_start,
                ],
                limits: [lod.widest, MIN_WIDTH_PX, TURN_TO_EYE, snow],
                motion: [
                    g.sway.max(0.0),
                    g.stiffness.clamp(0.0, 1.0),
                    g.recovery.max(0.0),
                    g.lean,
                ],
                trample: view.trample,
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
                rows: [
                    rows[0],
                    rows[1],
                    rows[2],
                    if cast { budget.blade_cascades } else { 0 },
                ],
                // The canopy the sun crosses to reach a blade's lower part
                // (cover_blades.wgsl grass_canopy), and how far blades lean out of
                // their clump.
                canopy: [
                    extinction,
                    top,
                    g.clump_lean,
                    f32::from(u8::from(g.seasonal)),
                ],
                kinds: kinds_draw(&g),
                wind,
            };
            let args = ArgsGpu {
                counts: [records.len() as u32, 0, rows[0], rows[1] | (rows[2] << 8)],
            };
            let w = |b: &wgpu::Buffer, bytes: &[u8]| {
                if !bytes.is_empty() {
                    crate::traffic::write_buffer(queue, b, 0, bytes);
                }
            };
            w(&cache.fill_uniform, bytemuck::bytes_of(&fill));
            w(&cache.job, bytemuck::bytes_of(&job.gpu));
            let work: Vec<[u32; 4]> = jobs
                .iter()
                .flatten()
                .copied()
                .chain(slices.iter().copied())
                .collect();
            w(&cache.work, bytemuck::cast_slice(&work));
            w(&cache.draw_uniform, bytemuck::bytes_of(&draw));
            w(&cache.args_uniform, bytemuck::bytes_of(&args));
            w(&cache.records, bytemuck::cast_slice(&records));
            w(&cache.draws_in, bytemuck::cast_slice(&draws_in));
            frame.fields.push(GrassField {
                slot,
                maps,
                terrain_draw: k,
                jobs: jobs.len() as u32,
                slices: slices.len() as u32,
                draws: levels,
                cast,
                cascades: budget.blade_cascades as usize,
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
