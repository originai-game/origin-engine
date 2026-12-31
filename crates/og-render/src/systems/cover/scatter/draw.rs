use super::*;
use crate::gpu::bundle::Encode;

struct ChunkRun<'a> {
    page: u32,
    base: u64,
    args: &'a wgpu::Buffer,
    offset: u64,
    count: u32,
}

impl ChunkRun<'_> {
    fn draw(self, pass: &mut impl Encode) {
        pass.multi_draw_indexed_indirect(self.args, self.offset, self.count);
    }
}

impl ScatterBatch {
    /// Its level `l`'s: a shadow alone differs between them, by whether the
    /// level's own material is cut.
    fn pipeline_key(&self, pass: ScatterPass, l: usize) -> (Option<usize>, Side, u8) {
        let mut kind = pass as u8 + self.stream as u8;
        if pass == ScatterPass::Shadow && self.opaque[l] {
            kind += OPAQUE_SHADOW_KIND;
        }
        (self.shader, self.side, kind)
    }
}

impl ScatterRenderer {
    fn share_mesh_lit(&self) -> bool {
        cfg!(target_arch = "wasm32")
            && !crate::deferred::waits()
            && !self.features.contains(Features::DEBUG)
    }

    /// Queue the camera's variants together before a waiting pass serialises
    /// their compilation. Only the current batches, not the whole cache.
    pub(super) fn start_passes(
        &self,
        batches: &[ScatterBatch],
        impostors: bool,
        prepass: bool,
        secondary: bool,
    ) {
        let shared = crate::post::shares_prepass_depth(prepass, self.samples);
        let start = |lit| self.start_camera(lit, prepass, secondary);
        let scatter_cards = batches
            .iter()
            .any(|b| !b.chunks.is_empty() && b.impostor.is_some());
        if impostors || scatter_cards {
            start((None, Side::Double, IMPOSTOR_KIND));
            // A split cull draws the back cards over the front depth. Its
            // count arrives only after the first chunks have been placed.
            if shared
                && scatter_cards
                && let Some(p) = self.pipelines.get(&(
                    None,
                    Side::Double,
                    IMPOSTOR_KIND + ScatterPass::Prepass as u8 + EQUAL_KIND,
                ))
            {
                p.start(self.features);
            }
        }
        for batch in batches.iter().filter(|b| !b.chunks.is_empty()) {
            start(batch.pipeline_key(ScatterPass::Lit, 0));
        }
    }

    /// Asks for what the camera's prepass and lit pass draw the copies of
    /// the lit pipeline `(shader, side, kind)` with.
    fn start_camera(
        &self,
        (shader, side, kind): (Option<usize>, Side, u8),
        prepass: bool,
        secondary: bool,
    ) {
        let at = |over| self.pipelines.get(&(shader, side, kind + over));
        if prepass && let Some(p) = at(ScatterPass::Prepass as u8) {
            p.start(self.features);
        }
        let shared = crate::post::shares_prepass_depth(prepass, self.samples);
        let twin = at(EQUAL_KIND).filter(|_| shared);
        // The secondary mesh shader repeats the prepass cuts and can
        // draw over its depth. Cards need the kept surface instead.
        if let Some(p) = twin
            && (!secondary || kind == IMPOSTOR_KIND || !self.share_mesh_lit())
        {
            p.start(self.features);
        }
        if (twin.is_none() || secondary)
            && let Some(p) = at(0)
        {
            p.start(self.features);
        }
    }

    /// Whether the camera's passes and the shadow passes of the pipelines
    /// `shadows` can all draw the copies of the lit pipeline `lit` now, asking
    /// for what is missing: copies whose depth is drawn before their colour
    /// can be stand black before the sky.
    pub(super) fn made(
        &self,
        lit: (Option<usize>, Side, u8),
        (prepass, secondary): (bool, bool),
        shadows: impl IntoIterator<Item = (Option<usize>, Side, u8)>,
    ) -> bool {
        let made = |over| {
            (self.pipelines.get(&(lit.0, lit.1, lit.2 + over)))
                .is_some_and(|p| p.poll(self.features).is_some())
        };
        let shared = crate::post::shares_prepass_depth(prepass, self.samples);
        let camera = (!prepass || made(ScatterPass::Prepass as u8))
            && (made(0) || (shared && made(EQUAL_KIND)));
        if !camera {
            self.start_camera(lit, prepass, secondary);
        }
        (shadows.into_iter()).fold(camera, |all, key| {
            self.shadow_pipelines.get(&key).is_none_or(Deferred::ahead) && all
        })
    }

