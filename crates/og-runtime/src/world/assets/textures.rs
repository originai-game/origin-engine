//! Cooked textures and texture arrays: decoding, transcoding and linking.

use super::*;

#[cfg(not(target_arch = "wasm32"))]
mod native;

impl Assets {
    /// Cooked texture `id` for the host's texture hook. A Basis texture's
    /// file is let go of once read: what the host holds is asked about by
    /// the texture's facts, its `ktx2` empty, and one the host let go of is
    /// read again, `Pending` while a host fetches it.
    pub(crate) fn texture_from(
        &self,
        id: &str,
        owner: Option<usize>,
        formats: Option<&og_render::TextureFormats>,
    ) -> Fetch<og_bundle::runtime::CookedTexture> {
        let texture = self
            .source(id, owner)
            .and_then(|owner| match self.facts_read(id, owner) {
                Some(t) if hooks().is_some_and(|h| h.texture_held(&t, formats)) => Ok(Some(t)),
                _ => self.read_texture(id, owner),
            });
        match texture {
            Ok(Some(t)) => Fetch::Ready(t),
            Ok(None) => Fetch::Pending,
            Err(e) => Fetch::Failed(e),
        }
    }

    /// What cooked texture `id` is; its `ktx2` may be empty.
    pub(crate) fn texture_facts(
        &self,
        id: &str,
        owner: Option<usize>,
    ) -> Result<og_bundle::runtime::CookedTexture, String> {
        let owner = self.source(id, owner)?;
        match self.facts_read(id, owner) {
            Some(t) => Ok(t),
            None => self.read_texture(id, owner)?.ok_or_else(|| {
                format!("{id} is still being fetched; load it once its bundle is ready")
            }),
        }
    }

    /// The facts kept of a texture read before, unless its file changed.
    fn facts_read(&self, id: &str, owner: usize) -> Option<og_bundle::runtime::CookedTexture> {
        let read = self.textures_read.borrow();
        let (hash, texture) = read.get(&(owner, id.to_owned()))?;
        let (bundle, _) = self.bundle_from(id, Some(owner)).ok()?;
        (bundle.output(id).ok()?.hash == *hash).then(|| texture.clone())
    }

    fn read_texture(
        &self,
        id: &str,
        owner: usize,
    ) -> Result<Option<og_bundle::runtime::CookedTexture>, String> {
        let Some((bytes, bundle)) = self.fetch_blob_from(id, Some(owner))? else {
            return Ok(None);
        };
        let mut texture = bundle
            .texture(id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        let out = bundle.output(id).map_err(|e| e.to_string())?;
        // An RGBA8 one is decoded from its bytes at every load, and a sway
        // atlas's parts are read beside its texels.
        if out.group.is_none()
            && texture.meta.codec != og_bundle::format::codec::RGBA8
            && matches!(bundle.sway(id, bytes.bytes()), Ok(None))
        {
            let ktx2 = std::mem::take(&mut texture.ktx2);
            self.textures_read
                .borrow_mut()
                .insert((owner, id.to_owned()), (out.hash, texture.clone()));
            texture.ktx2 = ktx2;
            let (_, dir) = self.bundle_from(id, Some(owner))?;
            let path = format!("{dir}/{}", out.file);
            if let Some(h) = hooks() {
                h.release_stream(&path, &[]);
            }
            self.taken.borrow_mut().insert(path, out.hash);
        }
        Ok(Some(texture))
    }
}

/// A texture prepared without waiting for a native or web worker. This
/// state belongs to presentation, never to the world's snapshot or hash.
pub(crate) fn prepare_texture(
    eng: &Engine,
    texture: &og_bundle::runtime::CookedTexture,
    formats: Option<&og_render::TextureFormats>,
) -> Fetch<og_render::TextureSource> {
    prepare_texture_with(
        &mut eng.render.borrow_mut_detached().decoded,
        texture,
        formats,
    )
}

pub(crate) fn prepare_texture_with(
    decoded: &mut Decoded,
    texture: &og_bundle::runtime::CookedTexture,
    formats: Option<&og_render::TextureFormats>,
) -> Fetch<og_render::TextureSource> {
    let start = crate::author::trace::start();
    #[cfg(not(target_arch = "wasm32"))]
    let answer = decoded.native.prepare(texture, formats);
    #[cfg(target_arch = "wasm32")]
    let answer = {
        let _ = decoded;
        match hooks() {
            Some(host) => host.texture(texture, formats),
            None => Fetch::Failed("no host is installed to decode textures".into()),
        }
    };
    crate::author::trace::preparation(&texture.id, start);
    answer
}

/// Whether `texture` is still being prepared, its work started if it had
/// none. Unlike [`prepare_texture`] it copies no prepared source.
pub(crate) fn texture_pending(
    eng: &Engine,
    texture: &og_bundle::runtime::CookedTexture,
    formats: Option<&og_render::TextureFormats>,
) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    let pending = (eng.render.borrow_mut().decoded.native).pending(texture, formats);
    #[cfg(target_arch = "wasm32")]
    let pending = {
        let _ = eng;
        hooks().is_some_and(|host| host.texture_pending(texture, formats))
    };
    pending
}

