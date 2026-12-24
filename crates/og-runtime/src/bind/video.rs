//! Footage (IDL `video`): `og.load.video` uploads a
//! cooked video's frames and makes the Texture that shows one of them
//! (og-render's `FrameTexture`), and loads its sound; the `og.video` system
//! (after the game's systems, before og.audio) plays every og.VideoPlayer by
//! the tick, gives each player a texture of its own (the video's first, then
//! a view of the same frames per further player: [`assign`]) and keeps the
//! entity's og.AudioSource in step; extraction shows each player's frame in
//! its texture.
//!
//! A streamed video (`stream true`) has a stream texture per player
//! (og-render's `add_stream_texture`) instead of a clip's frames.
//! `og.load.video` fetches none of it: extraction reads a stream's index
//! (`<id>#stream`) once a player wants its frames, and its chunks
//! (`<id>#stream.<n>`, each from a key frame on) land through the streaming
//! queue (crate::world::stream's `fetch`), each ahead of the players that
//! need it ([`wanted_chunks`], og-video's `chunks_wanted`) and let go once
//! none does. Extraction asks each player's decoder for the frame the
//! player is at: natively a rav1d thread per player that decodes ahead; on
//! the web the host's decoder (WebCodecs or rav1d's own wasm module),
//! handed each chunk as it lands. A display or scripted frame never waits
//! for either: a frame not decoded yet keeps the one shown. A frame that
//! settles (`crate::present::barrier`: a recorded frame, a probe capture)
//! natively reads a chunk that has not landed at once and waits for the
//! decoder, so every capture shows its tick's frame; the web cannot wait.
//! What a decoder has ready is never read by the simulation: a
//! player with `wait` that is behind holds the engine's clock instead
//! (crate::present::extract's `video_stalled`), so the world ticks later.
//!
//! Playback is world state only: a player's time, frame and finished flag
//! are its component's fields, and a seek is read from them (a time outside
//! the frame last written), so a restored snapshot plays on exactly as the
//! world that took it did.

use crate::engine::{Engine, engine};
use crate::host::codec::Layout;
use crate::host::wire::{VideoBuffering, VideoCapabilities, VideoInfo, VideoQuality, record};
use crate::present::extract::RenderState;
use crate::world::assets;
use og_core::IdMap;
use og_ecs::{Entity, QueryDesc, SchemaId, SystemContext, SystemDesc, World};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

mod load;
mod tick;
pub(crate) use load::refresh;
use load::{load_video, switch_stream};
pub(crate) use tick::install;

/// The system's name.
pub(crate) const VIDEO_SYSTEM: &str = "og.video";
pub(crate) const PLAYER: &str = "og.VideoPlayer";
const AUDIO: &str = "og.AudioSource";
/// A request to change a player at the tick boundary (IDL og.MediaIntent).
pub(crate) const MEDIA_INTENT: &str = "og.MediaIntent";
/// Consecutive chunk fetch failures before a stream marks itself failed and
/// unblocks `video_stalled`.
const MAX_CHUNK_FAILURES: u32 = 3;
/// Idle frames before a stream view parks its GPU storage and closes its decoder.
const IDLE_PARK_FRAMES: u32 = 2;

/// What the system needs of a loaded video.
#[derive(Clone, Debug)]
struct Clip {
    fps: u32,
    frames: u32,
    seconds: f64,
    sound: u64,
    /// Localized audio tracks (`(BCP-47 tag, sound handle)`).
    locale_sounds: Vec<(String, u64)>,
}

type Clips = Arc<Mutex<IdMap<u64, Clip>>>;

/// og.video on one engine: its loaded videos, by Video handle (kept across
/// a reload), plus presentation-only ABR quality and buffering progress.
pub(crate) struct ModuleState {
    clips: Clips,
    quality: Mutex<VideoQuality>,
    buffer_progress: Mutex<f32>,
}

impl Default for ModuleState {
    fn default() -> Self {
        Self {
            clips: Clips::default(),
            quality: Mutex::new(VideoQuality::Auto),
            buffer_progress: Mutex::new(1.0),
        }
    }
}

fn clips(eng: &crate::engine::Engine) -> Clips {
    eng.modules.video.clips.clone()
}

/// A loaded video in the render state (by Video handle index).
pub(crate) struct LoadedVideo {
    pub id: String,
    /// Cooked manifest output hash of `id` (for hot reload).
    pub hash: u64,
    /// Its textures, each with its Texture handle: the first is
    /// VideoInfo.texture, the others made as further players claimed one.
    /// A texture is never dropped (a snapshot may name it).
    pub views: Vec<(u64, Frames)>,
    pub info: VideoInfo,
    /// A stream's units and where they are read from; `None` for a clip.
    pub stream: Option<StreamSource>,
}