    /// [`Self::made`] for a batch, at each of its levels.
    pub(super) fn batch_made(&self, b: &ScatterBatch, passes: (bool, bool), casts: bool) -> bool {
        let levels = if casts && b.cast_shadows {
            b.lods.iter().flatten().count() + 1
        } else {
            0
        };
        let shadows = (0..levels).map(|l| b.pipeline_key(ScatterPass::Shadow, l));
        self.made(b.pipeline_key(ScatterPass::Lit, 0), passes, shadows)
    }

    /// [`Self::made`] for the cards of `kind` ([`IMPOSTOR_KIND`] or
    /// [`CARD_KIND`]).
    pub(super) fn cards_made(&self, kind: u8, passes: (bool, bool), casts: bool) -> bool {
        let key = |k| (None, Side::Double, k);
        let shadow = casts.then_some(key(kind + ScatterPass::Shadow as u8));
        self.made(key(kind), passes, shadow)
    }

    /// Places the chunks this frame built on the GPU, then culls this
    /// frame's chunks for the main camera on the GPU (before every pass
    /// that draws them; nothing without compute). Answers the queries each
    /// part's pass wrote (`timing.rs`), when timed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn encode<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        view: &crate::scatter_cull::CullView,
        textures: &dyn Fn(crate::TextureHandle) -> Option<&'t wgpu::TextureView>,
        terrain_draws: &[impl GroundDraw],
    ) -> Vec<(&'static str, std::ops::Range<u32>)> {
        let mut queries = Vec::new();
        let mut timed = |name, q0: u32, encoder: &crate::Encoder| {
            if encoder.timed() && encoder.used() > q0 {
                queries.push((name, q0..encoder.used()));
            }
        };
        let q0 = encoder.used();
        self.place_chunks(device, encoder, terrain_draws);
        timed("cover: place", q0, encoder);
        let Some(cull) = &mut self.cull else {
            return queries;
        };
        let q0 = encoder.used();
        cull.encode(device, queue, encoder, view, textures);
        timed("cull: scatter", q0, encoder);
        queries
    }

    pub(super) fn place_chunks(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        terrain_draws: &[impl GroundDraw],
    ) {
        if let Some(place) = &mut self.place
            && place.pending()
        {
            place.encode(device, encoder, terrain_draws);
            // Not as it is planned: a frame left then has placed nothing.
            self.planted |= !place.pending();
            // A placed chunk never changes in place. Read its instance count
            // once, without waiting, so empty ground costs no further draws
            // and sparse chunks need only their actual size in the cull list.
            let read = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("cover placement counts"),
                    size: 4 * self.placed_chunks.len() as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                },
            );
            let mut counts = Vec::with_capacity(self.placed_chunks.len());
            for key in &self.placed_chunks {
                let c = &self.chunks[key];
                encoder.copy_buffer_to_buffer(
                    c.buffer.as_ref().unwrap(),
                    c.offset + crate::cover_place::TAIL + 4,
                    &read,
                    counts.len() as u64 * 4,
                    4,
                );
                counts.push(c.placed.as_ref().unwrap().copies.clone());
            }
            let mapped = read.clone();
            let counting = self.counting.clone();
            counting.fetch_add(counts.len(), std::sync::atomic::Ordering::Relaxed);
            encoder.map_buffer_on_submit(&read, wgpu::MapMode::Read, .., move |result| {
                if result.is_ok()
                    && let Ok(data) = mapped.slice(..).get_mapped_range()
                {
                    for (count, &n) in counts.iter().zip(bytemuck::cast_slice::<_, u32>(&data)) {
                        count.store(n, std::sync::atomic::Ordering::Relaxed);
                    }
                    drop(data);
                    mapped.unmap();
                }
                counting.fetch_sub(counts.len(), std::sync::atomic::Ordering::Release);
            });
        }
    }

    /// World bounds of all shadow-casting scatter chunks and model
    /// impostor batches, plus whether any crowd card batch casts shadows
    /// (unbounded in world space). Used by shadow cache overlay culling so
    /// static shadow faces outside all casting scatter/impostor bounds stay
    /// cached.
    pub(crate) fn shadow_bounds(&self, all: &ScatterBatches) -> (Vec<CasterBound>, bool) {
        let mut bounds = Vec::new();
        for b in &all.scatters {
            // A still cover's shadow is kept (`still_shadow_parts`).
            if !b.cast_shadows || b.still_shadow {
                continue;
            }
            for k in &b.chunks {
                if let Some(c) = self.chunks.get(k)
                    && c.buffer.is_some()
                {
                    bounds.push(CasterBound {
                        center: c.center + b.at,
                        radius: c.radius + b.sway,
                        bounds: c.bounds.clone(),
                        at: b.at,
                        sway: b.sway,
                    });
                }
            }
        }
        for b in &all.impostors {
            if b.cast_shadows {
                bounds.push(CasterBound {
                    center: b.center,
                    radius: b.radius,
                    bounds: Arc::default(),
                    at: Vec3::ZERO,
                    sway: 0.0,
                });
            }
        }
        let cards_cast = all
            .cards
            .iter()
            .any(|b| b.input.cast_shadows && b.group.is_some());
        (bounds, cards_cast)
    }

    /// The still covers' chunks that cast (each its key's hash and world
    /// sphere): static casters the shadow cache keeps, a chunk that comes
    /// or goes, or whose mesh or cutting texture (`cast`: a mesh's and a
    /// material's revisions) does, invalidating the layers it reaches
    /// (`ShadowCache::terrain`).
    pub(crate) fn still_shadow_parts(
        &self,
        all: &ScatterBatches,
        cast: impl Fn(Option<usize>, Option<usize>) -> [Option<u64>; 2],
    ) -> Vec<crate::shadow_cache::Part> {
        use std::hash::{Hash, Hasher};
        let mut out = Vec::new();
        for b in all
            .scatters
            .iter()
            .filter(|b| b.cast_shadows && b.still_shadow)
        {
            let drawn = (
                cast(Some(b.mesh), Some(b.material)),
                b.lods.map(|m| cast(m, None)),
                b.lod_materials.map(|m| cast(None, m)),
            );
            for k in &b.chunks {
                let Some(c) = self.chunks.get(k).filter(|c| c.buffer.is_some()) else {
                    continue;
                };
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (
                    k,
                    c.shade,
                    b.cascades,
                    b.at.to_array().map(f32::to_bits),
                    drawn,
                )
                    .hash(&mut h);
                let hash = h.finish();
                out.push(crate::shadow_cache::Part {
                    hash,
                    surface: hash,
                    sphere: (c.center + b.at, c.radius),
                });
            }
        }
        out
    }

    /// What the weather map draws of the crowns `visible` keeps, whatever
    /// their order: their chunks, the ground and density map that placed
    /// them, their meshes and materials. 0 without any.
    pub(crate) fn crowns_key(
        &self,
        scene: &crate::RenderScene,
        all: &ScatterBatches,
        visible: impl Fn(Vec3, f32) -> bool,
        mesh_revision: impl Fn(usize) -> u64,
        material_revision: impl Fn(usize) -> u64,
    ) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut sum = 0u64;
        for b in all.scatters.iter().filter(|b| b.cast_shadows && b.shelters) {
            let source = &scene.world.scatters[(u64::from(b.offset) / SLOT) as usize];
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for m in std::iter::once(b.mesh).chain(b.lods.into_iter().flatten()) {
                (m, mesh_revision(m)).hash(&mut h);
            }
            let levels = b.lod_materials.into_iter().chain([b.impostor]).flatten();
            for m in std::iter::once(b.material).chain(levels) {
                (m, material_revision(m)).hash(&mut h);
            }
            if let Some(t) = source.scatter.density_map {
                (t.index(), scene.texture_revision(t.index())).hash(&mut h);
            }
            // A material's shader may move them with the clock.
            if b.shader.is_some() {
                scene.frame.render_time_s().to_bits().hash(&mut h);
            }
            let world = b.at.as_dvec3() + scene.frame.origin.as_dvec3();
            world.to_array().map(f64::to_bits).hash(&mut h);
            for k in &b.chunks {
                let Some(c) = self.chunks.get(k).filter(|c| c.buffer.is_some()) else {
                    continue;
                };
                if !visible(c.center + b.at, c.radius) {
                    continue;
                }
                let mut h = h.clone();
                let ground = self.revisions.get(k.scatter.key.data);
                (k, c.shade, &c.under, ground).hash(&mut h);
                sum = sum.wrapping_add(h.finish());
            }
        }
        sum
    }

    /// Draws the copies into a shadow pass: of cascade `cascade` (`None`:
    /// a local light's face), the still covers (`still`, the kept static
    /// casters) or the moving ones and the cards. `still: None` draws
    /// just the canopies for the weather map. A cover casts into the
    /// cascades its size allows (`ScatterBatch::cascades`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_shadow<'a, E: Encode>(
        &self,
        pass: &mut E,
        all: &ScatterBatches,
        material_group: impl Fn(usize) -> Option<&'a wgpu::BindGroup>,
        mesh: impl Fn(usize) -> Option<ScatterMesh<'a>>,
        visible: impl Fn(Vec3, f32) -> bool,
        cards: CardSource<'_>,
        (cascade, still): (Option<u32>, Option<bool>),
    ) -> (u32, u32) {
        let keep = |b: &ScatterBatch| match still {
            None => b.shelters,
            Some(s) => b.still_shadow == s && cascade.is_none_or(|c| c < b.cascades),
        };
        self.draw_where(
            pass,
            ScatterPass::Shadow,
            all,
            (material_group, mesh, visible),
            (None, ScatterView::Other, false, None),
            cards,
            (
                &keep,
                still == Some(false),
                cascade.filter(|_| still.is_some()),
            ),
        )
    }

    /// Draws `batches` into a pass (groups 0 and, for the lit passes, the
    /// frame bound by the caller): the chunks whose bounds `visible` keeps,
    /// with their copies' impostors, then the model impostors. The camera
    /// and each due cube draw their own lists, other views the second set
    /// where a chunk has one.
    /// `prepass_depth`: the lit pass goes on in the prepass's own depth
    /// (`post::shares_prepass_depth`), whose copies it tests for equality
    /// ([`EQUAL_KIND`]); `card_depth`: then the scatter group over its view
    /// depth ([`Self::card_depth_group`]), from which the cards take the
    /// surface the prepass found. Answers the draws and the copies in the
    /// chunks drawn.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw<'a, E: Encode>(
        &self,
        pass: &mut E,
        kind: ScatterPass,
        all: &ScatterBatches,
        material_group: impl Fn(usize) -> Option<&'a wgpu::BindGroup>,
        mesh: impl Fn(usize) -> Option<ScatterMesh<'a>>,
        visible: impl Fn(Vec3, f32) -> bool,
        fx_group: Option<&wgpu::BindGroup>,
        view: ScatterView,
        prepass_depth: bool,
        card_depth: Option<&wgpu::BindGroup>,
        cards: CardSource<'_>,
    ) -> (u32, u32) {
        self.draw_where(
            pass,
            kind,
            all,
            (material_group, mesh, visible),
            (fx_group, view, prepass_depth, card_depth),
            cards,
            (&|_| true, true, None),
        )
    }

    /// [`Self::draw`] of the cover batches `keep` keeps, and the model
    /// impostors and cards with `cards_too`.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn draw_where<'a, E: Encode>(
        &self,
        pass: &mut E,
        kind: ScatterPass,
        all: &ScatterBatches,
        (material_group, mesh, visible): (
            impl Fn(usize) -> Option<&'a wgpu::BindGroup>,
            impl Fn(usize) -> Option<ScatterMesh<'a>>,
            impl Fn(Vec3, f32) -> bool,
        ),
        (fx_group, view, prepass_depth, card_depth): (
            Option<&wgpu::BindGroup>,
            ScatterView,
            bool,
            Option<&wgpu::BindGroup>,
        ),
        cards: CardSource<'_>,
        (keep, cards_too, cascade): (&dyn Fn(&ScatterBatch) -> bool, bool, Option<u32>),
    ) -> (u32, u32) {
        let pipeline = |key: &(Option<usize>, Side, u8)| match kind {
            ScatterPass::Shadow => self.shadow_pipelines.get(key).and_then(Deferred::get),
            _ => self.pipelines.get(key).and_then(|v| v.get(self.features)),
        };
        // The main camera's prepass and lit pass draw the copies the GPU
        // cull kept for it; the other passes those it listed for them.
        use crate::scatter_cull::CullSet;
        let foreground = matches!(view, ScatterView::Foreground);
        let background = matches!(view, ScatterView::Background);
        let camera = foreground || background || matches!(view, ScatterView::Camera);
        let probe = match view {
            ScatterView::Probe(d) => all.probes.get(d),
            _ => None,
        };
        let set = match camera || probe.is_some() {
            true => CullSet::Camera,
            false => CullSet::OffCamera,
        };
        let culled_of = |b: &ScatterBatch, n: usize| {
            let at = b.culled.get(n).copied().flatten()?;
            let at = probe.map_or(at, |rows| rows[at.item as usize]);
            let set = cascade
                .map(CullSet::Cascade)
                .filter(|&s| at.has(s))
                .unwrap_or(set);
            self.cull
                .as_ref()
                .filter(|_| at.has(set))
                .map(|c| (c, at, set))
        };
        let (mut draws, mut copies) = (0, 0);
        let bind_with = |pass: &mut E, scatter: &wgpu::BindGroup, group, offset| {
            pass.set_bind_group(1, group, &[]);
            pass.set_bind_group(2, scatter, &[offset]);
            if kind != ScatterPass::Shadow
                && let Some(fx) = fx_group
            {
                pass.set_bind_group(3, fx, &[]);
            }
        };
        let bind_rest = |pass: &mut E, group, offset| bind_with(pass, &self.group, group, offset);
        // The cards over the prepass's own depth take its surface, through
        // their twin and the group with its view depth.
        let impostor = std::cell::OnceCell::new();
        let card = || {
            *impostor.get_or_init(|| {
                let key = kind as u8 + IMPOSTOR_KIND;
                if (kind == ScatterPass::Lit || background)
                    && camera
                    && prepass_depth
                    && let Some(g) = card_depth
                    && let Some(twin) = self.pipelines.get(&(None, Side::Double, key + EQUAL_KIND))
                {
                    // A pending depth-aware card may reuse a ready secondary
                    // pipeline, but must not enqueue another compile just to wait.
                    return twin.get(self.features).map(|p| (p, g)).or_else(|| {
                        self.pipelines
                            .get(&(None, Side::Double, key))?
                            .poll(self.features)
                            .map(|p| (p, &self.group))
                    });
                }
                pipeline(&(None, Side::Double, key)).map(|p| (p, &self.group))
            })
        };
        // Each chunk of a batch, where its copies are listed and whether the
        // view may see it: asked once, for all its levels and its card.
        let mut chunks = Vec::new();
        for b in &all.scatters {
            if b.chunks.is_empty() || (kind == ScatterPass::Shadow && !b.cast_shadows) || !keep(b) {
                continue;
            }
            let equal = kind == ScatterPass::Lit && camera && prepass_depth;
            let lit = b.pipeline_key(kind, 0);
            let p = if equal
                && self.share_mesh_lit()
                && let Some(twin) = self.pipelines.get(&(lit.0, lit.1, lit.2 + EQUAL_KIND))
            {
                twin.or_shared(self.features, &self.pipelines[&lit])
                    .get(self.features)
            } else if equal {
                pipeline(&(lit.0, lit.1, lit.2 + EQUAL_KIND)).or_else(|| pipeline(&lit))
            } else {
                pipeline(&lit)
            };
            let (Some(group), Some(p)) = (material_group(b.material), p) else {
                continue;
            };
            if mesh(b.mesh).is_none() {
                continue;
            }
            chunks.clear();
            chunks.extend(b.chunks.iter().enumerate().filter_map(|(n, k)| {
                let c = self.chunks.get(k)?;
                let buffer = c.buffer.as_ref()?;
                let shown = visible(c.center + b.at, c.radius + b.sway)
                    && in_bounds(&c.bounds, b.at, b.sway, &visible);
                Some((c, buffer, culled_of(b, n), shown))
            }));
            // The mesh, then its coarser levels: each draws its region of
            // the chunks' lists (a chunk drawn whole draws the mesh).
            let levels = std::iter::once(Some(b.mesh)).chain(b.lods).map_while(|m| m);
            let coarsest = b.lods.iter().flatten().count();
            for (l, m) in levels.enumerate() {
                if background && (l != coarsest || l < 2) {
                    continue;
                }
                let group = match l.checked_sub(1).and_then(|k| b.lod_materials[k]) {
                    Some(material) => match material_group(material) {
                        Some(g) => g,
                        None => continue,
                    },
                    None => group,
                };
                let own = b.pipeline_key(kind, l);
                let Some(p) = (if own == lit { Some(p) } else { pipeline(&own) }) else {
                    continue;
                };
                let mut bound = false;
                let Some(ScatterMesh {
                    vertices,
                    indices,
                    count,
                    foliage,
                }) = mesh(m)
                else {
                    continue;
                };
                // A foliage batch's pipeline reads each level's own stream.
                let foliage = foliage.filter(|_| b.stream != MeshStream::Plain);
                if b.stream != MeshStream::Plain && foliage.is_none() {
                    continue;
                }
                // One call draws the arguments that lie between two chunks
                // too, where they draw nothing: a chunk's without a region
                // for this level, and one's out of the view (`empty`).
                let mut run: Option<ChunkRun> = None;
                let mut empty = true;
                for &(c, buffer, culled, shown) in &chunks {
                    // Only chunks wholly in the coarsest mesh band are
                    // deferred. Near chunks occlude cards with all levels.
                    if l > 1 && l == coarsest && (foreground || background) {
                        let finer = l as u32 - 1;
                        let far = culled.is_some_and(|(_, at, set)| !at.lists_level(set, finer));
                        if far != background {
                            empty = false;
                            continue;
                        }
                    }
                    let drawn = match culled {
                        Some((_, at, set)) => at.lists_level(set, l as u32),
                        None => l == 0,
                    };
                    if !drawn {
                        continue;
                    }
                    if !shown {
                        // The cull tests each copy against the camera's view
                        // and a cascade's, not against the other views.
                        empty &= (camera || cascade.is_some())
                            && run.as_ref().zip(culled).is_none_or(|(r, (cull, at, set))| {
                                r.page == at.page && r.base == cull.level_args(&at, set, l as u32).0
                            });
                        continue;
                    }
                    if !bound {
                        pass.set_pipeline(p);
                        bind_rest(pass, group, b.offset);
                        bound = true;
                        pass.set_vertex_buffer(0, vertices);
                        if let Some((f, seeds)) = foliage {
                            pass.set_vertex_buffer(2, f);
                            if b.stream == MeshStream::Rooted && kind != ScatterPass::Shadow {
                                pass.set_vertex_buffer(3, seeds);
                            }
                        }
                        pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
                    }
                    match culled {
                        Some((cull, at, set)) => {
                            let (from, args, offset) = cull.level_args(&at, set, l as u32);
                            let reached = run.as_mut().filter(|r| {
                                let next = r.offset + u64::from(r.count) * 20;
                                r.page == at.page
                                    && r.base == from
                                    && (next == offset || empty && next < offset)
                            });
                            empty = true;
                            if let Some(r) = reached {
                                r.count = ((offset - r.offset) / 20) as u32 + 1;
                            } else {
                                if let Some(prev) = run.take() {
                                    prev.draw(pass);
                                }
                                pass.set_vertex_buffer(1, cull.list(&at).slice(from..));
                                if cull.multi_draw {
                                    run = Some(ChunkRun {
                                        page: at.page,
                                        base: from,
                                        args,
                                        offset,
                                        count: 1,
                                    });
                                } else {
                                    pass.draw_indexed_indirect(args, offset);
                                }
                            }
                        }
                        None => {
                            if let Some(prev) = run.take() {
                                prev.draw(pass);
                            }
                            pass.set_vertex_buffer(1, buffer.slice(c.offset..));
                            match c.placed {
                                // Its job wrote its count into its draw.
                                Some(_) => pass.draw_indexed_indirect(
                                    buffer,
                                    c.offset + crate::cover_place::TAIL,
                                ),
                                None => pass.draw_indexed(0..count, 0, 0..c.count),
                            }
                        }
                    }
                    draws += 1;
                    if l == 0 {
                        copies += c.count;
                    }
                }
                if let Some(last) = run {
                    last.draw(pass);
                }
            }
            // The same chunks' far copies as the impostor: the cull lists
            // them apart, and the vertex stages split each copy between
            // the two by its distance.
            if foreground {
                continue;
            }
            let Some(m) = b.impostor else {
                continue;
            };
            let Some(group) = material_group(m) else {
                continue;
            };
            let mut bound = false;
            for &(c, buffer, culled, shown) in &chunks {
                if !shown {
                    continue;
                }
                if culled.is_some_and(|(_, at, set)| !at.lists_card(set)) {
                    continue;
                }
                if !bound {
                    let Some((ip, impostor_group)) = card() else {
                        break;
                    };
                    pass.set_pipeline(ip);
                    bind_with(pass, impostor_group, group, b.offset);
                    bound = true;
                }
                match culled {
                    Some((cull, at, set)) => {
                        pass.set_vertex_buffer(0, cull.list(&at).slice(at.card_offset(set)..));
                        let (args, offset) = cull.card_args(&at, set);
                        pass.draw_indirect(args, offset);
                    }
                    None => {
                        pass.set_vertex_buffer(0, buffer.slice(c.offset..));
                        match c.placed {
                            Some(_) => {
                                pass.draw_indirect(buffer, c.offset + crate::cover_place::TAIL + 20)
                            }
                            None => pass.draw(0..IMPOSTOR_CARD_VERTICES, 0..c.count),
                        }
                    }
                }
                draws += 1;
            }
        }
        if foreground {
            return (draws, copies);
        }
        // The model impostors, an instanced card per batch.
        if cards_too
            && self.cards_shown
            && let Some((buffer, _)) = &self.impostor_instances
        {
            for b in &all.impostors {
                if kind == ScatterPass::Shadow && !b.cast_shadows {
                    continue;
                }
                let Some(group) = material_group(b.material) else {
                    continue;
                };
                if !visible(b.center, b.radius) {
                    continue;
                }
                let Some((ip, impostor_group)) = card() else {
                    break;
                };
                pass.set_pipeline(ip);
                bind_with(pass, impostor_group, group, b.offset);
                let stride = std::mem::size_of::<crate::instances::GpuTransform>() as u64;
                pass.set_vertex_buffer(0, buffer.slice(b.first as u64 * stride..));
                pass.draw(0..IMPOSTOR_CARD_VERTICES, 0..b.count);
                draws += 1;
                copies += b.count;
            }
        }
        // The crowds' cards: the cull's row of them, or the CPU path's
        // records drawn whole (the depth test keeps what the cull would).
        let card_key = (None, Side::Double, kind as u8 + CARD_KIND);
        if cards_too && self.crowd_cards_shown {
            for b in &all.cards {
                if kind == ScatterPass::Shadow && !b.input.cast_shadows {
                    continue;
                }
                let Some(group) = &b.group else { continue };
                let source = match (cards, b.input.cpu, &self.card_instances) {
                    (CardSource::Gpu(cc, row), _, _) => {
                        Some((cc.row_records(row), Some((cc, row)), 0))
                    }
                    (CardSource::Cpu, Some((first, count)), Some((buffer, _))) => {
                        let stride = crate::skin::SKINNED_INSTANCE_STRIDE;
                        Some((buffer.slice(first as u64 * stride..), None, count))
                    }
                    _ => None,
                };
                let Some((slice, gpu, count)) = source else {
                    continue;
                };
                // Its members' own weather is this crowd's, not the frame's.
                let features = self.features.with(Features::CARRIED, b.input.worn);
                let cp = match kind {
                    ScatterPass::Shadow => pipeline(&card_key),
                    _ => (self.pipelines.get(&card_key)).and_then(|v| v.get(features)),
                };
                let Some(cp) = cp else { continue };
                pass.set_pipeline(cp);
                bind_rest(pass, group, b.offset);
                pass.set_vertex_buffer(0, slice);
                pass.set_index_buffer(self.card_quad.slice(..), wgpu::IndexFormat::Uint32);
                match gpu {
                    Some((cc, row)) => {
                        let (args, at) = cc.draw_args(row, b.input.draw);
                        pass.draw_indexed_indirect(args, at)
                    }
                    None => pass.draw_indexed(0..6, 0, 0..count),
                }
                draws += 1;
            }
        }
        (draws, copies)
    }
}