/// The prepared sources of `textures`, for a caller that puts them in
/// place and asks no more, or `Pending` with none consumed while any is
/// being prepared. Natively each is moved out of the cache, not copied (a
/// 1024² chain is megabytes a copy, on the tick that loads a cell), unless
/// its flag says another user wants it after this one; the web host
/// answers as [`prepare_texture`] does.
pub(crate) fn take_textures(
    eng: &Engine,
    textures: &[(&og_bundle::runtime::CookedTexture, bool)],
    formats: Option<&og_render::TextureFormats>,
) -> Fetch<Vec<og_render::TextureSource>> {
    let start = crate::author::trace::start();
    #[cfg(not(target_arch = "wasm32"))]
    let answer = (eng.render.borrow_mut().decoded.native).take(textures, formats);
    #[cfg(target_arch = "wasm32")]
    let answer = {
        let _ = eng;
        let Some(host) = hooks() else {
            return Fetch::Failed("no host is installed to decode textures".into());
        };
        let mut out = Vec::with_capacity(textures.len());
        let mut answer = None;
        for (t, _) in textures {
            match host.texture(t, formats) {
                Fetch::Ready(source) => out.push(source),
                Fetch::Pending => answer = answer.or(Some(Fetch::Pending)),
                Fetch::Failed(e) => {
                    answer = Some(Fetch::Failed(format!("{}: {e}", t.id)));
                    break;
                }
            }
        }
        answer.unwrap_or(Fetch::Ready(out))
    };
    if let Some((first, _)) = textures.first() {
        crate::author::trace::preparation(&first.id, start);
    }
    answer
}

/// The boot's cache fill (the web Worker, before the game starts): every
/// Basis texture of the game's bundle that no streaming group holds is
/// asked for through the host's texture hook, as a model or og.load.texture
/// asks for it later, so the first frame finds it prepared. Asking again
/// asks after the same ones. Answers the IDL's WebPreparedTextures:
/// how many there are, how many are still being prepared, and the
/// encodings they are prepared to joined by `+` in the order first met
/// (`bc7+bc5`, `astc4x4`, `etc2+eacrg11`, `rgba8`). Host-only.
pub fn prepare_textures(id: u32) -> og_api::wire::WebPreparedTextures {
    let Ok(eng) = crate::engine::engine(id) else {
        return Default::default();
    };
    let formats = texture_formats(&eng);
    let default_bundle = eng.assets.borrow().default_bundle;
    let Some(bundle_idx) = default_bundle else {
        return Default::default();
    };
    // Reuse the cached boot list across subsequent 4 ms polls so we never
    // re-read `.ogb` blobs or re-parse KTX2 headers once jobs are dispatched.
    let cached = {
        let mut a = eng.assets.borrow_mut();
        match a.prepared_boot.take() {
            Some((b, f, entries)) if b == bundle_idx && f == formats => Some(entries),
            _ => None,
        }
    };
    let mut entries = match cached {
        Some(entries) => entries,
        None => {
            let ids: Vec<String> = {
                let a = eng.assets.borrow();
                match &a.entries[bundle_idx].payload {
                    Payload::Bundle { bundle, .. } => bundle
                        .manifest()
                        .outputs()
                        .filter(|o| {
                            o.group.is_none() && o.ty == "og.Texture" && !o.id.ends_with("#mips")
                        })
                        .map(|o| o.id.clone())
                        .collect(),
                    _ => Vec::new(),
                }
            };
            let mut entries = Vec::with_capacity(ids.len());
            for id in ids {
                // One at a time, each file let go of as the transcoders
                // take it: the heap never holds them all twice.
                let a = eng.assets.borrow();
                let (t, pending) = match a.texture_from(&id, Some(bundle_idx), formats.as_ref()) {
                    Fetch::Ready(t) => {
                        let pending = texture_pending(&eng, &t, formats.as_ref());
                        (t, pending)
                    }
                    Fetch::Pending => match a.texture_facts(&id, Some(bundle_idx)) {
                        Ok(t) => (t, true),
                        Err(_) => continue,
                    },
                    Fetch::Failed(_) => continue,
                };
                if t.meta.codec == og_bundle::format::codec::RGBA8 {
                    continue;
                }
                entries.push(BootTexture {
                    id,
                    format_name: t.target_format(formats.as_ref()).name(),
                    pending,
                });
            }
            entries
        }
    };
    let mut used: Vec<&str> = Vec::new();
    let mut pending = 0u32;
    for entry in &mut entries {
        if entry.pending {
            let a = eng.assets.borrow();
            entry.pending = match a.texture_from(&entry.id, Some(bundle_idx), formats.as_ref()) {
                Fetch::Ready(t) => texture_pending(&eng, &t, formats.as_ref()),
                Fetch::Pending => true,
                Fetch::Failed(_) => false,
            };
            if entry.pending {
                pending += 1;
            }
        }
        if !used.contains(&entry.format_name) {
            used.push(entry.format_name);
        }
    }
    let total = entries.len() as u32;
    if pending > 0 {
        eng.assets.borrow_mut().prepared_boot = Some((bundle_idx, formats, entries));
    }
    og_api::wire::WebPreparedTextures {
        total,
        pending,
        formats: used.join("+"),
    }
}