/// What shows one player's frame.
pub(crate) enum Frames {
    /// A view of a clip's cooked frames.
    Clip(og_render::FrameTexture),
    /// A stream texture written as its decoder answers.
    Stream(StreamView),
}

/// One player's stream texture and decoder.
pub(crate) struct StreamView {
    texture: og_render::TextureHandle,
    /// Whether full-resolution GPU storage is currently allocated (false:
    /// parked as a 1x1 placeholder so idle streams take 4 bytes of VRAM).
    active: bool,
    /// Consecutive frames no player wanted this view.
    idle_frames: u32,
    /// Natively its rav1d thread, started once the units are read.
    #[cfg(not(target_arch = "wasm32"))]
    player: Option<og_video::stream::Player>,
    /// The frame the texture shows.
    shown: Option<u32>,
    /// The frame being extracted settles: natively its decoder is waited
    /// for ([`settle`]).
    settle: bool,
}

impl StreamView {
    fn new(scene: &mut og_render::RenderScene, s: &StreamSource) -> StreamView {
        StreamView {
            texture: scene.add_stream_texture_parked(s.nearest, s.alpha),
            active: false,
            idle_frames: 0,
            #[cfg(not(target_arch = "wasm32"))]
            player: None,
            shown: None,
            settle: false,
        }
    }

    /// Releases GPU storage (back to 1x1 placeholder) and closes the decoder
    /// while preserving `self.texture` handle validity for snapshots.
    fn park(&mut self, scene: &mut og_render::RenderScene, _s: &StreamSource) {
        if self.active {
            scene.park_stream_texture(self.texture);
            self.active = false;
        }
        self.shown = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.player = None;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(h) = crate::engine::hooks() {
            h.video_close(scene_key(self));
        }
    }
}

/// A stream: its index, read from its cooked file once a player wants its
/// frames, and its chunks, which land and go as players need them.
pub(crate) struct StreamSource {
    /// Base cooked video asset id (e.g. `base/videos/intro`).
    base_id: String,
    /// Full source resolution (width, height) for quality selection.
    base_size: (u32, u32),
    /// The index's cooked file (`<root>/cooked/...`) and its stamp.
    path: String,
    stamp: u64,
    id: String,
    width: u32,
    height: u32,
    nearest: bool,
    /// `alpha true`: each unit is packed alpha, twice `height` tall (the
    /// colour above, the matte below), folded into the frame's alpha.
    alpha: bool,
    fps: u32,
    /// Active quality tier currently selected for this stream.
    active_quality: VideoQuality,
    /// Each chunk's cooked file and stamp (`<stream id>.<n>`).
    chunks: Vec<(String, u64)>,
    /// Consecutive fetch/decode failures per chunk index.
    chunk_failures: BTreeMap<u32, u32>,
    /// The index while its rows are needed: natively to split each chunk
    /// into its units; on the web until it is handed to the host.
    index: Option<og_bundle::runtime::CookedVideoStream>,
    /// The stream's shape and its chunks here: natively their units, read
    /// by the players' decode threads; on the web a chunk handed to the
    /// host is marked with no units (the host holds them).
    units: Option<Arc<og_video::stream::Units>>,
    /// An H.264 or HEVC rendition's codec (`hevc`, `h264`) read in place
    /// of the AV1 where the web's WebCodecs decodes no AV1; `None`: AV1.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    rendition: Option<og_video::mp4::Codec>,
    /// The units' codec configuration (`config`), read with the index.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    config: Vec<u8>,
    /// Its Video handle: the host's key for it on the web.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    key: u64,
    /// On the web: whether the index went to the host's decoder.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    handed: bool,
    /// On the web: chunks that landed before the index was handed over.
    #[cfg(target_arch = "wasm32")]
    inbox: Vec<(u32, Vec<u8>)>,
    /// Why it cannot play (a failed read, a decoder error), once.
    pub error: Option<String>,
}

