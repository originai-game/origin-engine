//! A frame's grass: each field's chunks filled where the view needs them
//! and its draws listed.

use super::cache::{Chunk, FieldCache, fill_key, light_cells};
use super::*;
use crate::systems::cover::edits::Uploaded;

/// Where a terrain's corner, `corner` clumps from the world's first, lies in
/// the two noises its swales are read from (cover_blades_fill.wgsl), whole
/// repeats of them dropped.
fn swales(corner: glam::DVec2) -> [f32; 4] {
    // wind_common.wgsl WIND_GUST_PERIOD.
    let wrap = |v: f64| v.rem_euclid(256.0) as f32;
    let (x, z) = (corner.x, corner.y);
    [
        wrap(x / 6.0),
        wrap(z / 6.0),
        wrap((0.8 * x - 0.6 * z) / 2.0),
        wrap((0.6 * x + 0.8 * z) / 2.0),
    ]
}

impl GrassRenderer {
    /// Asks for the pipelines a frame with this `prepass` draws it with.
    /// Natively the other lit pass compiles once nothing waits: each takes a
    /// cold driver seconds.
    pub(crate) fn start_draw(&mut self, device: &wgpu::Device, prepass: bool) {
        use crate::deferred::Start;
        if self.fill.is_none() {
            return;
        }
        self.start_draws(device);
        let pipelines = self.pipelines.as_ref().unwrap();
        pipelines[self.lit_pass(prepass) as usize].start();
        if cfg!(not(target_arch = "wasm32")) {
            for pass in [GrassPass::Lit, GrassPass::LitOver, GrassPass::Depth] {
                pipelines[pass as usize].start_at(crate::deferred::Priority::Background);
            }
        }
    }

    /// The lit pass of a frame with this `prepass`.
    fn lit_pass(&self, prepass: bool) -> GrassPass {
        if crate::post::shares_prepass_depth(prepass, self.samples) {
            GrassPass::LitOver
        } else {
            GrassPass::Lit
        }
    }

    /// Its draw pipelines are made the first frame it is in the scene, as its
    /// fill pipelines are, not when its first blades come in reach: a cold
    /// driver compiles them for over a second.
    pub(crate) fn start_draws(&mut self, device: &wgpu::Device) {
        if self.pipelines.is_none() {
            self.pipelines = Some(self.make_pipelines(device));
        }
    }

    /// Whether pipelines it was asked for are not made yet: its fill's, and
    /// those a played frame draws it with, over a `prepass` or without.
    pub(crate) fn compiling(&self, prepass: bool) -> bool {
        let lit = self.lit_pass(prepass);
        self.fill.as_ref().is_some_and(|f| f.poll().is_none())
            || self.pipelines.as_ref().is_some_and(|p| {
                p[lit as usize].poll().is_none()
                    || p[GrassPass::Shadow as usize].poll().is_none()
                    || (prepass && p[GrassPass::Prepass as usize].poll().is_none())
            })
    }

    pub(crate) fn start_fill(
        &mut self,
        device: &wgpu::Device,
        terrain_layout: &wgpu::BindGroupLayout,
    ) {
        if self.fill.is_none() {
            self.fill = Some(self.make_fill(device, terrain_layout));
        }
    }