pub(crate) fn forget_prepared(eng: &Engine, ids: &[String]) {
    eng.assets.borrow_mut().prepared_boot = None;
    eng.render.borrow_mut().decoded.forget_prepared(ids);
}

/// The encodings the attached renderer takes (`None` before one is attached:
/// textures then load as RGBA8).
pub(crate) fn texture_formats(eng: &Engine) -> Option<og_render::TextureFormats> {
    if eng.render.is_in_flight() {
        // Recovery and the format check precede submission. The worker
        // owns the renderer until the next check.
        return eng.render.borrow_detached().decoded.formats.clone();
    }
    eng.render
        .borrow()
        .backend
        .as_ref()
        .and_then(|b| b.texture_formats())
}

/// `og.load.texture`: a cooked texture added to the renderer once; the
/// answer is its index in the render state's textures.
pub(crate) fn load_texture(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(&i) = eng.assets.borrow().by_path.get(&format!("texture:{id}")) {
        return Ok(i);
    }
    let (group, owner) = {
        let assets = eng.assets.borrow();
        (assets.group_of(&id), assets.source(&id, None).ok())
    };
    let image = if group.is_some() {
        (
            og_render::TextureSource::Rgba(crate::world::stream::placeholder()),
            false,
            og_render::UiOrientation::UPRIGHT,
            false,
        )
    } else {
        decode_texture(eng, &id)?
    };
    let mut rs = eng.render.try_borrow_inputs().expect("render state");
    let handle = rs.register_image(id.clone(), owner, image);
    let i = rs.textures.put(None, handle);
    drop(rs);
    eng.assets
        .borrow_mut()
        .by_path
        .insert(format!("texture:{id}"), i);
    if let Some(group) = group {
        crate::world::stream::add_texture(eng, &group, &id, handle);
        return Ok(i);
    }
    link_index(eng, &id, handle);
    link_normal(eng, &id, handle);
    link_sway(eng, &id, handle);
    link_conformed(eng, &id);
    Ok(i)
}

/// A conformed texture's own palette (the cook's `<id>#palette`, written
/// where the art contract's maxColors or rampSteps cut it): its colours
/// join the renderer's conformed set, so the look's frame quantise leaves
/// this art as the cook made it and steps only what it did not conform.
fn link_conformed(eng: &Engine, id: &str) {
    let name = format!("{id}#palette");
    let colors = {
        let assets = eng.assets.borrow();
        let Ok((bytes, bundle)) = assets.blob(&name) else {
            return;
        };
        bundle.palette(&name, bytes.bytes())
    };
    if let Ok(colors) = colors {
        let mut rs = eng.render.try_borrow_inputs().expect("render state");
        if rs.pending_frame.is_some() {
            rs.decoded.colors.extend(colors);
        } else {
            rs.scene.add_conformed_colors(&colors);
        }
    }
}

/// A 2D texture's normal map: the cook's `<id>#normal` beside it (a
/// `normal` line in its import settings, og-cook's normal2d.rs), added to
/// the renderer only and named its normal, so 2D lighting shades every
/// sprite, tile and 2D rig drawn with it in relief. None without one.
fn link_normal(eng: &Engine, id: &str, texture: og_render::TextureHandle) {
    let name = format!("{id}#normal");
    let owner = {
        let assets = eng.assets.borrow();
        if assets.bundle_for(&name).is_err() {
            return;
        }
        assets.source(&name, None).ok()
    };
    let decoded = decode_texture(eng, &name);
    let mut rs = eng.render.try_borrow_inputs().expect("render state");
    match decoded {
        Ok((data, _, _, pending)) => {
            let h = rs.register_image(
                name,
                owner,
                (data, false, og_render::UiOrientation::UPRIGHT, pending),
            );
            if rs.pending_frame.is_some() {
                rs.decoded.normals.push((texture, h));
            } else {
                rs.scene.set_texture_normal(texture, Some(h));
            }
        }
        Err(e) => rs
            .notes
            .push(format!("{name}: not loaded ({e}); the texture is lit flat")),
    }
}