impl StreamSource {
    /// Reads the index when the host has it (`false` while fetched).
    fn poll(&mut self) -> bool {
        if self.units.is_some() {
            return true;
        }
        if self.error.is_some() {
            return false;
        }
        let read = match crate::engine::hooks() {
            Some(h) => h.read_asset(&self.path),
            None => {
                crate::world::assets::Fetch::Failed("no host is installed to read assets".into())
            }
        };
        match read {
            crate::world::assets::Fetch::Pending => false,
            crate::world::assets::Fetch::Failed(e) => {
                self.error = Some(format!("{}: {e}", self.path));
                false
            }
            crate::world::assets::Fetch::Ready(bytes) => {
                // Read once: a host that kept the fetched file lets it go.
                if let Some(h) = crate::engine::hooks() {
                    h.release_stream(&self.path, &[]);
                }
                match og_bundle::runtime::video_stream_of(&bytes, &self.path, self.stamp, &self.id)
                {
                    Ok(c) if c.meta.chunks as usize == self.chunks.len() => {
                        let keys = c.units.iter().map(|u| u.key != 0).collect();
                        self.units = Some(Arc::new(og_video::stream::Units::new(
                            keys,
                            c.meta.chunk_frames,
                        )));
                        self.config = c.config.clone();
                        self.index = Some(c);
                        true
                    }
                    Ok(c) => {
                        self.error = Some(format!(
                            "{}: its index names {} chunks, the bundle {} (cook again)",
                            self.path,
                            c.meta.chunks,
                            self.chunks.len()
                        ));
                        false
                    }
                    Err(e) => {
                        self.error = Some(e.to_string());
                        false
                    }
                }
            }
        }
    }

    /// Chunk `n` landed (its file's bytes): natively its units go to the
    /// players' decode threads; on the web to the host's decoder, once it
    /// has the index.
    fn land(&mut self, n: u32, bytes: &[u8]) -> Result<(), String> {
        let (file, stamp) = self
            .chunks
            .get(n as usize)
            .cloned()
            .ok_or_else(|| format!("{}: no chunk {n}", self.id))?;
        let chunk =
            og_bundle::runtime::video_chunk_of(bytes, &file, stamp).map_err(|e| e.to_string())?;
        if chunk.chunk != n {
            return Err(format!("{file} holds chunk {}, not {n}", chunk.chunk));
        }
        let Some(units) = self.units.clone() else {
            return Err(format!("{}: chunk {n} landed before its index", self.id));
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let index = self.index.as_ref().ok_or("the index was let go")?;
            let split = index.split(&chunk)?;
            units.put(n, split.into_iter().map(|(_, d)| d.to_vec()).collect());
        }
        #[cfg(target_arch = "wasm32")]
        {
            if self.handed {
                if let Some(h) = crate::engine::hooks() {
                    h.video_chunk(self.key, n, Some(&chunk.data));
                }
                units.put(n, Vec::new());
            } else {
                self.inbox.retain(|(k, _)| *k != n);
                self.inbox.push((n, chunk.data));
            }
        }
        Ok(())
    }

    /// Chunk `n` is let go: no player needs it now.
    fn release(&mut self, n: u32) {
        let Some(units) = &self.units else { return };
        #[cfg(target_arch = "wasm32")]
        {
            self.inbox.retain(|(k, _)| *k != n);
            if self.handed
                && units.resident(n)
                && let Some(h) = crate::engine::hooks()
            {
                h.video_chunk(self.key, n, None);
            }
        }
        units.drop_chunk(n);
    }

    /// Whether chunk `n` is here (or, on the web, waits to be handed over).
    fn has(&self, n: u32) -> bool {
        #[cfg(target_arch = "wasm32")]
        if self.inbox.iter().any(|(k, _)| *k == n) {
            return true;
        }
        self.units.as_ref().is_some_and(|u| u.resident(n))
    }
}

/// What a player of a loaded video asks of its stream: the frame it is at,
/// whether it plays (and how fast), loops and holds the clock.
#[derive(Clone, Copy, Debug)]
struct Want {
    frame: u32,
    playing: bool,
    speed: f32,
    looped: bool,
    wait: bool,
}

/// Every player's wants of the loaded videos, by video index and texture,
/// from the world (presentation: read after the ticks, never written).
fn wants(world: &World, layout: &Layout) -> BTreeMap<(usize, u64), Want> {
    let mut out = BTreeMap::new();
    let Ok(id) = world.id_by_name(PLAYER) else {
        return out;
    };
    let q = QueryDesc {
        read: vec![PLAYER.into()],
        ..QueryDesc::default()
    };
    let Ok(all) = world.query(&q) else {
        return out;
    };
    for a in all {
        for e in a.entities() {
            let Ok(b) = world.get_bytes(*e, id) else {
                continue;
            };
            let Ok(p) = layout.read::<record::VideoPlayer>(&b) else {
                continue;
            };
            if let Some(i) = assets::index_of(p.video as f64) {
                out.entry((i, p.texture)).or_insert(Want {
                    frame: p.frame,
                    playing: p.playing && !p.finished,
                    speed: p.speed,
                    looped: p.r#loop,
                    wait: p.wait,
                });
            }
        }
    }
    out
}