    /// Plans this frame's fields over the drawn terrains: fills the chunks
    /// the view needs and has not, lists the draws, and writes their
    /// uniforms. `withholds`: the frame may leave the grass out until every
    /// pass can draw it, with a prepass or without.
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
        textures: &dyn Fn(crate::TextureHandle) -> Option<(&'t wgpu::TextureView, u64)>,
        canopies: &crate::systems::cover::canopy::Canopies,
        withholds: Option<bool>,
    ) -> GrassFrame {
        // The chunks of a frame that was planned and left are filled again.
        if std::mem::take(&mut self.unfilled) {
            self.fields.iter_mut().for_each(FieldCache::flush);
        }
        let mut frame = GrassFrame::default();
        let mut unheld = Vec::new();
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
        let focal = crate::lod::pixel_distance(view.frame.view_proj, view.height);
        let meadow = budget.meadow_reach(scene, focal);
        // Inverse clip Z is the perspective eye in homogeneous coordinates,
        // or the direction towards an orthographic eye (reverse Z). Use the
        // motion matrix so cuts, origin shifts and explicit motion agree.
        let inverse = view.prev_view_proj.inverse();
        let eye = inverse.z_axis;
        let pixel = 2.0 * inverse.y_axis.truncate().length() / view.height.max(1) as f32;
        let prev_eye = if eye.w == 0.0 {
            eye.truncate().normalize().extend(-pixel)
        } else {
            (eye.truncate() / eye.w).extend(pixel)
        };
        let rows = [
            budget.blade_segments.clamp(1, LOD_ROWS[0]),
            LOD_ROWS[1],
            LOD_ROWS[2],
        ];
        for (gi, d) in scene.world.grass.iter().enumerate() {
            let g = d.grass;
            let distance = if g.undergrowth {
                budget.undergrowth_reach(&g, focal)
            } else if g.texture.is_some() {
                budget.cards_reach(&g, focal, meadow)
            } else {
                meadow
            };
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
            self.start_fill(device, terrain_layout);
            self.start_draws(device);
            // While the fill pipelines are not ready the field is left out,
            // so no pass draws chunks nothing filled (gpu/deferred.rs).
            if self.fill.as_ref().is_some_and(|f| f.ready().is_none())
                || self.growth.ready().is_none()
            {
                continue;
            }
            // Nor before every pass can draw it: blades whose depth is drawn
            // before their colour can be stand black.
            if let Some(prepass) = withholds
                && self.compiling(prepass)
            {
                let pipelines = self.pipelines.as_ref().expect("started above");
                crate::deferred::Start::start(&pipelines[self.lit_pass(prepass) as usize]);
                crate::deferred::skip();
                continue;
            }
            // A toon field is lit as one surface, which its own blades'
            // shadows would only speckle.
            let cast = !g.undergrowth
                && !scene.look.stylise.material.toon
                && budget.blade_cascades > 0
                && scene.lighting.light.cast_shadows
                && sun_on;
            let blades = g.density * budget.blade_density;
            // With its shadow: the box swept along the sun's reach.
            let shadow = reach * g.tallest() * f32::from(u8::from(cast));
            let visible = |lo: Vec3, hi: Vec3| {
                frustum.intersects_box(lo.min(lo + shadow), hi.max(hi + shadow))
            };
            let along = horizontal_scale(t.transform);
            let layout = FieldLayout::new(blades, along);
            // Its chunks are the world's: the terrain's corner lies `into`
            // the first of them.
            let place = crate::systems::cover::ground::CoverFrame::of(&tiles);
            let (first, into) = place.grid(Vec2::splat(layout.chunk));
            let views = chunks(
                &g,
                blades,
                distance,
                &PlanView {
                    model: t.transform,
                    size,
                    into,
                    range,
                    camera: view.camera,
                    orthographic: view.frame.orthographic,
                    visible: &visible,
                },
            );
            let lod = DistanceLod::for_radius(distance);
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
            // A quarter over what the view draws, for the chunks it turns
            // to; never more than the pool holds, or no cache would fit it.
            let pages = (need(density) + need(density) / 4).min(POOL_BLADES / PAGE);
            let slot = frame.fields.len();
            let base = [
                layout.candidates,
                layout.density,
                layout.tile,
                layout.tiles_per_side as f32,
            ];
            let low = range.0 - 1.0;
            let span = range.1 - range.0 + 2.0;
            let variants = g.variants.clamp(1, 16);
            let clump = g.clump_size.max(0.05) / along;
            let (clumps, clump_into) = place.grid(Vec2::splat(clump));
            let corner = place.corner();
            let mut fill = FillGpu {
                counts: [0; 4],
                field: base,
                chunk: [layout.chunk, g.layers as f32, seed_bits(g.seed), g.widest()],
                shape: [
                    g.tallest(),
                    g.height_variation.clamp(0.0, 1.0),
                    variants as f32,
                    f32::from(u8::from(g.variant_by_clump)),
                ],
                clump: [clump, g.tufts.clamp(0.0, 1.0), low, span],
                maps: [
                    f32::from(u8::from(g.density_map.is_some())),
                    f32::from(u8::from(g.height_map.is_some())),
                    f32::from(u8::from(!scene.look.stylise.is_active())),
                    g.lean,
                ],
                first: [first[0], first[1], corner[0], corner[1]],
                into: [into.x, into.y, clump_into.x / clump, clump_into.y / clump],
                clumps: [
                    clumps[0],
                    clumps[1],
                    i32::from(g.slopes(scene.look.stylise.is_active())),
                    0,
                ],
                swales: swales(place.corner_in(clump)),
            };
            // Where blades grow: the placement kernel's chance (og-cover),
            // the same rule the cover field weighs this field by.
            let cover = crate::systems::cover::ground::ground_of(&tiles, &t.layers, t.moisture);
            // The clearings and the water the fill keeps blades out of
            // (cover/clear.rs): a chunk keeps what it was filled with.
            let clear = crate::systems::cover::clear::of(scene, t, &tiles, &canopies.trees);
            // Its rule, the last placed: where it grows by shade or
            // moisture, after the covers that hold a canopy over it.
            let rule = g.rule();
            let mut rules = if rule.shade.is_some() || rule.moisture.is_some() {
                crate::scatter::ScatterDraw::canopy_rules(
                    &scene.world.scatters,
                    &canopies.shares,
                    d.terrain,
                    t.layers.len(),
                )
            } else {
                Vec::new()
            };
            // A job's rules: the first canopies placed (`cover/limits.rs`
            // names a field that grows under more).
            rules.truncate(og_cover::gpu::MAX_RULES - 1);
            rules.push(rule);
            // A field that reads no shade keeps its blades as trees come.
            let shaded = crate::systems::cover::edits::shaded(&rules);
            let ground = og_cover::rules::Ground {
                clearings: clear.clearings.clone(),
                water: clear.water.clone(),
                standing: match shaded && g.fallen.is_none() {
                    true => clear.standing.clone(),
                    false => Default::default(),
                },
                fallen: match g.fallen {
                    Some(_) => clear.fallen.clone(),
                    None => Vec::new(),
                },
                road: clear.road.clone(),
                ..cover.ground.clone()
            };
            let no_area = og_cover::grid::Area {
                lo: [0, 0],
                hi: [1, 1],
            };
            // How far from a blade the fill reads the ground: an edit of
            // the terrain refills the chunks within it of the edit.
            let margin = crate::systems::cover::edits::read_margin(&rules, &ground, &cover.rasters);
            let Ok(job) = og_cover::gpu::job(&ground, &rules, &cover.rasters, no_area, no_area)
            else {
                continue;
            };
            // Everything the fill reads but the terrain's tiles and their
            // edits and its trees' shade: a change refills every chunk. The
            // clear key already covers the clearing bins and water raster
            // following the header.
            // A map is what is uploaded of it: its stand-in, then its own texels.
            let map = |m: Option<crate::TextureHandle>| {
                m.map(|h| [h.index() as u64, textures(h).map_or(u64::MAX, |t| t.1)])
                    .unwrap_or([u64::MAX; 2])
            };
            let key = fill_key(&[
                bytemuck::bytes_of(&fill),
                bytemuck::bytes_of(&job.still()),
                &clear.key.to_le_bytes(),
                bytemuck::bytes_of(&t.transform.to_cols_array()),
                &(di as u64).to_le_bytes(),
                bytemuck::bytes_of(&map(g.density_map)),
                bytemuck::bytes_of(&map(g.height_map)),
            ]);
            let view_of =
                |m: Option<crate::TextureHandle>| m.and_then(textures).map_or(&self.white, |t| t.0);
            let density_view = view_of(g.density_map).clone();
            let height_view = view_of(g.height_map).clone();
            // Without the weather on surfaces no snow lies on it.
            let snow = if self
                .off
                .contains(crate::pipeline_features::Features::WEATHER)
            {
                0.0
            } else {
                snow_weight(scene)
            };
            let a2c = f32::from(u8::from(self.samples > 1));
            let resolved_tex = g.texture.and_then(textures).map(|t| t.0);
            let has_texture = resolved_tex.is_some();
            let blade_tex = resolved_tex.unwrap_or(&self.white).clone();
            let cache = self.field_cache(
                device,
                slot,
                pages,
                FILL_SLICES.min(pages * PAGE / SLICE + 64),
                job.byte_len() as u64,
                light_cells(distance),
                &blade_tex,
            );
            if cache.key != key {
                crate::traffic::write_buffer(queue, &cache.job, 0, &job.bytes());
                cache.flush();
                cache.key = key;
                cache.revision = revisions[di];
                cache.shade = Uploaded::whole(&job, &clear.shade);
            }
            // From the terrain's centre to its first chunk's corner.
            let from = size * 0.5 + into;
            // An edit of the terrain in place refills only the chunks whose
            // ground it changed.
            if cache.revision != revisions[di] {
                let chunk = layout.chunk;
                match crate::systems::cover::edits::since(scene, di, cache.revision, margin) {
                    Some(regions) => cache.edited(&regions, |at| {
                        let a = Vec2::new(at[0] as f32, at[1] as f32) * chunk - from;
                        (a, a + chunk)
                    }),
                    None => cache.flush(),
                }
                cache.revision = revisions[di];
            }
            // So does a tree that came or went, those under it; they keep
            // the blades they hold until the frame's budget reaches them.
            if shaded && cache.shade.id != clear.shade.id {
                let regions = clear.shade.ground_since(cache.shade.id, margin);
                cache.shade.follow(queue, &cache.job, &job, &clear.shade);
                let chunk = layout.chunk;
                for (at, c) in &mut cache.chunks {
                    let a = Vec2::new(at[0] as f32, at[1] as f32) * chunk - from;
                    c.shaded |= (regions.as_ref())
                        .is_none_or(|r| crate::systems::cover::edits::touches(r, a, a + chunk));
                }
            }
            let previous_density = cache.density;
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
            for c in views.iter().filter(|c| c.drawn) {
                let share = share_at(c.near) * density;
                if share <= 0.0 {
                    continue;
                }
                let level = level_of(share);
                let a = Vec2::new(c.at[0] as f32, c.at[1] as f32) * layout.chunk - from;
                let Some(under) =
                    terrain.level0_slots(di, &tiles.level0_under(a, a + layout.chunk))
                else {
                    if let Some(held) = terrain.full(di) {
                        let cover = crate::CoverRef::Blades(gi);
                        crate::systems::cover::limits::unheld(&mut unheld, cover, &tiles, held);
                    }
                    continue;
                };
                let tiles_key = fill_key(&[bytemuck::cast_slice(
                    &under.iter().map(|u| *u as u64).collect::<Vec<_>>(),
                )]);
                if let Some(held) = cache.chunks.get_mut(&c.at) {
                    held.seen = now;
                    if !held.shaded
                        && held.level <= level
                        && *held.tiles.get_or_insert(tiles_key) == tiles_key
                    {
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
                        tiles: Some(tiles_key),
                        shaded: false,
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
            // detail its ground spans, and the prefix of the chunk the
            // list's passes walk for them: what its nearest point keeps.
            let mut records: Vec<[u32; 4]> = Vec::new();
            let mut show = ShowGpu::new(g.crossed, frustum.planes(), shadow);
            let mut draws: Vec<u32> = Vec::new();
            let mut show_slices = 0;
            let starts = [
                f32::NEG_INFINITY,
                lod.lod_start[0],
                lod.lod_start[1],
                f32::INFINITY,
            ];
            for c in views.iter().filter(|c| c.drawn) {
                let Some(held) = cache.chunks.get(&c.at) else {
                    continue;
                };
                if share_at(c.near) * density <= 0.0 {
                    continue;
                }
                if records.len() as u32 >= MAX_CHUNKS {
                    break;
                }
                let held_points = level_points(held.level, keep);
                let corner = Vec2::new(c.at[0] as f32, c.at[1] as f32) * layout.chunk - from;
                let record = records.len() as u32;
                let mut points = 0;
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
                    // The prefix that holds the level's blades: the
                    // points its nearest blade keeps. A blade of the level
                    // stands no nearer than where its band starts, a strip
                    // stands for several blades, and a rank is stored a
                    // step either way: no blade past the prefix is shown.
                    let nearest = c.near.max(starts[l as usize] - lod.band * 0.5);
                    let stands_for = if l == 2 && !has_texture {
                        STRIP_BLADES
                    } else {
                        1.0
                    };
                    let share = share_at(nearest) * density / stands_for + RANK_STEP;
                    points = points
                        .max(((keep * share * TILE_POINTS as f32).ceil() as u32).min(held_points));
                    draws.push(record * 4 + l);
                }
                if points == 0 {
                    continue;
                }
                // Whole buckets of the rank table, and the pages that
                // hold their candidates: no fewer than their blades.
                let buckets = points.div_ceil(BUCKET).min(BUCKETS);
                let pages = ((buckets * BUCKET).min(held_points) * cells)
                    .div_ceil(PAGE)
                    .min(held.pages);
                show.chunk(held.table, buckets, held.first_page, pages);
                show_slices = show_slices.max((held.first_page + pages) * (PAGE / SHOW_SLICE));
                records.push([
                    held.first_page * PAGE,
                    corner.x.to_bits(),
                    corner.y.to_bits(),
                    cache.pose_capacity,
                ]);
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
            let [extinction, top] = canopy(&g, scene);
            // The light grid: over the blades' reach round the camera, its
            // corner on a whole cell.
            let cells = cache.light.texture().height();
            let light_cell = (2.0 * distance / (cells - 2) as f32).max(LIGHT_CELL);
            let eye = Vec2::new(view.camera.x, view.camera.z);
            let light_corner =
                ((eye / light_cell).floor() - Vec2::splat((cells / 2) as f32)) * light_cell;
            let draw = DrawGpu {
                view_proj: view.frame.view_proj.to_cols_array_2d(),
                prev_view_proj: view.prev_view_proj.to_cols_array_2d(),
                model: t.transform.to_cols_array_2d(),
                unmodel: t.transform.inverse().to_cols_array_2d(),
                eye: view
                    .camera
                    .extend(f32::from(u8::from(view.frame.orthographic)))
                    .to_array(),
                forward: view.frame.forward.extend(per_pixel).to_array(),
                prev_eye: prev_eye.to_array(),
                heights: [low, span, layout.chunk, density],
                lod: [lod.lod_start[0], lod.lod_start[1], lod.band, lod.radius],
                lod_density: [
                    lod.density_at[0],
                    lod.density_at[1],
                    lod.mid_range,
                    lod.fade_start,
                ],
                limits: [
                    lod.widest,
                    MIN_WIDTH_PX,
                    if g.crossed { 0.0 } else { TURN_TO_EYE },
                    snow,
                ],
                motion: [
                    g.sway.max(0.0),
                    g.stiffness.clamp(0.0, 1.0),
                    g.recovery.max(0.0),
                    g.lean,
                ],
                trample: view.trample,
                history: [
                    previous_density,
                    if g.crossed || has_texture || scene.look.stylise.is_active() {
                        1.0
                    } else {
                        g.leaves.clamp(1, MAX_LEAVES) as f32
                    },
                    f32::from(u8::from(!scene.look.stylise.is_active())),
                    f32::from(u8::from(g.slopes(scene.look.stylise.is_active()))),
                ],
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
                    if g.undergrowth {
                        rows[0].min(3)
                    } else {
                        rows[0]
                    },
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
                style: [
                    g.tip_width.clamp(0.0, 1.0),
                    variants as f32,
                    f32::from(u8::from(has_texture)),
                    a2c,
                ],
                light: [
                    light_corner.x,
                    light_corner.y,
                    light_cell,
                    g.tallest() * 0.5,
                ],
                wind: view.wind,
            };
            let w = |b: &wgpu::Buffer, bytes: &[u8]| {
                if !bytes.is_empty() {
                    crate::traffic::write_buffer(queue, b, 0, bytes);
                }
            };
            w(&cache.fill_uniform, bytemuck::bytes_of(&fill));
            let work: Vec<[u32; 4]> = jobs
                .iter()
                .flatten()
                .copied()
                .chain(slices.iter().copied())
                .collect();
            w(&cache.work, bytemuck::cast_slice(&work));
            w(&cache.draw_uniform, bytemuck::bytes_of(&draw));
            w(&cache.show_uniform, bytemuck::cast_slice(&show.0));
            w(&cache.records, bytemuck::cast_slice(&records));
            let maps = self.fields[slot]
                .maps_cache
                .get_or_insert_with((density_view.clone(), height_view.clone()), || {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("grass maps"),
                        layout: &self.maps_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&density_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&height_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::Sampler(&self.map_sampler),
                            },
                        ],
                    })
                })
                .clone();
            let f = &mut self.fields[slot];
            let (uniform, out) = (f.draw_uniform.clone(), f.light.clone());
            let light = f
                .light_cache
                .get_or_insert_with((view.probes.clone(), view.moments.clone()), || {
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("grass light"),
                        layout: &self.light_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: uniform.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: view.probes.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::TextureView(view.moments),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::Sampler(&self.map_sampler),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: wgpu::BindingResource::TextureView(&out),
                            },
                        ],
                    })
                })
                .clone();
            let light_key = {
                use std::hash::{Hash, Hasher};
                let mut h = std::hash::DefaultHasher::new();
                di.hash(&mut h);
                bytemuck::bytes_of(&draw.light).hash(&mut h);
                bytemuck::bytes_of(&draw.model).hash(&mut h);
                bytemuck::bytes_of(&draw.unmodel).hash(&mut h);
                terrain_draws[k].content().hash(&mut h);
                view.field_revision.hash(&mut h);
                view.has_probes.hash(&mut h);
                if view.has_probes {
                    view.frame.orthographic.hash(&mut h);
                    if view.frame.orthographic {
                        bytemuck::cast_slice::<f32, u8>(&draw.forward[..3]).hash(&mut h);
                    } else {
                        bytemuck::cast_slice::<f32, u8>(&draw.eye[..3]).hash(&mut h);
                    }
                }
                h.finish()
            };
            let gi_off = self.off.contains(crate::pipeline_features::Features::GI);
            let light_dirty = !gi_off && f.light_key != Some(light_key);
            self.unfilled |= !jobs.is_empty();
            frame.fields.push(GrassField {
                slot,
                maps,
                light,
                light_key,
                light_dirty,
                terrain_draw: k,
                jobs: jobs.len() as u32,
                slices: slices.len() as u32,
                draws,
                shown_chunks: records.len() as u32,
                show_slices,
                cast,
                cascades: budget.blade_cascades as usize,
                // A level starts half a dither band before its distance;
                // a blade there reaches up to its length towards the
                // camera and throws its shadow `shadow` further.
                shades_from: lod.lod_start.map(|d| {
                    let blade = g.tallest() * (1.0 + g.lean.abs().min(1.0) + g.clump_lean.abs());
                    d - lod.band * 0.5 - blade - shadow.length()
                }),
            });
        }
        self.unheld = unheld;
        frame
    }
}
