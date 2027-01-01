use super::*;
use crate::GpuMesh;

// All levels of this part use one box, including both sides of a fade.
// Each rotation's chord is bounded by radius × angle; outer rotations
// preserve the inner displacement. See foliage_sway.wgsl and FoliageBounds.
fn rest_bounds<'a>(
    levels: impl Iterator<Item = &'a GpuMesh>,
    top: f32,
    seasonal: bool,
) -> Option<[[f32; 4]; 2]> {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    let mut travel = 0.0f32;
    let t = ((top - 0.5) / 4.5).clamp(0., 1.);
    // Stem wobble adds at most hypot(0.06, 0.09) to the unit response.
    let stem = 1.11 * (1.0 - 0.76 * t * t * (3.0 - 2.0 * t));
    for mesh in levels {
        let f = mesh.foliage.as_ref()?;
        let mut include = |rest: Option<(Vec3, Vec3)>, b: &crate::foliage::FoliageBounds| {
            let (c, e) = rest?;
            lo = lo.min(c - e);
            hi = hi.max(c + e);
            travel = travel.max(
                b.root_radius * stem
                    + b.branch_radius * 0.41 * f.deformation.flexibility
                    + b.leaf_radius * 0.18 * b.flutter,
            );
            Some(())
        };
        include(f.rest, &f.deformation)?;
        // Every level reads the first mesh's season. Growth may draw any
        // point along the segment from a vertex to its anchor: no farther
        // out than the farther end.
        if seasonal {
            include(f.anchors.0, &f.anchors.1)?;
        }
    }
    Some([
        ((hi + lo) * 0.5).extend(1.).to_array(),
        ((hi - lo) * 0.5).extend(travel).to_array(),
    ])
}