/// The streams' chunks the players want and have not got, the soonest
/// needed first (the streaming queue reads them), after letting go of every
/// chunk no player wants. Nothing without a renderer: nothing decodes there.
pub(crate) fn wanted_chunks(eng: &Engine) -> Vec<crate::world::stream::VideoChunkWant> {
    let Ok(world) = eng.world_ref() else {
        return Vec::new();
    };
    // The streaming queue only touches CPU-side players and compressed
    // chunks. It checks that a backend exists without calling into it.
    let mut rs = eng.render.borrow_mut_detached();
    if rs.videos.iter().all(|v| v.stream.is_none()) || rs.backend.is_none() {
        return Vec::new();
    }
    let Some(layout) = rs.video_player.clone() else {
        return Vec::new();
    };
    let wants = wants(&world, &layout);
    // og.flow's cut targets: each one's first chunk, needed at the cut.
    let mut ahead: BTreeMap<usize, Vec<(f32, f64)>> = BTreeMap::new();
    for a in crate::bind::flow::prefetch(eng) {
        if let Some(i) = assets::index_of(a.video as f64) {
            ahead.entry(i).or_default().push((a.from, a.seconds));
        }
    }
    let mut out = Vec::new();
    let mut active_wanted: u32 = 0;
    let mut active_ready: u32 = 0;
    for (i, video) in rs.videos.iter_mut().enumerate() {
        let Some(source) = video.stream.as_mut() else {
            continue;
        };
        // A cut target no deck plays yet: its index first (a player reads
        // its own in `extract`).
        if ahead.contains_key(&i) {
            source.poll();
        }
        let Some(units) = source.units.clone() else {
            if wants.range((i, 0)..=(i, u64::MAX)).next().is_some() {
                active_wanted += 1;
            }
            continue;
        };
        let mut need: BTreeMap<u32, f64> = BTreeMap::new();
        let mut active_need: BTreeSet<u32> = BTreeSet::new();
        for w in wants.range((i, 0)..=(i, u64::MAX)).map(|(_, w)| w) {
            for (n, seconds) in og_video::stream::chunks_wanted(
                &units, source.fps, w.frame, w.playing, w.speed, w.looped,
            ) {
                active_need.insert(n);
                let s = need.entry(n).or_insert(seconds);
                *s = s.min(seconds);
            }
        }
        for n in &active_need {
            active_wanted += 1;
            if source.has(*n) {
                active_ready += 1;
            }
        }
        for &(from, seconds) in ahead.get(&i).into_iter().flatten() {
            let frame = (f64::from(from.max(0.0)) * f64::from(source.fps)).floor() as u32;
            let n = units.chunk_of(frame.min(units.len().saturating_sub(1)));
            let s = need.entry(n).or_insert(seconds);
            *s = s.min(seconds);
        }
        for n in 0..units.chunks() {
            if !need.contains_key(&n) && source.has(n) {
                source.release(n);
            }
        }
        for (n, seconds) in need {
            if source.has(n) || source.error.is_some() {
                continue;
            }
            out.push(crate::world::stream::VideoChunkWant {
                path: source.chunks[n as usize].0.clone(),
                video: i,
                stream: og_bundle::runtime::video_chunk_id(&source.id, n),
                n,
                seconds,
            });
        }
    }
    let progress = if active_wanted == 0 {
        1.0
    } else {
        (active_ready as f32 / active_wanted as f32).clamp(0.0, 1.0)
    };
    *eng.modules
        .video
        .buffer_progress
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = progress;
    out
}

/// `dump_stream`'s `videos`: each streamed video, the stream file this host
/// plays (the AV1 or one rendition), its codec, whether its index is read,
/// its chunks and those here now, and why it cannot play.
pub(crate) fn stream_json(eng: &Engine) -> Value {
    let Ok(rs) = eng.render.try_borrow() else {
        return json!([]);
    };
    json!(
        rs.videos
            .iter()
            .filter_map(|v| {
                let s = v.stream.as_ref()?;
                let resident: Vec<u32> = (0..s.chunks.len() as u32).filter(|n| s.has(*n)).collect();
                Some(json!({
                    "video": v.id,
                    "file": s.path,
                    "codec": v.info.codec,
                    "quality": s.active_quality.as_str(),
                    "index": s.units.is_some(),
                    "chunks": s.chunks.len(),
                    "resident": resident,
                    "error": s.error,
                }))
            })
            .collect::<Vec<_>>()
    )
}