/// Shared texture teardown used by both `close_bundle` and deferred terrain
/// release: frees the GPU texture and any `#normal`/`#sway`/`#index` sidecars,
/// clears all `rs.decoded.*` maps, and prunes `assets.by_path["texture:{id}"]`.
pub(crate) fn remove_texture_entry(
    rs: &mut crate::present::extract::RenderState,
    assets: &mut Assets,
    handle: og_render::TextureHandle,
) {
    let mut sidecars = Vec::new();
    if let Some(normal) = rs.scene.texture_normal(handle) {
        rs.scene.set_texture_normal(handle, None);
        sidecars.push(normal);
    }
    if let Some(sway) = rs.feel.sway.remove(&handle) {
        sidecars.push(sway.texture);
    }
    if let Some(index) = rs.art.index_of.remove(&handle)
        && index != handle
    {
        sidecars.push(index);
    }
    let mut all = Vec::with_capacity(1 + sidecars.len());
    all.push(handle);
    all.extend(sidecars);
    rs.decoded.forget_textures(&all);
    for h in all {
        if let Some(id) = rs.decoded.ids.remove(&h) {
            assets.by_path.remove(&format!("texture:{id}"));
        }
        rs.decoded.bundles.remove(&h);
        rs.decoded.color_normals.remove(&h);
        rs.scene.remove_texture(h);
        // A terrain layer that sampled it draws without it, as a material
        // does.
        for t in rs.terrain.loaded.iter_mut() {
            for l in &mut t.layers {
                for slot in [&mut l.albedo, &mut l.normal] {
                    if *slot == Some(h) {
                        *slot = None;
                    }
                }
            }
        }
    }
}

/// A cooked texture decoded through the host's texture hook, and whether
/// its kind is pixel art (sampled nearest).
fn decode_texture(
    eng: &Engine,
    id: &str,
) -> Result<
    (
        og_render::TextureSource,
        bool,
        og_render::UiOrientation,
        bool,
    ),
    String,
> {
    match decode(eng, id) {
        Fetch::Ready((data, pixel, orientation)) => Ok((data, pixel, orientation, false)),
        Fetch::Pending => {
            let assets = eng.assets.borrow();
            let tex = assets.texture_facts(id, None)?;
            Ok((
                og_render::TextureSource::Rgba(crate::world::stream::placeholder()),
                tex.is_pixel_art(),
                og_render::UiOrientation::from_exif(tex.orientation),
                true,
            ))
        }
        Fetch::Failed(e) => Err(e),
    }
}

/// [`decode_texture`], with a texture the host is still transcoding
/// answered `Pending`: its source, whether it is pixel art, and the
/// orientation its source image carries (EXIF; the texels as stored).
pub(super) fn decode(
    eng: &Engine,
    id: &str,
) -> Fetch<(og_render::TextureSource, bool, og_render::UiOrientation)> {
    decode_from(eng, id, None)
}

pub(super) fn decode_from(
    eng: &Engine,
    id: &str,
    owner: Option<usize>,
) -> Fetch<(og_render::TextureSource, bool, og_render::UiOrientation)> {
    let formats = texture_formats(eng);
    let assets = eng.assets.borrow();
    let tex = match assets.texture_from(id, owner, formats.as_ref()) {
        Fetch::Ready(t) => t,
        Fetch::Pending => return Fetch::Pending,
        Fetch::Failed(e) => return Fetch::Failed(e),
    };
    let pixel = tex.is_pixel_art();
    let orientation = og_render::UiOrientation::from_exif(tex.orientation);
    match prepare_texture(eng, &tex, formats.as_ref()) {
        Fetch::Ready(d) => Fetch::Ready((d, pixel, orientation)),
        Fetch::Pending => Fetch::Pending,
        Fetch::Failed(e) => Fetch::Failed(format!("{id}: {e}")),
    }
}

struct Image {
    data: og_render::TextureSource,
    pixel: bool,
    orientation: og_render::UiOrientation,
}

impl Image {
    fn install(self, scene: &mut og_render::RenderScene) -> og_render::TextureHandle {
        let handle = scene.add_texture_source(self.data);
        scene.set_texture_orientation(handle, self.orientation);
        if self.pixel {
            scene.set_texture_filter(handle, og_render::TextureFilter::Nearest);
        }
        handle
    }
}

