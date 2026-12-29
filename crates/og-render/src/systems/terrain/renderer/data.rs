//! A terrain's GPU data: its tiles uploaded and kept in step with the scene.

use super::*;

/// What a frame's terrains draw of one data.
struct Wanted {
    /// Its tiles, best first.
    tiles: Vec<u32>,
    capacity: u32,
    laid: Option<Arc<LaidGround>>,
}

/// The bytes of what is laid over a field.
fn laid_bytes(laid: &Option<Arc<LaidGround>>) -> u64 {
    laid.as_ref().map_or(0, |l| l.words().len() as u64 * 4)
}

impl TerrainRenderer {
    /// The tile arrays for `layout` with `capacity` slots.
    pub(super) fn make_data(
        &mut self,
        device: &wgpu::Device,
        layout: TerrainLayout,
        capacity: u32,
        revision: u64,
        source: &TerrainSource,
        laid: Option<Arc<LaidGround>>,
    ) -> GpuData {
        // `capacity` slots.
        let layers = capacity;
        let array = |label, (width, height): (u32, u32), mips: u32, format, pages: u32| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: layers * pages,
                },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                // Bound as an array however many layers it has (WebGPU compatibility mode infers `2d` for one).
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
            });
            let v = t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            (t, v)
        };
        // Unfiltered f32 loads need no sampled texture slot. Keep the exact
        // height/horizon layout, leaving the sixteenth texture for decals.
        let heights = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("terrain heights"),
                // The slots, the field's halo, then what is laid over it.
                size: u64::from(layout.heights_side())
                    * u64::from(layout.heights_rows())
                    * u64::from(layers)
                    * 4
                    + u64::from(layout.ring_words()) * 4
                    + laid_bytes(&laid),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let ns = layout.normals_side();
        let (normals, normals_view) = array(
            "terrain normals",
            (ns, ns),
            crate::mips::mip_count(ns, ns),
            NORMALS_FORMAT,
            1,
        );
        // Slot s's page p is layer s · pages + p.
        let control = (layout.control > 0).then(|| {
            let cs = layout.control_side();
            array(
                "terrain control",
                (cs, cs),
                crate::mips::mip_count(cs, cs),
                wgpu::TextureFormat::Rgba8Unorm,
                layout.pages.max(1),
            )
        });
        let table = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("terrain tiles"),
                size: TABLE_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        self.generations += 1;
        GpuData {
            revision,
            layout,
            capacity,
            generation: self.generations,
            heights,
            normals,
            normals_view,
            control,
            table,
            table_cpu: vec![-1.0; MAX_TERRAIN_TILES as usize],
            table_rev: 0,
            last_settled: None,
            slots: (0..capacity).map(|_| None).collect(),
            by_tile: Default::default(),
            laid,
            ring_current: false,
            range: source.range(),
            streamed: source.handed().is_some(),
            drawn: false,
        }
    }

    /// Writes one tile's horizon and hole mask into slot `slot`.
    fn upload_horizon(queue: &wgpu::Queue, gpu: &GpuData, slot: u32, tile: &TerrainTile) {
        // The horizon words in the rows under the heights as numbers (exact:
        // each under 2^24), then from the next row the hole mask's words
        // (`pack_hole_words`), each part's last row padded.
        let hs = gpu.layout.heights_side();
        let rows = gpu.layout.heights_rows() - hs;
        let mut words = vec![0f32; (rows * hs) as usize];
        for (w, v) in words.iter_mut().zip(tile.horizon.iter()) {
            *w = *v as f32;
        }
        if let Some(mask) = &tile.holes {
            let at = (gpu.layout.horizon_words().div_ceil(hs) * hs) as usize;
            let packed = crate::terrain_tiles::pack_hole_words(mask);
            words[at..at + packed.len()].copy_from_slice(&packed);
        }
        let row = u64::from(slot) * u64::from(gpu.layout.heights_rows()) + u64::from(hs);
        crate::traffic::write_buffer(
            queue,
            &gpu.heights,
            row * u64::from(hs) * 4,
            bytemuck::cast_slice(&words),
        );
    }

    /// Writes one tile into slot `slot`.
    pub(super) fn upload_tile(queue: &wgpu::Queue, gpu: &GpuData, slot: u32, tile: &TerrainTile) {
        fn layer(texture: &wgpu::Texture, mip: u32, slot: u32) -> wgpu::TexelCopyTextureInfo<'_> {
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: mip,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: slot,
                },
                aspect: wgpu::TextureAspect::All,
            }
        }
        let size = |side: u32| wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        let row = |side: u32, bytes: u32| wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side * bytes),
            rows_per_image: None,
        };
        let hs = gpu.layout.heights_side();
        let offset = u64::from(slot) * u64::from(hs) * u64::from(gpu.layout.heights_rows()) * 4;
        crate::traffic::write_buffer(
            queue,
            &gpu.heights,
            offset,
            bytemuck::cast_slice(&tile.heights),
        );
        Self::upload_horizon(queue, gpu, slot, tile);
        let mut at = 0usize;
        for (mip, side) in crate::terrain_tiles::mip_sides(gpu.layout.normals_side())
            .into_iter()
            .enumerate()
        {
            let n = (side * side) as usize;
            if let Some(texels) = tile.normals.get(at..at + n) {
                crate::traffic::write_texture(
                    queue,
                    layer(&gpu.normals, mip as u32, slot),
                    bytemuck::cast_slice(texels),
                    row(side, 4),
                    size(side),
                );
            }
            at += n;
        }
        if let (Some((texture, _)), Some(control)) = (&gpu.control, &tile.control) {
            let pages = gpu.layout.pages.max(1);
            let mut at = 0usize;
            for page in 0..pages {
                for (mip, side) in crate::terrain_tiles::mip_sides(gpu.layout.control_side())
                    .into_iter()
                    .enumerate()
                {
                    let n = (side * side * 4) as usize;
                    if let Some(texels) = control.get(at..at + n) {
                        crate::traffic::write_texture(
                            queue,
                            layer(texture, mip as u32, slot * pages + page),
                            texels,
                            row(side, 4),
                            size(side),
                        );
                    }
                    at += n;
                }
            }
        }
    }

    /// Each resident tile's fade and the tick they last stepped at, for a
    /// presentation checkpoint (`renderer/history.rs`).
    pub(crate) fn save(&self) -> TerrainSave {
        let mut fades = Vec::new();
        for (i, d) in self.datas.iter().enumerate() {
            for st in d.iter().flat_map(|d| d.slots.iter().flatten()) {
                fades.push((i, st.tile, st.fade, st.data.ground()));
            }
        }
        TerrainSave {
            fades,
            tick: self.fade_tick,
        }
    }

    /// Brings back [`TerrainRenderer::save`]'s fades: a tile resident now
    /// with the same data takes its saved fade, and one the save did not
    /// hold is drawn in (it arrived on another branch).
    pub(crate) fn restore(&mut self, saved: &TerrainSave) {
        for (i, d) in self.datas.iter_mut().enumerate() {
            for st in d.iter_mut().flat_map(|d| d.slots.iter_mut().flatten()) {
                let data = st.data.ground();
                st.fade = saved
                    .fades
                    .iter()
                    .find(|f| f.0 == i && f.1 == st.tile && f.3 == data)
                    .map_or(1.0, |f| f.2);
            }
        }
        self.fade_tick = saved.tick;
        // Tiles the save held that are not resident now take their fade
        // when they are uploaded again (the next sync).
        self.restored = Some(saved.clone());
    }

    /// The GPU memory the terrains hold: each data's heights, normals,
    /// control maps and tile table, and each drawn terrain's packed layer
    /// maps.
    pub(crate) fn bytes(&self) -> u64 {
        let tiles: u64 = self
            .datas
            .iter()
            .flatten()
            .map(|g| {
                g.heights.size()
                    + crate::gpu::texture::texture_bytes(&g.normals)
                    + g.control
                        .as_ref()
                        .map_or(0, |(t, _)| crate::gpu::texture::texture_bytes(t))
                    + g.table.size()
            })
            .sum();
        let maps: u64 = self
            .slots
            .iter()
            .filter_map(|s| s.maps.as_ref())
            .flat_map(|m| [&m.albedo, &m.normal])
            .map(|v| crate::gpu::texture::texture_bytes(v.texture()))
            .sum();
        tiles + maps
    }

    /// Frees what no terrain this frame draws needs: a data whose source
    /// changed since it was uploaded (removed, or set again; it would be
    /// built again before it draws) and the bind groups of draw slots past
    /// the frame's terrains, which hold the last data they drew.
    pub(super) fn forget_undrawn(&mut self, scene: &crate::RenderScene) {
        if self.scene != scene.id() {
            self.scene = scene.id();
            self.datas.clear();
            for slot in &mut self.slots {
                slot.group = None;
                slot.maps = None;
                slot.corners = None;
                slot.corners_content = None;
                slot.corner_level_keys = [None; MAX_TERRAIN_LEVELS];
                slot.far = None;
            }
            return;
        }
        let (_, revisions) = scene.terrain_sources();
        let drawn: std::collections::BTreeSet<usize> = scene
            .world
            .terrains
            .iter()
            .map(|t| t.terrain.index())
            .collect();
        for (i, d) in self.datas.iter_mut().enumerate() {
            let stale = d
                .as_ref()
                .is_some_and(|g| revisions.get(i).is_none_or(|&r| r != g.revision));
            if stale && !drawn.contains(&i) {
                *d = None;
            }
        }
        // A slot no terrain draws from frees its group, packed maps, corners and far albedo.
        for slot in self.slots.iter_mut().skip(scene.world.terrains.len()) {
            slot.group = None;
            slot.maps = None;
            slot.corners = None;
            slot.corners_content = None;
            slot.corner_level_keys = [None; MAX_TERRAIN_LEVELS];
            slot.far = None;
        }
    }

    /// Brings every drawn data's slots to this frame's tiles: the tiles
    /// each terrain wants around the camera (made from a field in memory,
    /// or taken from those handed over), uploaded into free slots, the
    /// others evicted; streamed tiles fade in over their parents.
    pub(super) fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        view: TerrainView,
    ) -> Result<(), crate::RenderError> {
        debug_assert_eq!(self.scene, scene.id());
        self.uploads = 0;
        self.resident = 0;
        // The ticks the fades step this frame: those since the last frame
        // stepped them (none on the tick already drawn, a tick back, or the
        // first frame); past [`FADE_CATCH_UP`] every tile is in.
        let elapsed = match self.fade_tick {
            Some(t) if scene.frame.tick >= t => scene.frame.tick - t,
            _ => 0,
        };
        let settle_all = elapsed > FADE_CATCH_UP;
        let fade_ticks = elapsed.min(FADE_CATCH_UP);
        if !self.settled {
            self.fade_tick = Some(scene.frame.tick);
        }
        let (sources, revisions) = scene.terrain_sources();
        self.datas.resize_with(sources.len(), || None);
        // Each data's wanted tiles, over every terrain drawing it, best first.
        let mut wanted: og_core::IdMap<usize, Wanted> = Default::default();
        for (ti, t) in scene.world.terrains.iter().enumerate() {
            let i = t.terrain.index();
            let Some(source) = sources.get(i) else {
                continue;
            };
            let layout = source
                .layout()
                .map_err(|e| crate::RenderError::InvalidData(format!("terrain {i}: {e}")))?;
            // The atlases' layers must stay within `max_layers`. (`max`/`min`,
            // not `clamp`: a device with eight layers or fewer must not
            // panic.)
            let height_bytes =
                u64::from(layout.heights_side()) * u64::from(layout.heights_rows()) * 4;
            let height_slots = device
                .limits()
                .max_storage_buffer_binding_size
                .saturating_sub(u64::from(layout.ring_words()) * 4 + laid_bytes(&t.laid))
                / height_bytes;
            if height_slots == 0 {
                return Err(crate::RenderError::InvalidData(format!(
                    "terrain {i}: its halo of {} samples does not fit this device's buffers",
                    layout.halo
                )));
            }
            let max_slots = (self.max_layers / layout.pages.max(1)).max(1) as u64;
            let capacity = (t.lod.budget() / layout.slot_bytes().max(1))
                .max(8)
                .min(max_slots)
                .min(height_slots)
                .min(layout.tile_count() as u64) as u32;
            let view = TerrainView {
                detail: scene.scatter_detail(ti),
                ..view
            };
            let list = terrain_tiles_wanted(&layout, t, source.range(), &view, capacity as usize);
            let entry = wanted.entry(i).or_insert(Wanted {
                tiles: Vec::new(),
                capacity,
                laid: t.laid.clone(),
            });
            entry.capacity = entry.capacity.max(capacity);
            for tile in list {
                if !entry.tiles.contains(&tile) {
                    entry.tiles.push(tile);
                }
            }
        }
        for (i, want) in wanted {
            let Wanted {
                tiles: list,
                capacity,
                laid,
            } = want;
            let source = &sources[i];
            let layout = source.layout().map_err(crate::RenderError::InvalidData)?;
            let streamed = source.handed().is_some();
            let keep = self.datas[i]
                .take()
                .filter(|g| g.layout == layout && g.capacity == capacity)
                .filter(|g| g.laid.as_ref().map(Arc::as_ptr) == laid.as_ref().map(Arc::as_ptr));
            // The tiles held whose ground is another now.
            let mut remade = std::collections::HashSet::new();
            let mut gpu = match keep {
                Some(mut g) if g.revision == revisions[i] => {
                    g.streamed = streamed;
                    g
                }
                Some(mut g)
                    if matches!(source, TerrainSource::Data(..))
                        && let Some(edits) = scene.terrain_edits_since(i, g.revision) =>
                {
                    // Edited in place: only the tiles the edits reach.
                    g.revision = revisions[i];
                    let half = layout.size * 0.5;
                    for (lo, hi) in edits {
                        if lo.cmple(-half).any() || hi.cmpge(half).any() {
                            g.ring_current = false;
                        }
                        crate::terrain_tiles::edited_tiles(&layout, lo, hi, |t| {
                            remade.insert(t);
                        });
                    }
                    g.streamed = streamed;
                    g
                }
                Some(mut g) => {
                    // Replaced: every one.
                    g.revision = revisions[i];
                    remade.extend(g.by_tile.keys());
                    g.ring_current = false;
                    g.streamed = streamed;
                    g
                }
                None => self.make_data(device, layout, capacity, revisions[i], source, laid),
            };
            gpu.range = source.range();
            if !gpu.ring_current {
                let slots = u64::from(layout.heights_side())
                    * u64::from(layout.heights_rows())
                    * u64::from(capacity);
                if let Some(laid) = &gpu.laid {
                    crate::traffic::write_buffer(
                        queue,
                        &gpu.heights,
                        (slots + u64::from(layout.ring_words())) * 4,
                        bytemuck::cast_slice(laid.words()),
                    );
                }
                if let TerrainSource::Data(d, ..) = source
                    && layout.halo > 0
                {
                    crate::traffic::write_buffer(
                        queue,
                        &gpu.heights,
                        slots * 4,
                        bytemuck::cast_slice(&d.ring(&layout)),
                    );
                }
                gpu.ring_current = true;
            }
            // The tiles to hold, best first: every one after its parent.
            let mut target: Vec<(u32, Arc<TerrainTile>)> = Vec::new();
            let mut chosen = std::collections::HashSet::new();
            for &tile in list.iter().take(capacity as usize) {
                if let Some(p) = layout.parent(tile)
                    && !chosen.contains(&p)
                {
                    continue;
                }
                let data = match (source, source.handed()) {
                    (_, Some(tiles)) => match tiles.get(&tile) {
                        Some(t) => t.clone(),
                        None => continue,
                    },
                    (TerrainSource::Data(_, _, Ok(field), _), None) => {
                        match gpu.by_tile.get(&tile).filter(|_| !remade.contains(&tile)) {
                            Some(&s) => gpu.slots[s].as_ref().expect("held").data.clone(),
                            None => Arc::new(field.tile(tile)),
                        }
                    }
                    _ => continue,
                };
                chosen.insert(tile);
                target.push((tile, data));
            }
            let mut table_dirty = !gpu.drawn || gpu.last_settled != Some(self.settled);
            // A tile made again keeps its slot and its fade: drawn coarser for
            // a while, the ground of an edit would seem to shade itself.
            for (tile, data) in &target {
                let Some(&s) = gpu.by_tile.get(tile) else {
                    continue;
                };
                let held = &gpu.slots[s].as_ref().expect("held").data;
                if Arc::ptr_eq(held, data) {
                    continue;
                }
                if held.ground() == data.ground() {
                    Self::upload_horizon(queue, &gpu, s as u32, data);
                } else {
                    Self::upload_tile(queue, &gpu, s as u32, data);
                    gpu.table_rev = gpu.table_rev.wrapping_add(1);
                    self.uploads += 1;
                }
                gpu.slots[s].as_mut().expect("held").data = data.clone();
            }
            // Evict what is not held this frame.
            for s in 0..gpu.slots.len() {
                let stale = match &gpu.slots[s] {
                    Some(st) => !target
                        .iter()
                        .any(|(t, d)| *t == st.tile && Arc::ptr_eq(d, &st.data)),
                    None => false,
                };
                if stale {
                    let st = gpu.slots[s].take().expect("held");
                    gpu.by_tile.remove(&st.tile);
                    table_dirty = true;
                }
            }
            let fade_in = scene
                .world
                .terrains
                .iter()
                .filter(|t| t.terrain.index() == i)
                .all(|t| t.fade_in);
            let fresh_fade = if streamed && gpu.drawn && fade_in {
                0.0
            } else {
                1.0
            };
            if !fade_in {
                for st in gpu.slots.iter_mut().flatten() {
                    if st.fade != 1.0 {
                        st.fade = 1.0;
                        table_dirty = true;
                    }
                }
            }
            // The resident tiles' fades step once a tick since the last
            // frame, each once its parent has fully faded in, before this
            // frame's arrivals: a tile's fade is a function of the ticks
            // since it arrived, never of the frames drawn.
            // A capture draws them settled and steps nothing.
            if !self.settled {
                let per_tick = 1.0 / (scene.frame.tick_rate.max(1e-3) * FADE_SECONDS);
                for _ in 0..fade_ticks {
                    let parents_in: Vec<bool> = gpu
                        .slots
                        .iter()
                        .map(|s| match s {
                            Some(st) => layout.parent(st.tile).is_none_or(|p| {
                                gpu.by_tile
                                    .get(&p)
                                    .and_then(|&ps| gpu.slots[ps].as_ref())
                                    .is_some_and(|ps| ps.fade >= 1.0)
                            }),
                            None => false,
                        })
                        .collect();
                    for (s, parent_in) in gpu.slots.iter_mut().zip(parents_in) {
                        if let Some(st) = s
                            && st.fade < 1.0
                            && parent_in
                        {
                            // The last step's rounding is not left short of whole.
                            st.fade += per_tick;
                            if st.fade >= 1.0 - 1e-4 {
                                st.fade = 1.0;
                            }
                            table_dirty = true;
                        }
                    }
                }
                if settle_all {
                    for st in gpu.slots.iter_mut().flatten() {
                        if st.fade != 1.0 {
                            st.fade = 1.0;
                            table_dirty = true;
                        }
                    }
                }
            }
            for (tile, data) in &target {
                if gpu.by_tile.contains_key(tile) {
                    continue;
                }
                let Some(slot) = gpu.slots.iter().position(Option::is_none) else {
                    break;
                };
                Self::upload_tile(queue, &gpu, slot as u32, data);
                let ground = data.ground();
                let fade = self
                    .restored
                    .as_ref()
                    .and_then(|r| {
                        r.fades
                            .iter()
                            .find(|f| f.0 == i && f.1 == *tile && f.3 == ground)
                    })
                    .map_or(fresh_fade, |f| f.2);
                gpu.slots[slot] = Some(SlotTile {
                    tile: *tile,
                    data: data.clone(),
                    fade,
                });
                gpu.by_tile.insert(*tile, slot);
                self.uploads += 1;
                table_dirty = true;
            }
            if table_dirty {
                self.table_scratch.resize(MAX_TERRAIN_TILES as usize, 0.0);
                self.table_scratch.fill(0.0);
                for (s, st) in gpu.slots.iter().enumerate() {
                    if let Some(st) = st {
                        let fade = if self.settled { 1.0 } else { st.fade };
                        self.table_scratch[st.tile as usize] =
                            (s as f32 + 1.0) * 256.0 + (fade * 255.0).round();
                    }
                }
                if self.table_scratch != gpu.table_cpu {
                    crate::traffic::write_buffer(
                        queue,
                        &gpu.table,
                        0,
                        bytemuck::cast_slice(&self.table_scratch),
                    );
                    gpu.table_cpu.copy_from_slice(&self.table_scratch);
                    gpu.table_rev = gpu.table_rev.wrapping_add(1);
                }
            }
            gpu.last_settled = Some(self.settled);
            // A terrain handed no tile yet shows none: its first do not fade in.
            gpu.drawn |= !gpu.by_tile.is_empty();
            self.resident += gpu.by_tile.len() as u32;
            self.datas[i] = Some(gpu);
        }
        if !self.settled {
            self.restored = None;
        }
        Ok(())
    }
}