/// A chunk the streaming queue read for video `video` (by index).
pub(crate) fn deliver_chunk(eng: &Engine, video: usize, n: u32, bytes: Result<Vec<u8>, String>) {
    let mut rs = eng.render.borrow_mut();
    let Some(source) = rs.videos.get_mut(video).and_then(|v| v.stream.as_mut()) else {
        return;
    };
    // A failed read retries up to MAX_CHUNK_FAILURES times, then marks the
    // stream broken so players with `wait` unblock instead of hanging forever.
    match bytes.and_then(|b| source.land(n, &b)) {
        Ok(()) => {
            source.chunk_failures.remove(&n);
            #[cfg(not(target_arch = "wasm32"))]
            wake(&rs.videos[video]);
        }
        Err(e) => {
            let count = source.chunk_failures.entry(n).or_default();
            *count += 1;
            if *count >= MAX_CHUNK_FAILURES && source.error.is_none() {
                source.error = Some(e.clone());
            }
            drop(rs);
            let mut st = eng.state.borrow_mut();
            if st.ui_warned.insert(e.clone()) {
                st.log
                    .push(json!({ "tick": 0, "warning": true, "text": e }));
            }
        }
    }
}

/// Natively: a chunk landed, so each player's decode thread waiting for it
/// goes on.
#[cfg(not(target_arch = "wasm32"))]
fn wake(video: &LoadedVideo) {
    for (_, view) in &video.views {
        if let Frames::Stream(StreamView {
            player: Some(p), ..
        }) = view
        {
            p.wake();
        }
    }
}

/// Each player's texture (in `players`' order; 0 for one without a loaded
/// video): the one its `texture` field names when that is a view of its
/// video no earlier player kept, else the first view nobody keeps, else a
/// new view of the video's frames. Kept textures go first, so a player that
/// has one never loses it to a newcomer earlier in the query.
fn assign<'a>(
    engine_id: u32,
    players: impl Iterator<Item = &'a record::VideoPlayer> + Clone,
) -> Result<Vec<u64>, String> {
    let eng = crate::engine::engine(engine_id)?;
    let mut rs = eng
        .render
        .try_borrow_mut()
        .map_err(|_| "og.video: the render state is busy".to_string())?;
    let video = |p: &record::VideoPlayer| assets::index_of(p.video as f64);
    let mut out = vec![0u64; players.clone().count()];
    let mut taken: std::collections::BTreeSet<u64> = Default::default();
    // Kept: a view of its own video, the first player to name it.
    for (k, p) in players.clone().enumerate() {
        let (Some(i), t) = (video(p), p.texture) else {
            continue;
        };
        let is_view = rs
            .videos
            .get(i)
            .is_some_and(|lv| lv.views.iter().any(|(h, _)| *h == t));
        if is_view && taken.insert(t) {
            out[k] = t;
        }
    }
    // The others: a free view, or a new one.
    for (k, p) in players.enumerate() {
        if out[k] != 0 {
            continue;
        }
        let Some(i) = video(p) else {
            continue;
        };
        let Some(lv) = rs.videos.get(i) else {
            continue;
        };
        if let Some(&(h, _)) = lv.views.iter().find(|(h, _)| !taken.contains(h)) {
            taken.insert(h);
            out[k] = h;
            continue;
        }
        let RenderState {
            videos,
            scene,
            textures,
            ..
        } = &mut *rs;
        let v = &mut videos[i];
        let view = match (&v.views[0].1, &v.stream) {
            (Frames::Clip(f), _) => Frames::Clip(f.view(scene)),
            (Frames::Stream(_), Some(s)) => Frames::Stream(StreamView::new(scene, s)),
            (Frames::Stream(_), None) => unreachable!("a stream's views have its source"),
        };
        let shown = match &view {
            Frames::Clip(f) => f.texture(),
            Frames::Stream(sv) => sv.texture,
        };
        let h = assets::handle(textures.put(None, shown));
        v.views.push((h, view));
        taken.insert(h);
        out[k] = h;
    }
    Ok(out)
}

/// Presentation-only frame cadence quantization for `ArtMotion.stepFps`:
/// holds each displayed video frame on the look's stepped cadence (e.g.
/// animating on twos/threes) without perturbing simulation `VideoPlayer.frame`,
/// audio sync, or stream prefetching.
fn quantize_display_frame(frame: u32, video_fps: u32, step_fps: f32) -> u32 {
    if !step_fps.is_finite() || step_fps <= 0.0 || video_fps == 0 || step_fps >= video_fps as f32 {
        return frame;
    }
    let bucket = ((f64::from(frame) * f64::from(step_fps)) / f64::from(video_fps) + 1e-6).floor();
    (((bucket * f64::from(video_fps)) / f64::from(step_fps)).ceil() as u32).min(frame)
}