impl ScatterRenderer {
    // The slots share one GPU buffer and change with the view. Stage them
    // together instead of allocating a queue transfer for each batch.
    fn stage_uniform(&mut self, slot: usize, gpu: &ScatterGpu) {
        let at = slot * SLOT as usize;
        let bytes = bytemuck::bytes_of(gpu);
        self.uniform_bytes[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// Whether its placement's pipelines were asked for and are not made yet.
    pub(crate) fn placement_compiling(&self) -> bool {
        self.place.as_ref().is_some_and(|p| p.compiling())
    }

    pub(crate) fn start_placement(
        &mut self,
        device: &wgpu::Device,
        scene: &crate::RenderScene,
        layout: &wgpu::BindGroupLayout,
    ) {
        if let Some(place) = &mut self.place
            && scene.world.scatters.iter().any(|d| {
                d.instances.is_none()
                    && d.with.is_none()
                    && scene
                        .world
                        .terrains
                        .get(d.terrain)
                        .is_some_and(|t| d.scatter.usable(t.layers.len()))
            })
        {
            place.start(device, layout);
        }
    }

    /// Brings terrain data `data`'s chunks to its `revision`: after edits in
    /// place, those whose ground an edit changed go and the others keep
    /// their copies (and take the tiles the GPU holds next); after it was
    /// replaced whole, all go.
    fn edited(&mut self, scene: &crate::RenderScene, data: usize, revision: u64) {
        if self.revisions.len() <= data {
            self.revisions.resize(data + 1, None);
        }
        let Some(last) = self.revisions[data].replace(revision) else {
            return;
        };
        if last == revision {
            return;
        }
        let regions = crate::systems::cover::edits::since(scene, data, last, 0.0);
        let keeps = |k: &ChunkKey, c: &Chunk| {
            k.scatter.key.data != data
                || regions.as_ref().is_some_and(|r| {
                    !crate::systems::cover::edits::touches(r, c.reads.0, c.reads.1)
                })
        };
        let gone = self.chunks.iter().filter(|(k, c)| !keeps(k, c));
        self.uprooted.extend(gone.map(|(k, _)| k.clone()));
        self.retain_chunks(keeps);
        for (k, c) in &mut self.chunks {
            if k.scatter.key.data == data {
                c.under = None;
            }
        }
    }

    /// Keeps the chunks `keep` answers true for, the others' slots given
    /// back to the cull's pool.
    pub(super) fn retain_chunks(&mut self, keep: impl Fn(&ChunkKey, &Chunk) -> bool) {
        let cull = &mut self.cull;
        self.chunks.retain(|k, c| {
            let kept = keep(k, c);
            if !kept && let (Some(cull), Some(slot)) = (cull.as_mut(), c.slot) {
                cull.free(slot);
            }
            kept
        });
    }

    /// Groups the scene's model impostors by atlas, uploads their
    /// transforms and writes each group's uniform at the slots after the
    /// scatters'.
    #[allow(clippy::too_many_arguments)]
    fn prepare_impostors<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        mesh: &impl Fn(usize) -> Option<&'a GpuMesh>,
        (base, lean_cap): (ScatterGpu, f32),
        groups: &[(ImpostorKey, Vec<usize>)],
        first_slot: usize,
    ) -> Vec<ImpostorBatch> {
        let total: usize = groups.iter().map(|g| g.1.len()).sum();
        if total == 0 {
            return Vec::new();
        }
        let size = (total * std::mem::size_of::<crate::instances::GpuTransform>()) as u64;
        if self.impostor_instances.as_ref().is_none_or(|b| b.1 < size) {
            let cap = size.next_power_of_two();
            let buffer = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("impostor instances"),
                    size: cap,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.impostor_instances = Some((buffer, cap));
        }
        let mut transforms = Vec::with_capacity(total);
        let mut out = Vec::with_capacity(groups.len());
        let light = scene
            .lighting
            .light
            .direction_to_light
            .normalize_or(Vec3::Y);
        for (k, ((imp, sway, top, foliage, cast), members)) in groups.iter().enumerate() {
            let (sway, top) = (f32::from_bits(*sway), f32::from_bits(*top));
            let first = transforms.len() as u32;
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let mut grow = 0.0f32;
            for &i in members {
                let d = &scene.objects.impostors[i];
                let c = d.transform.transform_point3(imp.center);
                let s = d
                    .transform
                    .to_scale_rotation_translation()
                    .0
                    .abs()
                    .max_element();
                lo = lo.min(c);
                hi = hi.max(c);
                // Its sphere, and how far the wind moves its top at most.
                grow = grow.max((imp.radius + lean_cap * sway * top) * s);
                // Its share drawn rides in its look's flash word, as an
                // instance's (instance.wgsl `look_hidden`).
                let fx = crate::InstanceFx {
                    reveal: d.reveal,
                    fade_out: d.fade_out,
                    ..crate::InstanceFx::NONE
                };
                let [fx_packed, flash_rgb, tint_rgb] = crate::instances::fx_bits(&fx, 1.0);
                transforms.push(crate::instances::GpuTransform {
                    fx_packed,
                    flash_rgb,
                    tint_rgb,
                    ..crate::instances::gpu_transform(&d.transform)
                });
            }
            let slot = first_slot + k;
            let mut gpu = base;
            gpu.impostor(imp, 0.0, light, self.samples > 1);
            let leaves = foliage.iter().flatten().copied();
            (gpu.card_leaves, gpu.card_flowers) =
                super::card_leaves_gpu(scene, mesh, leaves.clone());
            gpu.card_crown = super::card_crown_gpu(scene, leaves);
            if sway > 0.0 && lean_cap > 0.0 {
                gpu.wind = [0.0, 0.0, sway, 0.0];
                gpu.wind_shape[1] = top;
            }
            self.stage_uniform(slot, &gpu);
            out.push(ImpostorBatch {
                material: imp.material.index(),
                cast_shadows: *cast,
                offset: (slot as u64 * SLOT) as u32,
                first,
                count: members.len() as u32,
                center: (lo + hi) * 0.5,
                radius: (hi - lo).length() * 0.5 + grow,
            });
        }
        if let Some((buffer, _)) = &self.impostor_instances {
            crate::traffic::write_buffer(queue, buffer, 0, bytemuck::cast_slice(&transforms));
        }
        out
    }

    /// Builds the chunks this frame needs and answers what to draw.
    /// `side_of` answers a material's side and whether it is solid
    /// (`GpuMaterial::solid`; `None`: not of this scene);
    /// `mesh` the uploaded geometry (`None`: no indices); `uploaded` whether a
    /// mesh and its material's textures are on the GPU; `passes` whether
    /// the frame has a prepass and secondary views; `withholds` whether it
    /// may leave out what it has no pipelines for (`Renderer::withholds`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        probes: &crate::probes::ProbeFrame,
        camera: Vec3,
        (view_proj, height, lod_bias): (Mat4, u32, f32),
        prev_view_proj: Mat4,
        (lean_cap, trample): (f32, [f32; 4]),
        side_of: impl Fn(usize) -> Option<(Side, bool)>,
        mesh: impl Fn(usize) -> Option<&'a GpuMesh>,
        uploaded: impl Fn(crate::MeshHandle, crate::MaterialHandle) -> bool,
        shader_of: impl Fn(usize) -> Option<usize>,
        hooks_of: impl Fn(usize) -> String,
        (card_inputs, cpu_cards): (&[CardInput], &[crate::skin::SkinnedInstanceGpu]),
        (terrain, terrain_draws): (&dyn GroundGpu, &[impl GroundDraw]),
        canopies: &crate::systems::cover::canopy::Canopies,
        passes: (bool, bool),
        withholds: bool,
        capturing: bool,
    ) -> ScatterBatches {
        self.frame += 1;
        self.card_depth_cache.get_mut().begin_frame();
        self.built = 0;
        self.placement_pending = false;
        self.unheld.clear();
        self.arrivals.begin();
        self.uprooted.clear();
        // The scene's first cover, one still loading and a capture's are
        // placed whole; what comes into reach later is spread.
        let whole = capturing || scene.frame.loading || !self.planted;
        // A browser compiles what a played frame draws with as it draws it.
        let starts = cfg!(not(target_arch = "wasm32")) || !withholds;
        // A frame that recorded jobs and failed before encoding them: their
        // chunks are placed again.
        if self.place.as_ref().is_some_and(|p| p.pending()) {
            let placed = std::mem::take(&mut self.placed_chunks);
            self.retain_chunks(|k, _| !placed.contains(k));
        }
        if let Some(place) = &mut self.place {
            place.begin();
        }
        self.placed_chunks.clear();
        let mut batches = Vec::new();
        // How long trampled copies take to stand again: the scene's first
        // grass field's (`trample.rs`), else its default.
        let recovery = scene
            .world
            .grass
            .first()
            .map_or(crate::Grass::default().recovery, |g| g.grass.recovery);
        // `lean_cap`: the most a copy leans this frame (wind_field.rs; its
        // chunks' bounds widen by its tip's reach).
        // The model impostors by atlas and sway, in the order each first
        // appears.
        let mut groups: Vec<(ImpostorKey, Vec<usize>)> = Vec::new();
        for (i, d) in scene.objects.impostors.iter().enumerate() {
            let swaying = d.sway > 0.0 && d.top > 0.0;
            let key = (
                d.impostor,
                if swaying { d.sway.to_bits() } else { 0 },
                if swaying { d.top.to_bits() } else { 0 },
                d.foliage,
                d.cast_shadows,
            );
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => g.1.push(i),
                None => groups.push((key, vec![i])),
            }
        }
        let slots = (scene.world.scatters.len() + groups.len() + card_inputs.len()) as u64;
        self.uniform_bytes.resize((SLOT * slots) as usize, 0);
        if self.slots < slots {
            self.slots = slots.next_power_of_two();
            let (u, g) = Self::slots(
                device,
                &self.uniform_layout,
                [&self.wind_field, &self.trample],
                self.slots,
            );
            self.uniform = u;
            self.group = g;
            self.card_depth_cache.get_mut().clear();
        }
        // A model impostor is drawn at any distance (the level pick
        // decides), never faded; a swaying model's takes the wind below.
        let base = ScatterGpu {
            camera: camera.extend(f32::MAX).to_array(),
            fade: [f32::MAX, 0.0, 0.0, 0.0],
            view_proj: view_proj.to_cols_array_2d(),
            prev_view_proj: prev_view_proj.to_cols_array_2d(),
            wind: [0.0; 4],
            wind_shape: [
                scene.frame.origin.y,
                0.0,
                scene.frame.origin.x,
                scene.frame.origin.z,
            ],
            impostor: [0.0; 4],
            impostor_grid: [0.0; 4],
            impostor_light: [0.0; 4],
            impostor_trim: super::trim_gpu(crate::CardTrim::FULL),
            trample: [0.0; 4],
            foliage: [[0.0; 4]; 5],
            leaf_year: crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves),
            card_leaves: [[0.0; 4]; 4],
            card_flowers: [[0.0; 4]; 2],
            card_crown: [[0.0; 4]; 2],
            terrain: [0.0; 4],
            moved: [0.0; 4],
            tint: [0.0; 4],
        };
        let impostors = self.prepare_impostors(
            device,
            queue,
            scene,
            &mesh,
            (base, lean_cap),
            &groups,
            scene.world.scatters.len(),
        );
        let light = scene
            .lighting
            .light
            .direction_to_light
            .normalize_or(Vec3::Y);
        let cards = self.prepare_cards(
            device,
            queue,
            base,
            light,
            card_inputs,
            cpu_cards,
            scene.world.scatters.len() + groups.len(),
        );
        // The cards come into every pass at once; until then a copy's own
        // levels are drawn as far as it reaches.
        let sun = &scene.lighting.light;
        let casts = sun.cast_shadows || scene.lighting.lights.iter().any(|l| l.cast_shadows);
        let has_cards =
            !groups.is_empty() || scene.world.scatters.iter().any(|d| d.impostor.is_some());
        if has_cards {
            for pass in [ScatterPass::Lit, ScatterPass::Prepass, ScatterPass::Shadow] {
                let stream = MeshStream::Plain;
                self.pipeline(device, None, Side::Double, pass, true, stream, false);
            }
        }
        self.cards_shown =
            !withholds || !has_cards || self.cards_made(IMPOSTOR_KIND, passes, casts);
        self.crowd_cards_shown =
            !withholds || cards.is_empty() || self.cards_made(CARD_KIND, passes, casts);
        if !self.cards_shown || !self.crowd_cards_shown {
            crate::deferred::skip();
        }
        let mut cull_items = std::mem::take(&mut self.cull_items);
        // Per batch, per chunk, its item among `cull_items`.
        let mut planned: Vec<Vec<Option<usize>>> = Vec::new();
        let view = crate::frame::Frustum::from_view_proj(view_proj);
        let vegetation = crate::VegetationBudget::of(scene.frame.quality.vegetation);
        let lod = (view_proj, height, lod_bias, vegetation.lod_pixels);
        if scene.world.scatters.is_empty() {
            if slots > 0 {
                crate::traffic::write_buffer(queue, &self.uniform, 0, &self.uniform_bytes);
            }
            if let Some(cull) = &mut self.cull {
                cull.prepare(device, queue, &[], lod);
            }
            let frame = self.frame;
            self.retain_chunks(|_, c| frame - c.used < KEEP_FRAMES);
            self.shared.clear();
            self.footprints.clear();
            self.stood.clear();
            self.drawn.clear();
            return ScatterBatches {
                scatters: batches,
                split_depth: false,
                probes: Vec::new(),
                impostors,
                cards,
            };
        }
        // The cull's pipeline is started the first frame a scatter is in
        // the scene, not when its first chunk comes in reach: a cold driver
        // compiled it for 0.14 s in the frame the camera reached a wood.
        if let Some(cull) = &self.cull {
            cull.start();
        }
        let (sources, revisions) = scene.terrain_sources();
        let focal = crate::lod::pixel_distance(view_proj, height);
        let mut placements = HashMap::new();
        self.shared.resize(scene.world.scatters.len(), None);
        self.stood.resize(scene.world.scatters.len(), None);
        // Each scatter's terrain draw and parameters: what places before it.
        // A model's further parts are placed by its first.
        let (placing, slots) = ScatterDraw::placing(&scene.world.scatters);
        self.footprints.resize_with(placing.len(), || None);
        // The card stands for every part, including crowns wider than the trunk.
        let mut tops = vec![0.0f32; placing.len()];
        let mut radii = vec![0.0f32; placing.len()];
        let mut boxes = vec![(Vec3::MAX, Vec3::MIN); placing.len()];
        for (d, &slot) in scene.world.scatters.iter().zip(&slots) {
            if let Some(g) = mesh(d.mesh.index()) {
                let (c, e) = g.bounds.unwrap_or((Vec3::ZERO, Vec3::ONE));
                tops[slot] = tops[slot].max(c.y + e.y);
                radii[slot] = radii[slot].max(c.length() + e.length());
                let (lo, hi) = &mut boxes[slot];
                (*lo, *hi) = (lo.min(c - e), hi.max(c + e));
            }
        }
        let has_other_views = !scene.world.water.is_empty()
            || scene.atmosphere.shelter().is_some()
            || !scene.lighting.reflection_probes.is_empty()
            || !scene.frame.views.is_empty();
        // How far from the camera a caster's shadow can land in view: the
        // cascades' reach, widened by how far a caster's own height throws
        // its shadow under this sun (applied per chunk below).
        let sun = &scene.lighting.light;
        let (dir_shadow_reach, dir_shadow_throw) = if sun.intensity <= 0.0 {
            (0.0, 0.0)
        } else {
            let up = sun.direction_to_light.normalize_or_zero().y.max(0.05);
            (
                sun.max_shadow_distance.max(0.0),
                (1.0 - up * up).sqrt() / up,
            )
        };
        let local_shadow_lights: Vec<(Vec3, f32)> = scene
            .lighting
            .lights
            .iter()
            .filter(|l| l.cast_shadows && l.range > 0.0)
            .map(|l| (l.position, l.range))
            .collect();
        for (si, d) in scene.world.scatters.iter().enumerate() {
            // Flowers out of their days, or leaves before theirs.
            if d.with.is_some() && scene.absent(d.mesh) {
                continue;
            }
            let Some((side, solid)) = side_of(d.material.index()) else {
                continue;
            };
            let Some(base_mesh) = mesh(d.mesh.index()) else {
                continue;
            };
            let index_count = base_mesh.index_count;
            let mesh_r = radii[slots[si]];
            let mesh_top = tops[slots[si]];
            let owner = &scene.world.scatters[ScatterDraw::placed_by(&scene.world.scatters, si)];
            let card = owner
                .impostor
                .or(d.impostor)
                .filter(|i| lod_bias > 0.0 && i.error > 0.0);
            let impostor =
                card.filter(|i| self.cards_shown && (!withholds || uploaded(d.mesh, i.material)));
            let writer = card.map(|_| si);
            // What places its copies: its chunks' keys, its rules, where
            // they are drawn about (`at`), the frame they are placed in, that
            // frame's extent (a density map's) and how far they are drawn:
            // where one shrinks to the budget's least size on screen, under
            // its most copies.
            let (mut keys, s, at, frame, extent, reach_m) = if let Some(inst) = d.instances {
                let Some(set) = scene.world.instance_sets.get(&inst.set) else {
                    continue;
                };
                let s = placing[slots[si]].1;
                let (keys, s, at, frame, reach_m) = self.instance_chunks(
                    device,
                    queue,
                    si,
                    set,
                    inst,
                    s,
                    d.mesh.index(),
                    writer,
                    mesh_r,
                    boxes[slots[si]],
                    camera,
                    &vegetation,
                    focal,
                );
                (keys, s, at, frame, Vec2::ONE, reach_m)
            } else {
                let Some(t) = scene.world.terrains.get(d.terrain) else {
                    continue;
                };
                let di = t.terrain.index();
                let Some(source) = sources.get(di) else {
                    continue;
                };
                let s = placing[slots[si]].1;
                if !s.usable(t.layers.len()) {
                    continue;
                }
                let layout = match source.layout() {
                    Ok(l) => l,
                    Err(_) => continue,
                };
                let model = t.transform;
                // The copies are placed about the terrain's place (`at`, in the
                // frame) with its turn and scale (`turned`), and drawn moved to
                // it: a terrain that moves keeps its chunks.
                let at = model.w_axis.truncate();
                let mut turned = model;
                turned.w_axis = glam::Vec4::W;
                let along = horizontal_scale(model);
                let local = model.inverse().transform_point3(camera);
                let eye = Vec2::new(local.x, local.z);
                let reach_m = crate::cover_place::reach(&vegetation, &s, mesh_r, focal);
                let reach = reach_m / along;
                let cell = s.cell();
                let span = cell * crate::cover_place::CHUNK_CELLS as f32;
                let half = layout.size * 0.5;
                let laid = crate::systems::cover::ground::CoverFrame::of(&layout);
                // Its chunks are the world's: the first begins before the
                // terrain's corner, `half` and that much more from its centre.
                let (first, into) = laid.grid(Vec2::splat(span));
                let from = half + into;
                let (nx, nz) = (
                    ((half.x + from.x) / span).ceil() as u32,
                    ((half.y + from.y) / span).ceil() as u32,
                );
                let lo = ((eye - reach + from) / span).floor().max(Vec2::ZERO);
                let hi = ((eye + reach + from) / span).ceil();
                let (x0, z0) = (lo.x as u32, lo.y as u32);
                let (x1, z1) = (
                    (hi.x.max(0.0) as u32).min(nx),
                    (hi.y.max(0.0) as u32).min(nz),
                );
                let ctx = ScatterContext::of(&placing, &canopies.shares, slots[si], t.layers.len());
                // The terrain's water and clearings (cover/clear.rs).
                let clear = crate::systems::cover::clear::of(scene, t, &layout, &canopies.trees);
                let mut params: Vec<u32> = std::iter::once(&s)
                    .chain(&ctx.before)
                    .flat_map(|o| o.placement_bits())
                    .collect();
                // The water and the clearings move the copies: a changed one
                // places the chunks again (the shade those it changed for).
                params.extend([clear.key as u32, (clear.key >> 32) as u32]);
                // So does the canopy the covers before it hold.
                params.extend(&ctx.canopies);
                params.extend(owner.scatter.individual);
                // And how damp the ground is.
                let damp = t.moisture;
                params.extend([damp.open, damp.slope, damp.canopy, damp.patches]);
                params.extend([damp.patch.inv, damp.patch.shift, damp.bank as u32]);
                let transform = turned.to_cols_array().map(f32::to_bits);
                let layers: Vec<u32> = t
                    .layers
                    .iter()
                    .flat_map(|l| {
                        [
                            l.slope[0],
                            l.slope[1],
                            l.slope_fade,
                            l.altitude[0],
                            l.altitude[1],
                            l.altitude_fade,
                        ]
                    })
                    .map(f32::to_bits)
                    .collect();
                // An edit of its terrain in place places again only the
                // chunks whose ground it changed.
                self.edited(scene, di, revisions[di]);
                // Its chunks' shared key: the last frame's while it is the same.
                let (h0, h1) = source.range();
                let scatter_key = ScatterKey {
                    data: di,
                    source: (u64::from(h0.to_bits()) << 32) | u64::from(h1.to_bits()),
                    params,
                    transform,
                    layers,
                    mesh: d.mesh.index(),
                    writer,
                };
                // Placed by other parameters the frame before: its copies
                // are replaced in one frame.
                let (shared, replanted) = SharedKey::reuse(&mut self.shared[si], scatter_key);
                let settle = whole || replanted || !t.fade_in;
                let streamed = matches!(source, TerrainSource::Stream { .. });
                // Placed on the GPU where compute runs and the terrain is
                // drawn: its terrain draw and that draw's layout.
                let gpu = self
                    .place
                    .as_ref()
                    .and_then(|_| {
                        terrain_draws
                            .iter()
                            .position(|td| td.terrain() == d.terrain)
                    })
                    .and_then(|k| Some((k, terrain.group_layout()?)));
                // Its placement pipelines are made the first frame it is in the
                // scene, as its draw pipelines are, not when its first chunk
                // comes in reach: a cold driver compiles them for most of a
                // second, a stall in the frame the camera reaches the cover.
                if let Some((_, terrain_layout)) = gpu {
                    let place = self.place.as_mut().expect("planned with it");
                    place.ready(device, terrain_layout);
                }
                let ground =
                    super::super::super::cover::ground::ground_of(&layout, &t.layers, t.moisture);
                let rules = ctx.rules(&s);
                let halo = og_cover::grid::reach(&rules) as i32 + 1;
                // Trees that come or go place again the chunks they shade,
                // of the rules that read it.
                let shaded = crate::systems::cover::edits::shaded(&rules);
                let shade = if shaded { clear.shade.id } else { 0 };
                let mut told = HashMap::new();
                // How far around a point its decisions read the ground.
                let margin = crate::systems::cover::edits::read_margin(
                    &rules,
                    &ground.ground,
                    &ground.rasters,
                );
                let mut keys = Vec::new();
                let bounds = [x0, z0, x1, z1];
                let held = &mut self.footprints[slots[si]];
                if held.as_ref().is_some_and(|p| {
                    p.layout != layout || p.span != span || p.halo != halo || p.bounds != bounds
                }) {
                    *held = None;
                }
                let plan = held.get_or_insert_with(|| {
                    let mut cells = Vec::new();
                    for z in z0..z1 {
                        for x in x0..x1 {
                            let own = laid.square([first[0] + x as i32, first[1] + z as i32], span);
                            if own.lo[0] >= own.hi[0] || own.lo[1] >= own.hi[1] {
                                continue;
                            }
                            let area = own.grown(halo);
                            let tiles =
                                layout.level0_under(laid.metres(area.lo), laid.metres(area.hi));
                            cells.push(Cell {
                                chunk: (x, z),
                                own,
                                tiles,
                                distance: 0.,
                            });
                        }
                    }
                    Footprint {
                        layout,
                        span,
                        halo,
                        bounds,
                        eye: Vec2::NAN,
                        cells,
                    }
                });
                // Even within a cell a moving eye can change which arrival goes first.
                if plan.eye != eye {
                    plan.eye = eye;
                    for cell in &mut plan.cells {
                        let (x, z) = cell.chunk;
                        cell.distance =
                            (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * span - from - eye)
                                .length();
                    }
                    og_core::sort::sort_by(&mut plan.cells, |a, b| {
                        a.distance
                            .total_cmp(&b.distance)
                            .then(a.chunk.cmp(&b.chunk))
                    });
                }
                let mut fresh = Vec::new();
                let mut admitted = Vec::new();
                for cell in &plan.cells {
                    let Some((k, terrain_layout)) = gpu else {
                        break;
                    };
                    let (cx, cz) = cell.chunk;
                    // The chunk's rectangle in the terrain's space: past the reach, nothing.
                    let edge = |x: u32, z: u32| {
                        (Vec2::new(x as f32, z as f32) * span - from).clamp(-half, half)
                    };
                    let (a, b) = (edge(cx, cz), edge(cx + 1, cz + 1));
                    let distance = (eye.clamp(a, b) - eye).length();
                    if distance > reach {
                        continue;
                    }
                    let own = cell.own;
                    let Some(under) = terrain.level0_slots(di, &cell.tiles) else {
                        if let Some(held) = terrain.full(di) {
                            let cover = crate::CoverRef::Copies(d.id);
                            crate::systems::cover::limits::unheld(
                                &mut self.unheld,
                                cover,
                                &layout,
                                held,
                            );
                        }
                        continue;
                    };
                    let key = ChunkKey {
                        scatter: shared.clone(),
                        chunk: (cx, cz),
                    };
                    // Same terrain draw, placing scatter and chunk this frame:
                    // the mesh changes reach and bounds, not the roots. Cache
                    // and draw each part independently, but bring a model's
                    // parts in together: the first pays for the placement.
                    let placed = placements.contains_key(&(k, slots[si], cx, cz));
                    // Held, over the tiles it was placed on (or, kept
                    // through an edit away from it, over those held now).
                    // A copy whose shade changed is no flaw to see: it stays
                    // until the frame's budget reaches its chunk.
                    let mut held = self.chunks.get_mut(&key);
                    let stale = shaded
                        && held
                            .as_mut()
                            .is_some_and(|c| !c.shade_holds(&clear.shade, &mut told));
                    let again = stale
                        && (settle
                            || placed
                            || self
                                .arrivals
                                .admit(distance * along, crate::cover_place::work(&rules, own)));
                    if let Some(c) = held
                        && !again
                        && *c.under.get_or_insert_with(|| under.clone()) == under
                    {
                        self.placement_pending |= stale;
                        c.used = self.frame;
                        if c.placed.as_ref().is_some_and(|p| {
                            p.copies.load(std::sync::atomic::Ordering::Relaxed) == 0
                        }) {
                            continue;
                        }
                        // A placed chunk's draw takes the mesh's index count.
                        if let (Some(p), Some(b)) = (&mut c.placed, &c.buffer)
                            && p.index_count != index_count
                        {
                            p.index_count = index_count;
                            crate::traffic::write_buffer(
                                queue,
                                b,
                                c.offset + crate::cover_place::TAIL,
                                bytemuck::bytes_of(&index_count),
                            );
                        }
                        keys.push(key);
                        continue;
                    }
                    let place = self.place.as_mut().expect("planned with it");
                    if !place.ready(device, terrain_layout) {
                        continue;
                    }
                    let replaces = again
                        || self.uprooted.contains(&key)
                        || (!streamed && self.chunks.contains_key(&key));
                    if !settle
                        && !placed
                        && !replaces
                        && !self
                            .arrivals
                            .admit(distance * along, crate::cover_place::work(&rules, own))
                    {
                        self.placement_pending = true;
                        continue;
                    }
                    if !placed {
                        fresh.push(([cx, cz], own));
                    }
                    let area = own.grown(halo);
                    let [lo, hi] = [area.lo, area.hi].map(|p| laid.metres(p));
                    admitted.push((k, key.clone(), own, under, lo, hi));
                    keys.push(key);
                }
                if let Some((k, _)) = gpu
                    && !fresh.is_empty()
                {
                    let input = crate::cover_place::PlaceInput {
                        model: turned,
                        frame: laid,
                        ground: &ground,
                        rules: &rules,
                        clear: &clear,
                    };
                    self.place
                        .as_mut()
                        .unwrap()
                        .batch(k, &input, &mut fresh, &mut |cx, cz, id| {
                            placements.insert((k, slots[si], cx, cz), id);
                        });
                }
                for (k, key, own, under, lo, hi) in admitted {
                    let (cx, cz) = key.chunk;
                    let Some(&placement) = placements.get(&(k, slots[si], cx, cz)) else {
                        keys.retain(|v| v != &key);
                        continue;
                    };
                    let place = self.place.as_mut().unwrap();
                    self.built += 1;
                    // Placement runs with compute, as the cull does.
                    let cull = self.cull.as_mut().expect("with the placement");
                    // Placed over other tiles before: its copies go.
                    if let Some(old) = self.chunks.remove(&key)
                        && let Some(slot) = old.slot
                    {
                        cull.free(slot);
                    }
                    let slot = cull.alloc(device);
                    let buffer = cull.chunks(slot).clone();
                    let reads = (lo - margin, hi + margin);
                    place.part(
                        device,
                        queue,
                        placement,
                        self.placed_chunks.len(),
                        (index_count, owner.scatter.individual),
                        (&buffer, slot.offset()),
                    );
                    // Only the samples of the cells beneath these roots can set
                    // their height. Using the whole island's relief makes a flat coastal
                    // patch intersect every shadow cascade and mesh LOD band.
                    let heights = &ground.rasters[crate::systems::cover::ground::HEIGHT as usize];
                    let low = heights.under(own.lo[0], own.lo[1]);
                    let last = heights.under(own.hi[0], own.hi[1]);
                    // The rasters' texels past the field are its halo's.
                    let own_samples = [layout.columns - 1, layout.rows - 1];
                    let on_field =
                        |v: u32, k: usize| v.saturating_sub(layout.halo).min(own_samples[k]);
                    let low = [0, 1].map(|k| on_field(low[k], k));
                    let high = [0, 1].map(|k| on_field(last[k] + 1, k));
                    let (h0, h1) = terrain
                        .heights_in(di, low, high)
                        .unwrap_or_else(|| source.range());
                    let scale = s.scale[1].max(s.scale[0]) * (1.0 + s.jitter.clamp(0.0, 1.0));
                    let grade =
                        std::f32::consts::SQRT_2 * og_cover::raster::STEEPEST as f32 / 4096.0;
                    let sink = (s.sink + s.girth) * scale * (1.0 + grade);
                    let pad = Vec3::splat(mesh_r * scale);
                    let [a, b] = [own.lo, own.hi].map(|p| laid.metres(p));
                    let (center, radius) = crate::visibility::bounds::world_sphere(
                        turned,
                        Vec3::new(a.x, h0 - sink.max(0.0), a.y) - pad,
                        Vec3::new(b.x, h1 - sink.min(0.0), b.y) + pad,
                    );
                    self.placed_chunks.push(key.clone());
                    self.chunks.insert(
                        key.clone(),
                        Chunk {
                            buffer: Some(buffer),
                            offset: slot.offset(),
                            slot: Some(slot),
                            count: 0,
                            placed: Some(Placed {
                                index_count,
                                copies: Arc::new(u32::MAX.into()),
                            }),
                            center,
                            radius,
                            bounds: Arc::default(),
                            root_radius: radius,
                            roots: Vec::new(),
                            used: self.frame,
                            under: Some(under),
                            reads,
                            shade,
                            shade_read: shade,
                        },
                    );
                }
                (keys, s, at, t.transform, layout.size, reach_m)
            };
            let axes = Vec3::new(
                frame.x_axis.length(),
                frame.y_axis.length(),
                frame.z_axis.length(),
            );
            let (lo, hi) = (s.scale[0].min(s.scale[1]), s.scale[0].max(s.scale[1]));
            let scale = if d.instances.is_some() {
                (lo * axes.min_element(), hi * axes.max_element())
            } else {
                // cover_shape shrinks edge plants and jitters each axis independently.
                let jitter = s.jitter.clamp(0., 1.);
                (
                    lo * EDGE_SCALE * (1. - jitter) * axes.min_element(),
                    hi * (1. + jitter) * axes.max_element(),
                )
            };
            // The wind: its lean on this scatter, and the furthest a copy
            // moves (the tip of the tallest at the top of a gust).
            // A trample map parts the copies by up to 1.2 of their height
            // (scatter_common.wgsl scatter_lean), wind or not.
            let parting = if trample[3] > 0.0 { 1.2 } else { 0.0 };
            let moves = lean_cap > 0.0 || parting > 0.0;
            let (wind_row, sway) = if s.sway > 0.0 && mesh_top > 0.0 && moves {
                let tip = (lean_cap * s.sway + parting) * mesh_top * scale.1;
                ([0.0, 0.0, s.sway, recovery], tip)
            } else {
                ([0.0; 4], 0.0)
            };
            // Its card's leaves: of it and the further parts drawn with it.
            let parts = || {
                let all = &scene.world.scatters;
                all.iter()
                    .enumerate()
                    .filter(|(k, e)| *k == si || e.with == Some(si))
                    .map(|(_, e)| (e.mesh, e.material))
            };
            // How far up a copy the ground climbs, how much of it shows, and
            // how far the copy runs into what it touches. (Of a copy of the
            // middle size: they share the row.)
            let (reach, strength) = {
                let foot = (scene.standard_material(d.material)).filter(|_| owner.scatter.seam);
                let tall = mesh_top * 0.5 * (s.scale[0] + s.scale[1]);
                let low = tall * crate::InstanceFx::SEAM_OF_HEIGHT;
                foot.map(|m| (m.seam_reach().min(low), m.seamStrength))
                    .filter(|f| f.0 >= crate::InstanceFx::SEAM_LEAST)
                    .unwrap_or_default()
            };
            let joins = if scene.mesh_joins(d.mesh) {
                reach.min(crate::InstanceFx::JOIN_MOST)
            } else {
                0.0
            };
            let (card_leaves, card_flowers) = super::card_leaves_gpu(scene, &mesh, parts());
            let mut gpu = ScatterGpu {
                camera: camera.extend(reach_m).to_array(),
                fade: [reach_m * (1.0 - crate::cover_place::FADE), 0.0, 0.0, 0.0],
                view_proj: view_proj.to_cols_array_2d(),
                prev_view_proj: prev_view_proj.to_cols_array_2d(),
                wind: wind_row,
                // A copy's place about the terrain is what its hashes read:
                // the frame's point less the terrain's place.
                wind_shape: [-at.y, mesh_top, -at.x, -at.z],
                impostor: [0.0; 4],
                impostor_grid: [0.0; 4],
                impostor_light: [0.0; 4],
                impostor_trim: super::trim_gpu(crate::CardTrim::FULL),
                trample,
                terrain: at.extend(0.0).to_array(),
                moved: {
                    let stood = at + scene.frame.origin;
                    let last = self.stood[si].replace(stood).unwrap_or(stood);
                    (stood - last).extend(joins).to_array()
                },
                foliage: super::foliage_gpu(scene.mesh_foliage(d.mesh)),
                leaf_year: crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves),
                // Its card's leaves: of it and the further parts drawn with it.
                card_leaves,
                card_flowers,
                card_crown: super::card_crown_gpu(scene, parts()),
                tint: [s.tint[0], s.tint[1], reach, strength],
            };
            // Multi-part children (`d.with.is_some()`) inherit their first part's
            // impostor distance so distant canopies fade out and cull instead of
            // leaking LOD0 into shadow cascades and camera draws.
            // Its own, or its first part's, by screen size: where a texel
            // of the card covers the budget's pixels at unit scale. The GPU
            // applies each copy's scale to the same switch in every pass.
            let card_from =
                impostor.map_or(0.0, |i| i.error * focal * lod_bias / vegetation.lod_pixels);
            if let Some(i) = &impostor {
                gpu.impostor(i, card_from, light, self.samples > 1);
            }
            self.stage_uniform(si, &gpu);
            // Its levels bend as it does when each has its foliage stream
            // (the cook keeps the anchors through every level).
            let foliage = scene.mesh_foliage(d.mesh).is_some()
                && d.lods
                    .iter()
                    .map_while(|l| *l)
                    .all(|(m, _)| scene.mesh_foliage(m).is_some());
            let shader = shader_of(d.material.index());
            if let Some(sh) = shader
                && !self.hooked.contains_key(&sh)
            {
                let hooks = hooks_of(sh);
                let source = (self.lit_wgsl)(&hooks);
                let declared = Features::declared(&source);
                let module = crate::gpu::shader_module(
                    device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("scatter (material shader)"),
                        source: wgpu::ShaderSource::Wgsl(source.into()),
                    },
                );
                let shadow = crate::gpu::shader_module(
                    device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("scatter shadow (material shader)"),
                        source: wgpu::ShaderSource::Wgsl(scatter_shadow_source(&hooks).into()),
                    },
                );
                // (In a comment too: its shadow then only costs the more.)
                let cuts = hooks.contains("discard");
                self.hooked.insert(sh, (module, declared, shadow, cuts));
            }
            // Every level draws with the first one's shader.
            let cuts = shader.is_some_and(|sh| self.hooked[&sh].3);
            let opaque = std::array::from_fn(|l| {
                let own = l.checked_sub(1).and_then(|k| d.lod_materials[k]);
                !cuts
                    && own.map_or(solid, |m| {
                        side_of(m.index()).is_some_and(|(_, solid)| solid)
                    })
            });
            // Its coarser levels, as far as they follow one another: each
            // one's mesh, index count and error.
            let mut lods = [None; crate::scatter_cull::SCATTER_LEVELS - 1];
            let mut previous = 0.0;
            for (to, l) in lods.iter_mut().zip(d.lods) {
                let Some((m, error)) = l else { break };
                let Some(level) = mesh(m.index()) else {
                    break;
                };
                // A copy has one level cut. Finish the first fade before
                // starting the next, even for nearly equal cooked errors.
                let error = error.max(previous * (1.0 + crate::scatter_cull::LOD_FADE));
                *to = Some((m.index(), level.index_count, error));
                previous = error;
            }
            let rest = if foliage && shader.is_none() {
                let levels = std::iter::once(base_mesh)
                    .chain(lods.iter().flatten().filter_map(|l| mesh(l.0)));
                rest_bounds(levels, mesh_top, gpu.foliage[1][1] > 0.).unwrap_or_default()
            } else if shader.is_none() {
                // No branch or leaf pivots: the mesh only rotates about its root.
                [[0., 0., 0., -1.], [0.; 4]]
            } else {
                [[0.; 4]; 2]
            };
            // A scatter of several levels, of a card, thinned by a map or of a
            // material shader lists its copies for the passes off the camera
            // too — only when shadows, reflections, probes or secondary views
            // can draw it.
            // The cascades it casts into, by its size: a small copy's
            // shadow is lost in the far cascades' texels.
            let tall = mesh_top * scale.1;
            let cascades = if tall < crate::SMALL_COPY {
                vegetation.small_cascades
            } else {
                vegetation.large_cascades
            };
            let cast_shadows = cascades > 0;
            let needs_off_camera = cast_shadows || has_other_views;
            let split = self.cull.as_ref().is_some_and(|c| c.splits_cascades());
            // A shader may move its copies by the clock, so their shadows are
            // drawn anew each frame: listed, a cascade draws those alone that
            // shade something in view, and not the chunk.
            let shaded = shader.is_some() && cast_shadows && sun.cast_shadows && split;
            let off_camera = needs_off_camera
                && (lods[0].is_some() || impostor.is_some() || s.density_map.is_some() || shaded);
            // Each sun cascade lists its copies and picks their levels by
            // its own texels; a copy's bounds cull it there, the foliage
            // box (`rest`) only tightening them.
            let listed = if sun.cast_shadows && off_camera {
                cascades
                    .min(scene.frame.quality.shadow_cascades)
                    .min(crate::MAX_CASCADES)
            } else {
                0
            };
            // Even a windless tree changes silhouette with the camera,
            // including parts whose card is drawn by the first part.
            // Levels a cascade picks by its own texels do not.
            let still_shadow = sway == 0.0
                && shader.is_none()
                && card.is_none()
                && (lods[0].is_none() || (split && listed > 0));
            // A batch drawing whole chunks in any pass needs the original
            // 64-byte stream. Only fully listed trees can use the root cache.
            let stream = if !foliage {
                MeshStream::Plain
            } else if sway > 0.0
                && off_camera
                && self.cull.is_some()
                && keys.iter().all(|k| self.chunks[k].slot.is_some())
            {
                MeshStream::Rooted
            } else {
                MeshStream::Foliage
            };
            for pass in [ScatterPass::Lit, ScatterPass::Prepass] {
                self.pipeline(device, shader, side, pass, false, stream, false);
            }
            for opaque in &opaque[..=lods.iter().flatten().count()] {
                let pass = ScatterPass::Shadow;
                self.pipeline(device, shader, side, pass, false, stream, *opaque);
            }
            let mut culled = Vec::with_capacity(keys.len());
            let to_terrain = frame.inverse();
            keys.retain(|k| {
                let c = &self.chunks[k];
                let Some(slot) = c.slot else {
                    culled.push(None);
                    return true;
                };
                // Its bounds are about the terrain, as its copies are.
                let center = c.center + at;
                let bound_r = c.radius + sway;
                // A list of a few copies may spread over a whole town: what
                // the view and the levels take is asked of each, or every
                // level of every model is drawn for a box about them all.
                let few = !c.roots.is_empty();
                let in_view = |b: &Vec4| view.intersects_sphere(b.truncate() + at, b.w + sway);
                let in_camera = view.intersects_sphere(center, bound_r)
                    && (!few || c.bounds.iter().any(in_view));
                if !in_camera {
                    // A probe has its own per-copy list. Without a row here a
                    // single-level tree behind the camera draws its entire
                    // chunk in every intersecting face as the camera turns.
                    if !off_camera && probes.due.is_empty() {
                        // Only plain meshes can draw whole in secondary passes.
                        if needs_off_camera {
                            culled.push(None);
                        }
                        return needs_off_camera;
                    }
                    if !has_other_views {
                        let in_dir = dir_shadow_reach > 0.0
                            && (center - camera).length()
                                <= dir_shadow_reach + bound_r * (1.0 + 2.0 * dir_shadow_throw);
                        let in_local = local_shadow_lights.iter().any(|&(pos, range)| {
                            (center - pos).length_squared() <= (range + bound_r).powi(2)
                        });
                        if !in_dir && !in_local {
                            // Rejected by both views. Leaving this in the batch
                            // as unlisted would draw the full LOD0 in shadow.
                            return false;
                        }
                    }
                }
                let flat = |c: Vec3| (c.x - camera.x).hypot(c.z - camera.z);
                let span = |of: &mut dyn Iterator<Item = &Vec3>| {
                    of.map(|&root| flat(root + at))
                        .fold((f32::MAX, 0.0f32), |(a, b), d| (a.min(d), b.max(d)))
                };
                cull_items.push(crate::scatter_cull::CullItem {
                    probe: None,
                    bounds: center.extend(bound_r),
                    id: d.id,
                    first_part: d.with.is_none(),
                    cell: (slots[si], k.chunk),
                    slot,
                    to_terrain,
                    offset: at,
                    root_motion: (stream == MeshStream::Rooted).then_some(gpu.moved),
                    extent,
                    copies: c.placed.as_ref().map_or(c.count, |p| {
                        p.copies
                            .load(std::sync::atomic::Ordering::Relaxed)
                            .min(crate::scatter_cull::MAX_CHUNK_COPIES)
                    }),
                    placed: c.placed.is_some(),
                    index_count,
                    radius: mesh_r,
                    sphere: impostor.map_or([0.; 4], |i| i.center.extend(i.radius).to_array()),
                    rest,
                    moves: sway,
                    distance: reach_m,
                    root: [gpu.fade[0], mesh_top, wind_row[2], recovery],
                    density_map: s.density_map,
                    levels: lods.map(|l| l.map(|(_, indices, error)| (indices, error))),
                    card_from,
                    card: impostor.is_some() && d.with.is_none(),
                    off_camera,
                    cascades: listed,
                    redrawn: !still_shadow,
                    reach: if few {
                        span(&mut c.roots.iter())
                    } else {
                        let flat = flat(center);
                        (flat - c.root_radius, flat + c.root_radius)
                    },
                    seen: few.then(|| {
                        let copies = c.roots.iter().zip(&*c.bounds);
                        span(&mut copies.filter(|(_, b)| in_view(b)).map(|(root, _)| root))
                    }),
                    scale,
                });
                culled.push(Some(cull_items.len() - 1));
                true
            });
            planned.push(culled);
            batches.push(ScatterBatch {
                culled: Vec::new(),
                lods: lods.map(|l| l.map(|(mesh, ..)| mesh)),
                lod_materials: d.lod_materials.map(|m| m.map(|m| m.index())),
                mesh: d.mesh.index(),
                material: d.material.index(),
                shader,
                cast_shadows,
                shelters: tall >= crate::systems::cover::canopy::CANOPY_HEIGHT
                    && scene.mesh_foliage(d.mesh).is_some_and(|f| f.leaves),
                still_shadow,
                cascades,
                opaque,
                side,
                offset: (si as u64 * SLOT) as u32,
                chunks: keys,
                sway,
                at,
                // A further part's far copies are its first part's card.
                impostor: impostor
                    .filter(|_| d.with.is_none())
                    .map(|i| i.material.index()),
                stream,
            });
        }
        crate::traffic::write_buffer(queue, &self.uniform, 0, &self.uniform_bytes);
        let frame = self.frame;
        self.retain_chunks(|_, c| frame - c.used < KEEP_FRAMES);
        let sets = &scene.world.instance_sets;
        // A set that left the scene: its buckets go, and every chunk built
        // from it with them. The buckets' own Arc is what kept the set's
        // address its own; once it is freed another set may be given the
        // address, and a chunk left under it would be drawn as that set's.
        let mut gone = Vec::new();
        self.instance_buckets.retain(|(ptr, _), (set, _)| {
            let live = sets.values().any(|s| Arc::ptr_eq(s, set));
            if !live {
                gone.push(*ptr as u64);
            }
            live
        });
        if !gone.is_empty() {
            self.retain_chunks(|k, _| {
                k.scatter.key.data != usize::MAX || !gone.contains(&k.scatter.key.source)
            });
        }
        if let Some(place) = &mut self.place {
            place.upload(device, queue);
        }
        // A full slot is 64 KiB, repeated for every possible level and
        // cascade. Bound speculative placement to 16 MiB of source slots;
        // larger arrivals pay one submission instead of gigabytes of lists.
        const BULK: usize = 256;
        let pending = self.counting.load(std::sync::atomic::Ordering::Acquire);
        if self.placed_chunks.len() + pending >= BULK {
            if !self.placed_chunks.is_empty() {
                let mut encoder =
                    crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
                self.place_chunks(device, &mut encoder, terrain_draws);
                queue.submit(Some(encoder.finish()));
            }
            #[cfg(not(target_arch = "wasm32"))]
            if whole || !scene.frame.display {
                let _ = crate::traffic::poll(device, wgpu::PollType::wait_indefinitely());
            }
            // Keep known chunks in every pass. Compact the plan and its rows
            // together before probes duplicate them. A missing row alone
            // would mean drawing the entire chunk in secondary views.
            let mut rows = 0;
            for (batch, indices) in batches.iter_mut().zip(&mut planned) {
                let mut read = indices.iter().copied();
                let mut kept = Vec::with_capacity(indices.len());
                batch.chunks.retain(|key| {
                    let index = read.next().unwrap();
                    if let Some(p) = &self.chunks[key].placed {
                        let n = p.copies.load(std::sync::atomic::Ordering::Relaxed);
                        if n == u32::MAX {
                            self.placement_pending = true;
                            return false;
                        }
                        if n == 0 {
                            return false;
                        }
                        if let Some(i) = index {
                            cull_items[i].copies = n;
                        }
                    }
                    kept.push(index.map(|i| {
                        cull_items[rows] = cull_items[i];
                        rows += 1;
                        rows - 1
                    }));
                    true
                });
                *indices = kept;
            }
            cull_items.truncate(rows);
            if self.placement_pending && starts && cfg!(target_arch = "wasm32") {
                crate::deferred::skip();
            }
        }
        // Cull readiness gates draws, not the descriptors those draws need.
        if starts {
            self.start_passes(&batches, !impostors.is_empty(), passes.0, passes.1);
        }
        // A plant new to the picture comes into every pass at once, all its
        // parts together; one that was drawn is never taken away.
        let scatters = &scene.world.scatters;
        let part = |i: usize| {
            let first = ScatterDraw::placed_by(scatters, i);
            (scatters[first].id, scatters[first].mesh.index())
        };
        let plant = |b: &ScatterBatch| part((u64::from(b.offset) / SLOT) as usize);
        let mut late = Vec::new();
        if withholds {
            // A part without its mesh has no batch, and one without its
            // texels draws a stand-in, whose alpha cuts every leaf away.
            let missing: Vec<_> = (scatters.iter().enumerate())
                .filter(|(_, d)| !uploaded(d.mesh, d.material))
                .map(|(i, _)| part(i))
                .collect();
            for b in batches.iter().filter(|b| !b.chunks.is_empty()) {
                let p = plant(b);
                if !self.drawn.contains(&p)
                    && (!self.batch_made(b, passes, casts) || missing.contains(&p))
                {
                    late.push(p);
                }
            }
        }
        if !late.is_empty() {
            crate::deferred::skip();
            for (b, rows) in batches.iter_mut().zip(&mut planned) {
                if late.contains(&plant(b)) {
                    b.chunks.clear();
                    rows.clear();
                }
            }
        }
        self.drawn.retain(|p| scatters.iter().any(|d| d.id == p.0));
        let drawn = batches.iter().filter(|b| !b.chunks.is_empty());
        self.drawn.extend(drawn.map(plant));
        // The copies the GPU culls draw from what it culled into: while the
        // cull's pipeline is not ready they are left out, so no pass draws
        // them unculled (a thinned scatter whole), and the host draws the
        // frame again (gpu/deferred.rs).
        if let Some(cull) = &mut self.cull
            && !cull_items.is_empty()
            && !cull.ready()
        {
            cull_items.clear();
            batches.clear();
            planned.clear();
        }
        // Where each culled chunk draws from, in the order planned.
        let mut cubes = Vec::new();
        if let Some(cull) = &mut self.cull {
            let count = cull_items.len();
            if count > 0 && lod_bias > 0.0 && focal > 0.0 {
                // All six 90-degree faces share one projection scale. Keep
                // camera reach and density, but evaluate the same pixel error
                // at the probe, independently of the driver's distance.
                for (&(_, i), faces) in probes.due.iter().zip(&probes.faces) {
                    let p = probes.active[i].0;
                    let ratio = 0.5 * p.face_size() as f32 / focal;
                    let face = (faces.len() == 1).then_some(faces.start);
                    for j in 0..count {
                        let mut item = cull_items[j];
                        item.probe = Some((p.position.extend(ratio), face));
                        item.off_camera = false;
                        item.cascades = 0;
                        item.card_from *= ratio;
                        cull_items.push(item);
                    }
                }
            }
            let places = cull.prepare(device, queue, &cull_items, lod);
            cull.split_depth =
                cull.split_depth && self.samples == 1 && self.card_depth.is_some() && cull.splits();
            if count > 0 {
                cubes.extend(places[count..].chunks_exact(count).map(<[_]>::to_vec));
            }
            for (b, items) in batches.iter_mut().zip(planned) {
                b.culled = items.into_iter().map(|i| i.map(|i| places[i])).collect();
            }
        }
        cull_items.clear();
        self.cull_items = cull_items;
        ScatterBatches {
            split_depth: self.cull.as_ref().is_some_and(|c| c.split_depth),
            scatters: batches,
            probes: cubes,
            impostors,
            cards,
        }
    }

    /// The crowds' cards: each its uniform at the slots from `first_slot`
    /// (its sphere, views, frames and elevation), the CPU path's records
    /// uploaded, and their pipelines made.
    #[allow(clippy::too_many_arguments)]
    fn prepare_cards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        base: ScatterGpu,
        light: Vec3,
        inputs: &[CardInput],
        cpu: &[crate::skin::SkinnedInstanceGpu],
        first_slot: usize,
    ) -> Vec<CardBatch> {
        if inputs.is_empty() {
            return Vec::new();
        }
        if !cpu.is_empty() {
            let size = std::mem::size_of_val(cpu) as u64;
            if self.card_instances.as_ref().is_none_or(|b| b.1 < size) {
                let cap = size.next_power_of_two();
                let buffer = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("crowd card records"),
                        size: cap,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                );
                self.card_instances = Some((buffer, cap));
            }
            let (buffer, _) = self.card_instances.as_ref().expect("made above");
            crate::traffic::write_buffer(queue, buffer, 0, bytemuck::cast_slice(cpu));
        }
        let out = inputs
            .iter()
            .enumerate()
            .map(|(k, c)| {
                let slot = first_slot + k;
                let mut gpu = base;
                gpu.impostor = c.center.extend(c.radius).to_array();
                gpu.impostor_grid = [0.0, 0.0, f32::from(u8::from(self.samples > 1)), 0.0];
                gpu.fade[2] = c.views as f32;
                gpu.fade[3] = c.frames as f32;
                gpu.impostor_light = light.extend(c.elevation).to_array();
                self.stage_uniform(slot, &gpu);
                CardBatch {
                    input: *c,
                    offset: (slot as u64 * SLOT) as u32,
                    group: None,
                }
            })
            .collect();
        for pass in [ScatterPass::Lit, ScatterPass::Prepass] {
            let kind = pass as u8 + CARD_KIND;
            if !self.pipelines.contains_key(&(None, Side::Double, kind)) {
                let d = LitDesc {
                    label: "crowd card",
                    module: self.lit_module.clone(),
                    declared: self.declared,
                    vs: "vs_crowd_card",
                    fs: "fs_crowd_card",
                    buffers: CARD_BUFFERS,
                    cull: None,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                };
                let p = self.lit_variants(device, d, pass, self.lit_fx_layout.clone(), None);
                self.pipelines.insert((None, Side::Double, kind), p);
            }
        }
        let key = (None, Side::Double, ScatterPass::Shadow as u8 + CARD_KIND);
        if !self.shadow_pipelines.contains_key(&key) {
            let set = self.card_shadows(device, true);
            crate::deferred::Start::start(&set);
            self.shadow_pipelines.insert(key, set);
        }
        out
    }
}