impl crate::present::extract::RenderState {
    pub(crate) fn register_image(
        &mut self,
        id: String,
        owner: Option<usize>,
        (data, pixel, orientation, pending): (
            og_render::TextureSource,
            bool,
            og_render::UiOrientation,
            bool,
        ),
    ) -> og_render::TextureHandle {
        let image = Image {
            data,
            pixel,
            orientation,
        };
        let h = if let Some(frame) = self.submitted_frame() {
            let h = frame.scene.upcoming_texture(self.decoded.queued.len());
            self.decoded.queued.push((h, image));
            h
        } else {
            image.install(&mut self.scene)
        };
        if pending {
            self.decoded.pending.push((h, id.clone()));
        }
        self.decoded.ids.insert(h, id);
        if let Some(b) = owner {
            self.decoded.bundles.insert(h, b);
        }
        h
    }
}

impl Decoded {
    pub(crate) fn install_queued(&mut self, scene: &mut og_render::RenderScene) {
        for (expected, image) in self.queued.drain(..) {
            assert_eq!(image.install(scene), expected);
        }
        for (h, n) in self.normals.drain(..) {
            scene.set_texture_normal(h, Some(n));
        }
        if !self.colors.is_empty() {
            scene.add_conformed_colors(&self.colors);
            self.colors.clear();
        }
    }

    pub(crate) fn queued_size(&self, h: og_render::TextureHandle) -> Option<(u32, u32)> {
        self.queued
            .iter()
            .find(|(id, _)| *id == h)
            .map(|(_, image)| image.data.size())
    }
}

/// The cooked textures in the renderer and the device encodings they
/// were last checked against. A renderer made again after a lost device
/// may take other encodings than the old one did (another adapter, a
/// browser that came back without BC): what it does not take is decoded
/// again from the bundle for it ([`retranscode`]), never uploaded as the
/// old device's encoding.
#[derive(Default)]
pub(crate) struct Decoded {
    /// Scene mutations take a joining borrow, so these slots stay reserved
    /// until the worker returns. UI layout needs their dimensions immediately.
    queued: Vec<(og_render::TextureHandle, Image)>,
    normals: Vec<(og_render::TextureHandle, og_render::TextureHandle)>,
    colors: Vec<[u8; 3]>,
    #[cfg(not(target_arch = "wasm32"))]
    native: native::Textures,
    /// Models with textures still being prepared. Only extraction reads it:
    /// entities, collision, asset handles and world hashes are unchanged.
    pub hidden_models: IdMap<u64, Option<Vec<og_render::TextureHandle>>>,
    /// Each scene texture decoded from a cooked texture, with its asset id.
    pub ids: HashMap<og_render::TextureHandle, String>,
    /// Model textures retain their bundle through device recovery and mip streaming.
    pub bundles: HashMap<og_render::TextureHandle, usize>,
    /// Colour textures a material was given as a normal map, each warned
    /// about once (`api::render`).
    pub color_normals: std::collections::HashSet<og_render::TextureHandle>,
    /// The encodings of the last check, and how many devices were lost by then.
    formats: Option<og_render::TextureFormats>,
    losses: u32,
    /// Textures the host is still transcoding for the new device, drawn
    /// as the streaming placeholder meanwhile.
    pub(super) pending: Vec<(og_render::TextureHandle, String)>,
    /// Texture arrays (by load index) let go of until the host has
    /// transcoded their layers, added again by [`resolve_texture_arrays`].
    pub(crate) arrays_pending: Vec<usize>,
}

impl Decoded {
    pub(crate) fn preparing(&self) -> bool {
        self.awaited() > 0 || !self.arrays_pending.is_empty()
    }

    /// The textures a host or worker still has to answer: each is decoded or
    /// failed in the end. (An array whose layers failed stays pending.)
    pub(crate) fn awaited(&self) -> usize {
        self.pending.len()
    }

    /// Removed textures cannot keep their former model or proxy hidden.
    pub(crate) fn forget_textures(&mut self, textures: &[og_render::TextureHandle]) {
        self.pending.retain(|(h, _)| !textures.contains(h));
        for waiting in self.hidden_models.values_mut().flatten() {
            waiting.retain(|h| !textures.contains(h));
        }
    }

    pub(crate) fn prepared_ids(&self) -> Vec<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.native.ids()
        }
        #[cfg(target_arch = "wasm32")]
        Vec::new()
    }

    pub(crate) fn forget_sources(
        &mut self,
        closed: &[og_bundle::runtime::CookedTexture],
        kept: &[og_bundle::runtime::CookedTexture],
        formats: Option<&og_render::TextureFormats>,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        self.native.forget_sources(closed, kept, formats);
        #[cfg(target_arch = "wasm32")]
        {
            let mut removed: std::collections::HashSet<(String, u64)> = closed
                .iter()
                .map(|t| (t.id.clone(), t.prepared_key(formats)))
                .collect();
            for texture in kept {
                removed.remove(&(texture.id.clone(), texture.prepared_key(formats)));
            }
            if !removed.is_empty() {
                let keys: Vec<(String, u64)> = removed.into_iter().collect();
                if let Some(h) = crate::engine::hooks() {
                    h.forget_texture_keys(&keys);
                }
            }
        }
    }

    pub(crate) fn forget_prepared(&mut self, ids: &[String]) {
        #[cfg(not(target_arch = "wasm32"))]
        self.native.forget(ids);
        #[cfg(target_arch = "wasm32")]
        if !ids.is_empty() {
            if let Some(h) = crate::engine::hooks() {
                h.forget_textures(ids);
            }
        }
    }
}