/// Before a frame that settles is extracted (`crate::present::barrier`):
/// each stream view waits for its frame natively.
pub(crate) fn settle(rs: &mut RenderState) {
    for video in &mut rs.videos {
        for (_, view) in &mut video.views {
            if let Frames::Stream(sv) = view {
                sv.settle = true;
            }
        }
    }
}

/// Extraction: each player's texture shows its frame. A player with
/// `wait` whose frame is not shown yet holds the clock (`video_stalled`).
/// Idle stream views park their GPU texture and close their decoder after
/// `IDLE_PARK_FRAMES` frames so long-form interactive films keep bounded VRAM.
pub(crate) fn extract(world: &World, rs: &mut RenderState) {
    rs.video_stalled = false;
    if rs.videos.is_empty() {
        return;
    }
    let Some(layout) = rs.video_player.as_ref() else {
        return;
    };
    let step_fps = rs.art.frame.step_fps;
    let want = wants(world, layout);
    let wanted_keys: BTreeSet<(usize, u64)> = want.keys().copied().collect();
    let mut stalled = false;
    let RenderState { videos, scene, .. } = rs;
    for ((i, t), w) in want {
        let Some(video) = videos.get_mut(i) else {
            continue;
        };
        let display_frame = quantize_display_frame(w.frame, video.info.fps, step_fps);
        let ready = video.stream.as_mut().is_some_and(StreamSource::poll);
        let Some((_, view)) = video.views.iter_mut().find(|(h, _)| *h == t) else {
            continue;
        };
        let shown = match view {
            Frames::Clip(f) => {
                f.show(scene, display_frame as usize);
                true
            }
            Frames::Stream(sv) => {
                sv.idle_frames = 0;
                let settle = std::mem::take(&mut sv.settle);
                if !sv.active
                    && let Some(source) = video.stream.as_ref()
                {
                    scene.activate_stream_texture(
                        sv.texture,
                        source.width,
                        source.height,
                        source.nearest,
                        source.alpha,
                    );
                    sv.active = true;
                }
                if ready {
                    match video.stream.as_mut() {
                        Some(source) => {
                            show_stream(scene, source, sv, display_frame, w.looped, settle)
                        }
                        None => true,
                    }
                } else {
                    false
                }
            }
        };
        // A stream that cannot play (a failed read, no decoder) never holds it.
        let broken = video.stream.as_ref().is_some_and(|s| s.error.is_some());
        stalled |= w.wait && w.playing && w.speed > 0.0 && !shown && !broken;
    }
    for (i, video) in videos.iter_mut().enumerate() {
        // A view no player wanted this frame does not settle a later one.
        for (_, view) in &mut video.views {
            if let Frames::Stream(sv) = view {
                sv.settle = false;
            }
        }
        let Some(source) = video.stream.as_ref() else {
            continue;
        };
        for (h, view) in &mut video.views {
            if wanted_keys.contains(&(i, *h)) {
                continue;
            }
            if let Frames::Stream(sv) = view {
                #[cfg(not(target_arch = "wasm32"))]
                let open = sv.active || sv.player.is_some();
                #[cfg(target_arch = "wasm32")]
                let open = sv.active;
                if open {
                    sv.idle_frames = sv.idle_frames.saturating_add(1);
                    if sv.idle_frames > IDLE_PARK_FRAMES {
                        sv.park(scene, source);
                    }
                }
            }
        }
    }
    rs.video_stalled = stalled;
}

/// A stream player's frame into its texture once decoded: natively its
/// rav1d thread, started on first use. A frame that settles reads its
/// chunk at once when it has not landed and waits for the decoder (a
/// capture shows its tick's frame); any other leaves the chunk to the
/// streaming queue and keeps the frame shown until the decoder has the
/// new one. Whether the texture shows `frame` now.
#[cfg(not(target_arch = "wasm32"))]
fn show_stream(
    scene: &mut og_render::RenderScene,
    source: &mut StreamSource,
    sv: &mut StreamView,
    frame: u32,
    looped: bool,
    settle: bool,
) -> bool {
    let Some(units) = source.units.clone() else {
        return false;
    };
    let frame = frame.min(units.len().saturating_sub(1));
    let n = units.chunk_of(frame);
    if !units.resident(n) && settle {
        let (file, _) = source.chunks[n as usize].clone();
        let read = crate::engine::hooks().map(|h| h.read_asset(&file));
        let landed = match read {
            Some(crate::world::assets::Fetch::Ready(bytes)) => source.land(n, &bytes),
            Some(crate::world::assets::Fetch::Failed(e)) => Err(format!("{file}: {e}")),
            Some(crate::world::assets::Fetch::Pending) | None => {
                Err(format!("{file}: this host cannot read it now"))
            }
        };
        if let Err(e) = landed {
            source.error = Some(e);
            return false;
        }
        if let Some(p) = &sv.player {
            p.wake();
        }
    }
    if sv.player.is_none() {
        match og_video::stream::Player::new(units, DECODE_THREADS, source.alpha) {
            Ok(p) => sv.player = Some(p),
            Err(e) => {
                source.error = Some(e);
                return false;
            }
        }
    }
    let Some(player) = &sv.player else {
        return false;
    };
    player.want(frame, looped);
    if sv.shown == Some(frame) {
        return true;
    }
    match player.take(frame, settle) {
        Ok(Some(p)) => {
            let planes = og_render::StreamPlanes {
                width: p.width,
                height: p.height,
                bt601: p.matrix == og_video::yuv::Matrix::Bt601,
                packed_alpha: p.packed_alpha,
                bytes: p,
            };
            if scene.write_stream_planes(sv.texture, planes) {
                sv.shown = Some(frame);
            }
        }
        Ok(None) => {}
        Err(e) => source.error = Some(format!("{}: {e}", source.id)),
    }
    sv.shown == Some(frame)
}

/// On the web the host decodes (WebCodecs, or rav1d's own wasm module in
/// a Worker of its own): the index is handed over once, then each chunk as
/// it lands, then each frame asks for the player's frame, never waited
/// on; a frame not decoded yet keeps the one shown. Whether the texture
/// shows `frame` now.
#[cfg(target_arch = "wasm32")]
fn show_stream(
    scene: &mut og_render::RenderScene,
    source: &mut StreamSource,
    sv: &mut StreamView,
    frame: u32,
    looped: bool,
    _settle: bool,
) -> bool {
    let Some(hooks) = crate::engine::hooks() else {
        return false;
    };
    if !source.handed {
        let Some(index) = source.index.take() else {
            return false;
        };
        let mut table = Vec::with_capacity(index.units.len() * 3);
        for u in &index.units {
            table.extend_from_slice(&[u.offset, u.size, u.key]);
        }
        source.handed = true;
        let codec = match source.rendition {
            Some(c) => match og_video::mp4::codec_string(c, &source.config) {
                Ok(name) => name,
                Err(e) => {
                    source.error = Some(format!("{}: {e}", source.id));
                    return false;
                }
            },
            None => String::new(),
        };
        let config: &[u8] = if source.rendition.is_some() {
            &source.config
        } else {
            &[]
        };
        if !hooks.video_stream(
            source.key,
            (
                source.width,
                source.height * if source.alpha { 2 } else { 1 },
            ),
            &codec,
            config,
            &table,
            index.meta.chunk_frames,
        ) {
            source.error = Some(format!(
                "{}: this browser decodes none of its codecs",
                source.id
            ));
            return false;
        }
        // The chunks that landed meanwhile follow the index.
        for (n, data) in std::mem::take(&mut source.inbox) {
            hooks.video_chunk(source.key, n, Some(&data));
            if let Some(u) = &source.units {
                u.put(n, Vec::new());
            }
        }
    }
    let player = scene_key(sv);
    if let Some(f) = hooks.video_frame(source.key, player, frame, looped) {
        sv.shown = Some(f.timestamp() as u32);
        scene.write_stream_frame(sv.texture, f);
    } else if let Some(err) = hooks.video_error(source.key, player) {
        source.error = Some(format!("{}: {err}", source.id));
        return false;
    }
    sv.shown == Some(frame)
}

/// A player's key for the host: its stream texture's slot.
#[cfg(target_arch = "wasm32")]
fn scene_key(sv: &StreamView) -> u64 {
    u64::from(sv.texture.slot())
}

/// rav1d's threads per player natively: a 1080p stream decodes in real
/// time on four.
#[cfg(not(target_arch = "wasm32"))]
const DECODE_THREADS: u32 = 4;

/// Info of a loaded video handle (for og.flow view dimensions & chart posters).
pub(crate) fn info_of(eng: &Engine, video: u64) -> Option<VideoInfo> {
    let rs = eng.render.try_borrow().ok()?;
    assets::index_of(video as f64)
        .and_then(|i| rs.videos.get(i))
        .map(|v| v.info.clone())
}

/// Current presentation buffering status `(buffering, progress)` for `og.flow`.
pub(crate) fn buffering_state(eng: &Engine) -> (bool, f32) {
    let buffering = eng.render.try_borrow().is_ok_and(|rs| rs.video_stalled);
    let progress = *eng
        .modules
        .video
        .buffer_progress
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    (buffering, if buffering { progress } else { 1.0 })
}