/// Before a frame, after the backend recovered from a lost device: when
/// the device's texture encodings changed since the last frame, every
/// cooked texture and texture array the renderer holds in an encoding the
/// device does not take is decoded again from the bundle through the
/// host's texture hook, for the new encodings. Both hosts prepare textures
/// in the background. An unsupported old encoding is replaced by the
/// placeholder (arrays not at all) until the replacement lands. On the web,
/// where a texture whose CPU copy was released cannot be read back at once,
/// each of those is decoded again too, whatever the new device takes.
pub(crate) fn retranscode(eng: &Engine) {
    // The next extraction polls again after recovery, before drawing. No
    // prepared image can be installed into the submitted frame meanwhile.
    if eng.render.is_in_flight() {
        return;
    }
    let formats = texture_formats(eng);
    let losses = (eng.render.borrow().backend.as_ref()).map_or(0, |b| b.device_losses());
    let takes_upload = |u: &og_render::TextureUpload| {
        formats
            .as_ref()
            .is_some_and(|f| f.supported.contains(&u.desc.format))
    };
    let takes = |s: &og_render::TextureSource| match s {
        og_render::TextureSource::Encoded(u) => takes_upload(u),
        _ => true,
    };
    let (stale, arrays) = {
        let mut rs = eng.render.borrow_mut();
        let rs = &mut *rs;
        let mut stale = std::mem::take(&mut rs.decoded.pending);
        let mut arrays = std::mem::take(&mut rs.decoded.arrays_pending);
        let web = cfg!(target_arch = "wasm32");
        if rs.decoded.formats != formats || web && rs.decoded.losses != losses {
            rs.decoded.formats = formats.clone();
            rs.decoded.losses = losses;
            let scene = &rs.scene;
            rs.decoded.ids.retain(|h, _| scene.contains_texture(*h));
            rs.decoded.bundles.retain(|h, _| scene.contains_texture(*h));
            stale.extend(
                rs.decoded
                    .ids
                    .iter()
                    .filter(|(h, _)| {
                        web && scene.texture_released(**h)
                            || scene.texture_upload(**h).is_some_and(|u| !takes_upload(u))
                    })
                    .map(|(h, id)| (*h, id.clone())),
            );
            for (i, a) in rs.texture_arrays.iter().enumerate() {
                let old = a
                    .handle
                    .and_then(|h| scene.texture_array(h))
                    .is_some_and(|d| !d.layers.iter().all(takes));
                if old {
                    arrays.push(i);
                }
            }
        }
        (stale, arrays)
    };
    let mut pending = Vec::new();
    let mut finished = Vec::new();
    for (h, id) in stale {
        let bundle = eng.render.borrow().decoded.bundles.get(&h).copied();
        let decoded = decode_from(eng, &id, bundle);
        let mut rs = eng.render.borrow_mut();
        match decoded {
            Fetch::Ready((source, ..)) => {
                for sway in rs.feel.sway.values_mut().filter(|s| s.texture == h) {
                    let (w, ht) = source.size();
                    sway.atlas = [w, ht];
                }
                crate::world::stream::replace_texture(&mut rs.scene, h, source);
                for textures in rs
                    .decoded
                    .hidden_models
                    .values_mut()
                    .filter_map(Option::as_mut)
                {
                    textures.retain(|t| *t != h);
                }
                finished.push(id);
            }
            Fetch::Pending => {
                if rs.scene.texture_released(h)
                    || rs.scene.texture_upload(h).is_some_and(|u| !takes_upload(u))
                {
                    rs.scene.set_texture(h, crate::world::stream::placeholder());
                }
                pending.push((h, id));
            }
            Fetch::Failed(e) => {
                rs.scene.set_texture(h, crate::world::stream::placeholder());
                rs.notes.push(format!(
                    "{id}: not decoded again for the new GPU device ({e}); drawn as a placeholder"
                ));
            }
        }
        // A texture streamed by its mips no longer holds its whole chain.
        drop(rs);
        crate::world::stream::mips::reset(eng, h);
    }
    let mut arrays_pending = Vec::new();
    for i in arrays {
        let Some((id, handle)) = eng
            .render
            .borrow()
            .texture_arrays
            .get(i)
            .map(|a| (a.id.clone(), a.handle))
        else {
            continue;
        };
        let Some(h) = handle else {
            // Let go of below on an earlier frame: added again once its
            // layers decode.
            if let Ok((added, _)) = add_texture_array(eng, &id) {
                eng.render.borrow_mut().texture_arrays[i].handle = Some(added);
            } else {
                arrays_pending.push(i);
            }
            continue;
        };
        let data = texture_array_data(eng, &id);
        let mut rs = eng.render.borrow_mut();
        let replaced = data.and_then(|(d, _)| rs.scene.set_texture_array(h, d));
        if replaced.is_err() {
            rs.scene.remove_texture_array(h);
            rs.texture_arrays[i].handle = None;
            arrays_pending.push(i);
        }
    }
    let mut rs = eng.render.borrow_mut();
    rs.decoded.pending = pending;
    // Grouped models have no texture handles until their upgrade; only
    // upgrade may reveal those. Here reveal models whose last pending
    // texture just arrived.
    rs.decoded
        .hidden_models
        .retain(|_, textures| textures.as_ref().is_none_or(|t| !t.is_empty()));
    rs.decoded.arrays_pending = arrays_pending;
    drop(rs);
    forget_prepared(eng, &finished);
}