fn load_video_tracked(eng: &Engine, path: &str) -> Result<VideoInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let owner = eng.assets.borrow().source(&id, None).ok();
    let info = load_video(eng, path)?;
    if let (Some(b), Some(idx)) = (owner, assets::index_of(info.video as f64)) {
        eng.render.borrow_mut().video_bundles.insert(idx, b);
    }
    Ok(info)
}

/// Releases GPU textures, clip buffers, and path cache for loaded video `i`.
pub(crate) fn release_video_entry(eng: &Engine, rs: &mut RenderState, i: usize) {
    rs.video_bundles.remove(&i);
    let Some(v) = rs.videos.get_mut(i) else {
        return;
    };
    let handle = v.info.video;
    let views = std::mem::take(&mut v.views);
    let stream = v.stream.take();
    v.id.clear();
    for (tex_handle, frames) in views {
        match frames {
            Frames::Clip(_) => {
                if let Some(ti) = assets::index_of(tex_handle as f64)
                    && let Some(&h) = rs.textures.get(ti)
                {
                    rs.scene.remove_texture(h);
                }
            }
            Frames::Stream(mut sv) => {
                if let Some(s) = &stream {
                    sv.park(&mut rs.scene, s);
                }
                rs.scene.remove_texture(sv.texture);
            }
        }
    }
    clips(eng)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&handle);
}

/// A video's og.VideoPlayer.video handle, loaded as og.load.video does (a
/// timeline's video track).
pub(crate) fn load_handle(eng: &Engine, path: &str) -> Result<u64, String> {
    load_video_tracked(eng, path).map(|i| i.video)
}

/// `og.load.video`.
pub fn og_load_video(world: u32, path: String) -> Result<crate::host::wire::VideoInfo, String> {
    engine(world).and_then(|eng| load_video_tracked(&eng, &path))
}

/// `og.load.videoInfo`.
pub fn og_load_video_info(world: u32, video: f64) -> Result<crate::host::wire::VideoInfo, String> {
    engine(world).and_then(|eng| {
        let rs = eng.render.borrow();
        assets::index_of(video)
            .and_then(|i| rs.videos.get(i))
            .filter(|v| !v.id.is_empty())
            .map(|v| v.info.clone())
            .ok_or_else(|| format!("video {video} was not loaded by og.load.video"))
    })
}

/// `og.video.capabilities`.
pub fn og_video_capabilities(world: u32) -> crate::host::wire::VideoCapabilities {
    let rendered = engine(world).is_ok_and(|eng| eng.render.borrow().backend.is_some());
    let d = crate::engine::hooks()
        .map_or_else(crate::engine::VideoDecoder::default, |h| h.video_decoder());
    let streamed = rendered && d.name != "none";
    // AV1 first where it has a decoder of its own, last where only software.
    let mut codecs = Vec::new();
    if streamed {
        let others = d.codecs.iter().cloned();
        if d.name == "rav1d-wasm" {
            codecs.extend(others);
            codecs.push("av1".to_string());
        } else {
            codecs.push("av1".to_string());
            codecs.extend(others);
        }
    }
    VideoCapabilities {
        streamed,
        decoder: if streamed { d.name.as_str() } else { "none" }.to_string(),
        hardware: streamed && d.hardware,
        max_width: if streamed { d.max_width } else { 0 },
        max_height: if streamed { d.max_height } else { 0 },
        codecs,
    }
}

/// `og.video.setQuality`: presentation-only quality switch for streamed videos.
pub fn og_video_set_quality(world: u32, quality: String) -> Result<(), String> {
    let q = VideoQuality::parse(&quality)?;
    let eng = engine(world)?;
    *eng.modules
        .video
        .quality
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = q;
    let mut rs = eng.render.borrow_mut();
    let RenderState { videos, scene, .. } = &mut *rs;
    for v in videos.iter_mut() {
        switch_stream(&eng, scene, v, q, false)?;
    }
    Ok(())
}

/// `og.video.buffering`: presentation-only buffering state.
pub fn og_video_buffering(world: u32) -> VideoBuffering {
    let Ok(eng) = engine(world) else {
        return VideoBuffering {
            buffering: false,
            progress: 1.0,
            quality: VideoQuality::Auto,
        };
    };
    let (buffering, progress) = buffering_state(&eng);
    let quality = *eng
        .modules
        .video
        .quality
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    VideoBuffering {
        buffering,
        progress,
        quality,
    }
}