/// A 2D plant's wind parts: the cook's `<id>#sway` beside the texture (a
/// `sway` line in its import settings, og-cook's sway2d.rs), added to the
/// renderer only and kept by the texture's handle, so an og.Sprite with a
/// `sway` draws it as its parts in the wind. None without one.
fn link_sway(eng: &Engine, id: &str, texture: og_render::TextureHandle) {
    let name = og_bundle::runtime::sway_id(id);
    let (parts, owner) = {
        let assets = eng.assets.borrow();
        let Ok((bytes, bundle)) = assets.blob(&name) else {
            return;
        };
        let owner = assets.source(&name, None).ok();
        (
            bundle.sway(&name, bytes.bytes()).map_err(|e| e.to_string()),
            owner,
        )
    };
    let decoded = decode_texture(eng, &name);
    let mut rs = eng.render.try_borrow_inputs().expect("render state");
    match (parts, decoded) {
        (Ok(Some(parts)), Ok((data, pixel, _, pending))) => {
            let (w, h) = data.size();
            let added = rs.register_image(
                name,
                owner,
                (data, pixel, og_render::UiOrientation::UPRIGHT, pending),
            );
            rs.feel.sway.insert(
                texture,
                crate::present::feel::SwayTexture {
                    texture: added,
                    atlas: [w, h],
                    parts,
                    pixel,
                },
            );
        }
        (Ok(None), _) => rs.notes.push(format!(
            "{name}: holds no wind parts; the texture stands still"
        )),
        (Err(e), _) | (_, Err(e)) => rs.notes.push(format!(
            "{name}: not loaded ({e}); the texture stands still"
        )),
    }
}

/// A palette swap's index texture
/// (`crate::present::art::ArtState::index_of`): `texture` itself when its id is an
/// index texture (`<id>#index`), else the cook's `<id>#index` beside it,
/// added to the renderer only (never a Texture handle of the game's, so
/// the handles a game holds are the same with and without the contract).
fn link_index(eng: &Engine, id: &str, texture: og_render::TextureHandle) {
    let index = if id.ends_with("#index") {
        Some(texture)
    } else {
        let name = format!("{id}#index");
        let (known, owner) = {
            let assets = eng.assets.borrow();
            (
                assets.bundle_for(&name).is_ok(),
                assets.source(&name, None).ok(),
            )
        };
        match known.then(|| decode_texture(eng, &name)) {
            Some(Ok((data, pixel, _, pending))) => {
                let mut rs = eng.render.try_borrow_inputs().expect("render state");
                Some(rs.register_image(
                    name,
                    owner,
                    (data, pixel, og_render::UiOrientation::UPRIGHT, pending),
                ))
            }
            _ => None,
        }
    };
    if let Some(index) = index {
        eng.render
            .borrow_mut_detached()
            .art
            .index_of
            .insert(texture, index);
    }
}

/// Reads and decodes a cooked texture array's layers through the host's
/// texture hook, and adds them to the renderer as one array (sampled
/// nearest when its kind is pixel art).
fn add_texture_array(
    eng: &Engine,
    id: &str,
) -> Result<(og_render::TextureArrayHandle, og_render::TextureArrayInfo), String> {
    let (data, pixel) = texture_array_data(eng, id)?;
    let info = data.info().map_err(|e| format!("{id}: {e}"))?;
    let mut rs = eng.render.borrow_mut();
    let added = rs
        .scene
        .add_texture_array(data)
        .map_err(|e| format!("{id}: {e}"))?;
    if pixel {
        rs.scene
            .set_texture_array_filter(added, og_render::TextureFilter::Nearest);
    }
    Ok((added, info))
}

/// A cooked texture array's layers, decoded through the host's texture
/// hook into the encodings the device takes, and whether its kind is pixel
/// art (sampled nearest).
pub(crate) fn texture_array_data(
    eng: &Engine,
    id: &str,
) -> Result<(og_render::TextureArrayData, bool), String> {
    let formats = texture_formats(eng);
    let (array, layers, pixel) = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(id)?;
        let array = bundle
            .texture_array(id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        let mut layers = Vec::with_capacity(array.layers.len());
        let mut pixel = false;
        for l in &array.layers {
            let tex = match assets.texture_from(l, None, formats.as_ref()) {
                Fetch::Ready(t) => t,
                Fetch::Pending => return Err(format!("{l}: the layer is still being fetched")),
                Fetch::Failed(e) => return Err(e),
            };
            pixel = tex.is_pixel_art();
            // Natively a layer is transcoded here, at once.
            #[cfg(not(target_arch = "wasm32"))]
            layers.push(
                tex.to_texture_source(formats.as_ref())
                    .map_err(|e| format!("{l}: {e}"))?,
            );
            #[cfg(target_arch = "wasm32")]
            match hooks().map(|h| h.texture(&tex, formats.as_ref())) {
                Some(Fetch::Ready(d)) => layers.push(d),
                Some(Fetch::Pending) => {
                    return Err(format!("{l}: the layer is still being transcoded"));
                }
                Some(Fetch::Failed(e)) => return Err(format!("{l}: {e}")),
                None => return Err("no host is installed to decode textures".into()),
            }
        }
        (array, layers, pixel)
    };
    if layers.len() != array.meta.layers as usize {
        return Err(format!(
            "{id}: {} layers, its meta says {}",
            layers.len(),
            array.meta.layers
        ));
    }
    Ok((og_render::TextureArrayData { layers }, pixel))
}

/// `og.load.textureArray`: a cooked `type texture-array`, its layers
/// decoded through the host's texture hook (each an `og.Texture` the web
/// Worker transcoded with the bundle) and uploaded as one 2D-array
/// texture. Loading a path again answers the same array. One in a
/// streaming group's pack loads once its group is resident; when the
/// group unloads the renderer lets the array go (`crate::world::stream`) and the
/// handle draws nothing until the group is resident again.
pub(crate) fn load_texture_array(
    eng: &Engine,
    path: &str,
) -> Result<crate::host::wire::TextureArrayInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(v) = eng.assets.borrow().texture_arrays.get(&id) {
        return Ok(v.clone());
    }
    load_new_texture_array(eng, &id)
}

/// [`load_texture_array`]'s load index (what a TextureArray handle and
/// RenderState::texture_arrays index): for the engine's own loads of an
/// array (a flipbook's, an emitter's).
pub(crate) fn load_texture_array_index(eng: &Engine, path: &str) -> Result<usize, String> {
    let v = load_texture_array(eng, path)?;
    index_of(v.array as f64).ok_or_else(|| format!("{path}: no texture array handle"))
}

fn load_new_texture_array(
    eng: &Engine,
    id: &str,
) -> Result<crate::host::wire::TextureArrayInfo, String> {
    let id = id.to_string();
    let owner = eng.assets.borrow().source(&id, None).ok();
    let (added, info) = add_texture_array(eng, &id)?;
    let index = {
        let mut rs = eng.render.borrow_mut();
        rs.texture_arrays.push(LoadedArray {
            id: id.clone(),
            bundle: owner,
            handle: Some(added),
            layers: info.layers,
            size: (info.width, info.height),
        });
        rs.texture_arrays.len() - 1
    };
    let value = crate::host::wire::TextureArrayInfo {
        array: handle(index),
        width: info.width,
        height: info.height,
        layers: info.layers,
        levels: info.levels,
        format: info.format.name().into(),
        bytes: info.bytes as f64,
    };
    eng.assets
        .borrow_mut()
        .texture_arrays
        .insert(id, value.clone());
    Ok(value)
}

/// At a tick boundary: adds again the texture arrays whose streaming group
/// is resident again after an unload released them.
pub(crate) fn resolve_texture_arrays(eng: &Engine) {
    let pending: Vec<(usize, String)> = eng
        .render
        .borrow_detached()
        .texture_arrays
        .iter()
        .enumerate()
        .filter(|(_, a)| a.handle.is_none() && !a.id.is_empty())
        .map(|(i, a)| (i, a.id.clone()))
        .collect();
    for (i, id) in pending {
        if let Ok((h, _)) = add_texture_array(eng, &id) {
            eng.render.borrow_mut().texture_arrays[i].handle = Some(h);
        }
    }
}
