//! Terrain streaming (phase 3): a terrain's tiles reach the renderer as the
//! camera needs them instead of being made whole at load: a cooked one's
//! decoded, a field in memory's built from its samples ([`Tiles`]). Every frame the streamer asks og-render which tiles the view wants
//! (`og_render::terrain_tiles_wanted`, the function the renderer ranks
//! with), decodes the missing ones away from the frame (natively on a
//! worker thread; on the web the host's DecompressionStream inflates them
//! and the engine's thread finishes them within a time budget), keeps the
//! decoded ones in a cache of twice the terrain's tile budget, and hands
//! the renderer at most [`NEW_PER_FRAME`] new tiles a tick, each after its
//! parent, [`LATENCY_TICKS`] after it was asked for: a tile not decoded by
//! then is waited for (natively) or decoded here (the web), so what the
//! display draws is a function of the ticks, never of the decode timing,
//! and a presentation checkpoint keeps it ([`Streamer::checkpoint`]). A
//! field's tile takes several times a cooked one's work, so no display frame
//! waits for it: it is handed over when it is made. A scripted run draws the
//! same frames each time, so there it comes by its tick too, the later the
//! larger its field ([`Streamer::by_tick`]).
//!
//! A capture settles first: every wanted tile is made and shown
//! at once, so captured frames do not depend on timing. So does a
//! frame with no other terrain to show (`terrain::extract`), which auto
//! exposure would meter. A terrain that joins others is not drawn, nor what
//! grows on it, until the tiles it first wanted have come
//! ([`Streamer::arrive`]), one such terrain a frame. On the display it also
//! waits for the pipelines of the ground and of what grows on it
//! ([`Streamer::compiling`]), or it would show in parts as they came. The
//! tiles an edit changed are made in the frame that shows it ([`Streamer::edited`]), and
//! with them what the horizons of the terrain's other tiles see of it; those
//! of the terrains beside it follow once it has rested ([`beside`]). One
//! edited again and again while it arrives has them made in the frame too,
//! once they are late.
//!
//! Fields drawn side by side shade each other: once a terrain is shown, what
//! those beside it add to its tiles' horizons is made away from the frame
//! ([`beside`]) and replaces theirs as it comes; a tile that joins a terrain
//! shown already comes with it. No terrain waits for it to arrive.
//!
//! Under og.GlobalIllumination one that arrives also waits for what the light
//! traces it as ([`traced`]), made beside its tiles.
//!
//! Nothing here touches the world: the tick reads terrains through
//! physics' height field and `og.terrain.sample`, never through what is
//! resident, so streaming cannot change a tick's result.

mod beside;
mod traced;

use beside::{Around, Job, Near, Shaded, Shading};
use og_bundle::runtime::CookedTerrain;
use og_core::IdMap;
use og_render::{
    Dug, FieldTiles, RenderScene, TerrainHandle, TerrainLayout, TerrainTile, TerrainView, TileBuild,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Weak;
use traced::{Light, Tracing};

/// New tiles handed to the renderer per frame (each is one upload of about
/// 160 KiB with its mips): what keeps a fast camera from a hitch.
pub(crate) const NEW_PER_FRAME: usize = 8;
/// Ticks between a tile's request and its hand-over: what a worker decodes
/// a tile in at 60 Hz, so the wait at its due tick is rare.
const LATENCY_TICKS: u64 = 4;
/// A field's samples per tick its tiles come later in a scripted run.
const FIELD_SAMPLES: u64 = 16384;
/// Tiles decoding at once.
const IN_FLIGHT: usize = 8;
/// Tiles whose terrains beside them are being read at once.
const SHADING: usize = 8;
/// Milliseconds a frame may spend finishing inflated tiles on the engine's
/// thread (normals and mips), when the host inflated them.
const FINISH_MS: f64 = 2.0;

type Key = (usize, u32);

/// What a terrain's tiles are made from, on any thread.
#[derive(Clone)]
pub(crate) enum Tiles {
    Cooked(CookedTerrain),
    /// A field in memory: made at run time, or a cooked one edited.
    Field(FieldTiles),
}

impl Tiles {
    fn layout(&self) -> TerrainLayout {
        match self {
            Tiles::Cooked(c) => c.layout,
            Tiles::Field(f) => *f.layout(),
        }
    }

    fn tile(&self, index: u32) -> Result<TerrainTile, String> {
        match self {
            Tiles::Cooked(c) => c.tile(index).map_err(|e| e.to_string()),
            Tiles::Field(f) => Ok(f.tile(index)),
        }
    }

    /// The same tile, from the one it was before `dug`.
    fn tile_again(&self, index: u32, dug: Option<&Edits>) -> Result<TerrainTile, String> {
        match (self, dug.and_then(|d| Some((d, d.was.get(&index)?)))) {
            (Tiles::Field(f), Some((dug, was))) => Ok(f.tile_again(index, was, &dug.within)),
            _ => self.tile(index),
        }
    }
}

/// What the streamer did, for `og.stream` and `dump_stream`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct StreamStats {
    /// Tiles the renderer holds now, over every terrain.
    pub resident: u32,
    /// Tiles the views want that are not held yet.
    pub waiting: u32,
    /// Tiles decoding now.
    pub in_flight: u32,
    /// Decoded tiles kept (resident or cached).
    pub cached: u32,
    pub cached_bytes: u64,
    /// Tiles decoded since the engine started, and the longest any frame
    /// spent on the engine's thread for them (ms).
    pub decoded: u64,
    pub worst_frame_ms: f64,
    /// Tiles handed to the renderer this frame.
    pub handed: u32,
}

#[derive(Clone)]
struct Cached {
    /// As its own field made it.
    own: Arc<TerrainTile>,
    /// As it is drawn: with the terrains beside it in its horizon.
    tile: Arc<TerrainTile>,
    used: u64,
    /// Its horizon is its field's to the bit; a cook's was found before its
    /// heights were rounded.
    exact: bool,
}

/// What was edited of a terrain since its tiles were last brought up to it.
#[derive(Clone, Default)]
struct Edits {
    within: Vec<Dug>,
    /// The tiles it took away, as they were before all of it.
    was: BTreeMap<u32, Arc<TerrainTile>>,
}

/// Separate places kept of a terrain's edits; past it the one round them all.
const PLACES: usize = 16;

impl Edits {
    fn add(&mut self, dug: Dug) {
        self.within.push(dug);
        if self.within.len() > PLACES {
            let all = self.within.drain(..).reduce(Dug::and);
            self.within.extend(all);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
enum Work {
    Tile(Box<Tiles>),
    Beside(Box<Job>),
    Traced(Box<traced::Ground>),
}

#[cfg(not(target_arch = "wasm32"))]
enum Made {
    /// And whether it is a field's.
    Tile(Result<TerrainTile, String>, bool),
    Beside(Arc<[u32]>),
    Traced(og_render::TracedGround),
}

#[cfg(not(target_arch = "wasm32"))]
struct Worker {
    /// A job is skipped once what its last part points at is dropped.
    jobs: std::sync::mpsc::Sender<(u64, Key, Work, Weak<()>)>,
    done: std::sync::mpsc::Receiver<(u64, Key, Made)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Worker {
    fn new() -> Worker {
        let (jobs, rx) = std::sync::mpsc::channel::<(u64, Key, Work, Weak<()>)>();
        let (tx, done) = std::sync::mpsc::channel();
        let rx = Arc::new(std::sync::Mutex::new(rx));
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        for i in 0..(cores - 1).clamp(1, 4) {
            let (rx, tx) = (rx.clone(), tx.clone());
            std::thread::Builder::new()
                .name(format!("og-terrain-{i}"))
                .spawn(move || {
                    loop {
                        let job = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok((id, key, work, wanted)) = job else {
                            break;
                        };
                        if wanted.strong_count() == 0 {
                            continue;
                        }
                        // What it shares with a field is dropped before it is
                        // sent: an edit made next finds it the field's own.
                        let made = match work {
                            Work::Tile(terrain) => {
                                let tile = terrain.tile(key.1);
                                Made::Tile(tile, matches!(*terrain, Tiles::Field(_)))
                            }
                            Work::Beside(job) => Made::Beside(job.run()),
                            Work::Traced(ground) => Made::Traced(ground.build().finish()),
                        };
                        if tx.send((id, key, made)).is_err() {
                            break;
                        }
                    }
                })
                .expect("a terrain thread");
        }
        Worker { jobs, done }
    }
}

/// Whether a job sent ([`Streamer::send`]) is the one of `id`.
#[cfg(not(target_arch = "wasm32"))]
fn is(sent: &Option<(u64, Arc<()>)>, id: u64) -> bool {
    sent.as_ref().is_some_and(|s| s.0 == id)
}

/// A tile the host is inflating: its keys, then its inflated parts.
struct Inflating {
    heights: u64,
    control: Option<u64>,
    got_heights: Option<Vec<u8>>,
    got_control: Option<Vec<u8>>,
    /// The host answered a part as failed. Kept across frames: the host
    /// forgets a key once it has answered it, so a failure seen while the
    /// frame's budget is spent is decoded locally on a later frame.
    failed: bool,
}

#[derive(Default)]
pub(crate) struct Streamer {
    /// The tick of the last update (the cache's recency is counted in it).
    frame: u64,
    /// Each tile asked for and not handed yet: the tick it was asked at.
    requested: BTreeMap<Key, u64>,
    /// The tick tiles were last handed at, and how many then.
    handed_at: (u64, usize),
    cache: BTreeMap<Key, Cached>,
    in_flight: BTreeSet<Key>,
    /// Active native worker jobs keyed by monotonic id; stale completions
    /// from restored/removed branches carry ids no longer present here.
    #[cfg(not(target_arch = "wasm32"))]
    native_jobs: BTreeMap<u64, (Key, Arc<()>)>,
    #[cfg(not(target_arch = "wasm32"))]
    next_job: u64,
    inflating: BTreeMap<Key, Inflating>,
    /// Field tiles part way made in the frames' budget, where no thread is.
    building: BTreeMap<Key, TileBuild>,
    /// The terrains beside each one drawn.
    around: Around,
    /// What they gave each cached tile's horizon.
    shaded: BTreeMap<Key, Shaded>,
    /// What they give, being made.
    shading: BTreeMap<Key, Shading>,
    /// The ticks a restored checkpoint's were due at.
    shade_due: BTreeMap<Key, u64>,
    /// The terrains not drawn yet, and the tiles each still waits for
    /// (`None`: no view asked it for any yet).
    arriving: BTreeMap<usize, Option<BTreeSet<u32>>>,
    /// What the light traces terrains as, being made, by terrain.
    tracing: BTreeMap<usize, Tracing>,
    /// The ticks a restored checkpoint's were due at.
    trace_due: BTreeMap<usize, u64>,
    light: Light,
    /// The terrains whose missing tiles the next update makes itself.
    edited: BTreeSet<usize>,
    /// What was edited of each since the last update.
    dug: BTreeMap<usize, Edits>,
    /// The terrains edited while they or the light waited for what is made
    /// of them, and the tick of the first such edit ([`Streamer::overdue`]).
    remade: BTreeMap<usize, u64>,
    /// The frame is a script's, not the display's: a field's tiles come by
    /// their ticks as a cooked terrain's do.
    pub by_tick: bool,
    /// The pipelines of the terrains and of what grows on them are not made
    /// yet: one that arrives waits for them.
    pub compiling: bool,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<Worker>,
    /// Tiles that came while a tile's part was waited for.
    #[cfg(not(target_arch = "wasm32"))]
    early: Vec<(u64, Key, Made)>,
    pub stats: StreamStats,
}

/// One streamed terrain drawn this frame.
pub(crate) struct Drawn<'a> {
    pub index: usize,
    pub render: TerrainHandle,
    pub tiles: Tiles,
    pub range: (f32, f32),
    pub terrain: &'a og_render::Terrain,
    /// Metres around the camera where copies scattered over it need its finest tiles.
    pub detail: f32,
}

/// The ticks after which a scripted run has what is made of a field.
fn field_ticks(columns: u32, rows: u32) -> u64 {
    LATENCY_TICKS + u64::from(columns) * u64::from(rows) / FIELD_SAMPLES
}

fn tile_bytes(t: &TerrainTile) -> u64 {
    (t.heights.len() * 4
        + t.normals.len() * 4
        + t.holes.as_ref().map_or(0, |h| h.len())
        + t.control.as_ref().map_or(0, |c| c.len())) as u64
}

impl Streamer {
    /// Forgets a terrain's tiles.
    fn forget(&mut self, index: usize) {
        self.cache.retain(|k, _| k.0 != index);
        self.inflating.retain(|k, _| k.0 != index);
        self.building.retain(|k, _| k.0 != index);
        self.shading.retain(|k, _| k.0 != index);
        self.tracing.remove(&index);
        self.in_flight.retain(|k| k.0 != index);
        #[cfg(not(target_arch = "wasm32"))]
        self.native_jobs.retain(|_, (k, _)| k.0 != index);
    }

    /// Terrain `index`'s data changed (an edit or a restore), and `held` is
    /// what the scene kept of its tiles: the others are made for the frame
    /// that shows the change, unless the terrain is not drawn yet. An edit
    /// that changed it only inside `within` leaves the horizons their angles
    /// that do not look there.
    pub(crate) fn edited(
        &mut self,
        index: usize,
        held: Option<&IdMap<u32, Arc<TerrainTile>>>,
        within: Option<Dug>,
    ) {
        let was = self.cache.clone();
        match (held, within) {
            (Some(held), Some(place)) => {
                let dug = self.dug.entry(index).or_default();
                dug.add(place);
                for (k, c) in was.range((index, 0)..=(index, u32::MAX)) {
                    if c.exact && !held.contains_key(&k.1) {
                        dug.was.insert(k.1, c.own.clone());
                    }
                }
            }
            _ => {
                self.dug.remove(&index);
            }
        }
        self.forget(index);
        for (&t, tile) in held.into_iter().flat_map(|h| h.iter()) {
            let cached = was.get(&(index, t)).filter(|c| Arc::ptr_eq(&c.tile, tile));
            let cached = Cached {
                own: cached.map_or(tile, |c| &c.own).clone(),
                tile: tile.clone(),
                used: self.frame,
                exact: cached.is_some_and(|c| c.exact),
            };
            self.cache.insert((index, t), cached);
        }
        // A tile made again shows what stood beside its old ground until
        // that is read from the new.
        for (k, s) in &mut self.shaded {
            if k.0 == index && !self.cache.contains_key(k) {
                s.by = None;
            }
        }
        let arriving = self.arriving(index);
        if !arriving {
            self.edited.insert(index);
        }
        if arriving || self.light_waits() {
            self.remade.entry(index).or_insert(self.frame);
        }
    }

    /// Whether edits have kept what is waited for of `d` from being made for
    /// twice the ticks it takes: it waits no longer, and the frame makes it.
    fn overdue(&self, d: &Drawn) -> bool {
        let l = d.tiles.layout();
        let ticks = field_ticks(l.columns, l.rows);
        (self.remade.get(&d.index)).is_some_and(|at| self.frame >= at + 2 * ticks)
    }

    /// Terrain `index` joins the terrains drawn: it arrives when the tiles
    /// its first view wants have been handed over.
    pub(crate) fn arrive(&mut self, index: usize) {
        self.arriving.insert(index, None);
        self.edited.remove(&index);
        self.remade.remove(&index);
    }

    /// Of the terrains that wait, only those `here` holds are drawn now:
    /// answers the others, which arrive anew when they are drawn again. With
    /// none here the light waits for nothing: it starts anew with the next.
    pub(crate) fn leave(&mut self, here: &BTreeSet<usize>) -> Vec<usize> {
        let gone = |i: &&usize| !here.contains(i);
        let left: Vec<usize> = self.arriving.keys().filter(gone).copied().collect();
        self.arriving.retain(|i, _| here.contains(i));
        if here.is_empty() {
            self.light = Light::Off;
            self.tracing.clear();
            self.remade.clear();
        }
        left
    }

    /// Whether terrain `index` waits for its first tiles.
    pub(crate) fn arriving(&self, index: usize) -> bool {
        self.arriving.contains_key(&index)
    }

    /// Whether what terrain `index` waited for has come: it only waits for
    /// its turn, or for the pipelines.
    pub(crate) fn made(&self, index: usize) -> bool {
        (self.arriving.get(&index)).is_none_or(|f| f.as_ref().is_some_and(BTreeSet::is_empty))
    }

    /// Whether any terrain does, or the light waits for those drawn.
    pub(crate) fn any_arriving(&self) -> bool {
        self.left() > 0
    }

    /// How many tiles and light traces the terrains not drawn yet wait for.
    pub(crate) fn left(&self) -> usize {
        let tiles = |t: &Option<BTreeSet<u32>>| t.as_ref().map_or(1, |t| t.len().max(1));
        self.arriving.values().map(tiles).sum::<usize>() + usize::from(self.light_waits())
    }

    /// Forgets a freed terrain whole: its tiles, its requests, and the
    /// work in flight, thrown away when it lands.
    pub(crate) fn remove(&mut self, index: usize) {
        self.requested.retain(|k, _| k.0 != index);
        self.arriving.remove(&index);
        self.edited.remove(&index);
        self.remade.remove(&index);
        self.dug.remove(&index);
        self.shaded.retain(|k, _| k.0 != index);
        self.forget(index);
    }

    /// Gives a worker `work`: its id, and what to hold for as long as it is
    /// wanted. The work itself where no worker takes it.
    #[cfg(not(target_arch = "wasm32"))]
    fn send(&mut self, key: Key, work: Work) -> Result<(u64, Arc<()>), Work> {
        let id = self.next_job;
        self.next_job = self.next_job.wrapping_add(1);
        let wanted = Arc::new(());
        let w = self.worker.get_or_insert_with(Worker::new);
        match w.jobs.send((id, key, work, Arc::downgrade(&wanted))) {
            Ok(()) => Ok((id, wanted)),
            Err(e) => Err(e.0.2),
        }
    }

    fn submit(&mut self, key: Key, tiles: &Tiles, _hooks: Option<&dyn crate::Hooks>) -> bool {
        // Terrain tiles use LZ4 block compression (`og_blob::lz4`), decoded
        // directly on the native worker thread or in-WASM within frame budget.
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok((id, wanted)) = self.send(key, Work::Tile(Box::new(tiles.clone()))) {
                self.native_jobs.insert(id, (key, wanted));
                self.in_flight.insert(key);
                return true;
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (key, tiles);
        false
    }

    fn store(
        &mut self,
        key: Key,
        tile: Result<TerrainTile, String>,
        exact: bool,
        notes: &mut Vec<String>,
    ) {
        self.in_flight.remove(&key);
        match tile {
            // A tile decoded again (asked for before a restore brought it
            // back) keeps the cached one, which the renderer may hold.
            Ok(_) if self.cache.contains_key(&key) => {}
            Ok(t) => {
                self.stats.decoded += 1;
                let own = Arc::new(t);
                let tile = match self.shaded.get(&key) {
                    Some(s) => Arc::new(own.with_beside(&s.horizon)),
                    None => own.clone(),
                };
                let used = self.frame;
                let cached = Cached {
                    own,
                    tile,
                    used,
                    exact,
                };
                self.cache.insert(key, cached);
            }
            Err(e) => notes.push(format!("terrain tile {}: {e}", key.1)),
        }
    }

    /// Takes what finished decoding; blocks for every tile in flight that
    /// `wait` answers true for. `finish` finishes host-inflated tiles on this thread (within
    /// [`FINISH_MS`] unless waiting).
    fn collect(
        &mut self,
        cooked: &IdMap<usize, CookedTerrain>,
        hooks: Option<&dyn crate::Hooks>,
        wait: impl Fn(&Key) -> bool,
        notes: &mut Vec<String>,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut ready = Vec::new();
            if let Some(w) = &self.worker {
                let (jobs, shading) = (&mut self.native_jobs, &mut self.shading);
                let tracing = &mut self.tracing;
                let mut take = |jobs: &mut BTreeMap<_, _>, (id, key, made)| match made {
                    Made::Tile(tile, exact) => {
                        if jobs.remove(&id).is_some() {
                            ready.push((key, tile, exact));
                        }
                    }
                    Made::Beside(horizon) => {
                        if let Some(s) = shading.get_mut(&key).filter(|s| is(&s.sent, id)) {
                            s.done = Some(horizon);
                        }
                    }
                    Made::Traced(ground) => {
                        if let Some(t) = tracing.get_mut(&key.0).filter(|t| is(&t.sent, id)) {
                            t.done = Some(ground);
                        }
                    }
                };
                for made in self.early.drain(..) {
                    take(jobs, made);
                }
                while let Ok(made) = w.done.try_recv() {
                    take(jobs, made);
                }
                while jobs.values().any(|(k, _)| wait(k)) {
                    match w.done.recv() {
                        Ok(made) => take(jobs, made),
                        Err(_) => {
                            jobs.clear();
                            break;
                        }
                    }
                }
            }
            for (key, tile, exact) in ready {
                self.store(key, tile, exact, notes);
            }
        }
        let start = hooks.map_or(0.0, |h| h.now_ms());
        let keys: Vec<Key> = self.inflating.keys().copied().collect();
        for key in keys {
            let Some(c) = cooked.get(&key.0) else {
                self.inflating.remove(&key);
                self.in_flight.remove(&key);
                continue;
            };
            let Some(h) = hooks else { break };
            let job = self.inflating.get_mut(&key).expect("listed");
            if !job.failed && job.got_heights.is_none() {
                match h.inflate_take(job.heights) {
                    crate::Fetch::Ready(b) => job.got_heights = Some(b),
                    crate::Fetch::Failed(_) => job.failed = true,
                    crate::Fetch::Pending => {}
                }
            }
            // Taken even after the heights failed, so the host lets go of it.
            if let Some(ck) = job.control
                && job.got_control.is_none()
            {
                match h.inflate_take(ck) {
                    crate::Fetch::Ready(b) => job.got_control = Some(b),
                    crate::Fetch::Failed(_) => job.failed = true,
                    crate::Fetch::Pending => {}
                }
            }
            let ready =
                job.got_heights.is_some() && (job.control.is_none() || job.got_control.is_some());
            let failed = job.failed;
            let over = !wait(&key) && h.now_ms() - start > FINISH_MS;
            if failed && !over {
                // The host could not: inflate it here.
                self.inflating.remove(&key);
                let tile = c.tile(key.1).map_err(|e| e.to_string());
                self.store(key, tile, false, notes);
            } else if ready && !over {
                let job = self.inflating.remove(&key).expect("listed");
                let tile = c
                    .tile_from(
                        key.1,
                        job.got_heights.as_deref().unwrap_or_default(),
                        job.got_control.as_deref(),
                    )
                    .map_err(|e| e.to_string());
                self.store(key, tile, false, notes);
            } else if wait(&key) {
                // A host that has not answered in time: decode it here.
                self.inflating.remove(&key);
                let tile = c.tile(key.1).map_err(|e| e.to_string());
                self.store(key, tile, false, notes);
            }
        }
    }

    /// One frame: what the views want of each streamed terrain, decoded or
    /// requested, and handed to the renderer (all at once and without a
    /// fade when `settle`); and what the light traces them as, when it does
    /// (`lit`). `pause` is called between two tiles made here.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        drawn: &[Drawn],
        scene: &mut RenderScene,
        view: TerrainView,
        lit: bool,
        settle: bool,
        hooks: Option<&dyn crate::Hooks>,
        notes: &mut Vec<String>,
        pause: &mut dyn FnMut(),
    ) {
        let tick = scene.frame.tick;
        self.frame = tick;
        if self.handed_at.0 != tick {
            self.handed_at = (tick, 0);
        }
        let t0 = hooks.map_or(0.0, |h| h.now_ms());
        let cooked: IdMap<usize, CookedTerrain> =
            IdMap::from_iter(drawn.iter().filter_map(|d| match &d.tiles {
                Tiles::Cooked(c) => Some((d.index, c.clone())),
                Tiles::Field(_) => None,
            }));
        self.collect(&cooked, hooks, |_| false, notes);
        let over = || hooks.is_some_and(|h| h.now_ms() - t0 > FINISH_MS);
        self.trace(drawn, scene, lit, settle, &over);
        if !self.light_waits() {
            let arriving = &self.arriving;
            self.remade.retain(|i, _| arriving.contains_key(i));
        }
        let mut handed = self.handed_at.1;
        let handed_before = handed;
        let mut waiting = 0u32;
        let mut asked: BTreeSet<Key> = BTreeSet::new();
        let mut keep: BTreeSet<Key> = BTreeSet::new();
        let mut budget_tiles = 0usize;
        // What each terrain wants, whether all of it now, and the ticks its
        // tiles come after.
        let mut wants: Vec<(Vec<u32>, bool, Option<u64>)> = Vec::new();
        for d in drawn {
            let layout = d.tiles.layout();
            let whole = matches!(d.tiles, Tiles::Field(_));
            if whole {
                scene.hand_terrain_tiles(d.render);
            }
            // Every tile it wants now, this frame.
            let overdue = self.arriving(d.index) && self.overdue(d);
            let now = self.edited.remove(&d.index) || settle || overdue;
            let capacity = (d.terrain.lod.budget() / layout.slot_bytes().max(1))
                .clamp(8, 256)
                .min(layout.tile_count() as u64) as usize;
            budget_tiles += capacity;
            let view = TerrainView {
                detail: d.detail,
                ..view
            };
            let wanted =
                og_render::terrain_tiles_wanted(&layout, d.terrain, d.range, &view, capacity);
            let dug = self.dug.remove(&d.index);
            if let (Some(dug), Tiles::Field(f)) = (&dug, &d.tiles) {
                self.look_again(d.index, f, dug);
            }
            // Ask for what is missing, best first.
            for &t in &wanted {
                let key = (d.index, t);
                asked.insert(key);
                if self.cache.contains_key(&key) {
                    continue;
                }
                self.requested.entry(key).or_insert(tick);
                if self.in_flight.contains(&key) {
                    continue;
                }
                if now {
                    pause();
                    self.store(key, d.tiles.tile_again(t, dug.as_ref()), whole, notes);
                } else if self.in_flight.len() < IN_FLIGHT && !self.submit(key, &d.tiles, hooks) {
                    // No thread to make it on: here, within the budget.
                    match &d.tiles {
                        Tiles::Cooked(_) if !over() => {
                            self.store(key, d.tiles.tile(t), false, notes)
                        }
                        Tiles::Cooked(_) => {}
                        Tiles::Field(f) => {
                            let build = self.building.entry(key).or_insert_with(|| f.begin(t));
                            let mut made = None;
                            while made.is_none() && !over() {
                                made = f.step(build);
                            }
                            if let Some(tile) = made {
                                self.building.remove(&key);
                                self.store(key, Ok(tile), true, notes);
                            }
                        }
                    }
                }
            }
            // What is due and not decoded yet: waited for, then decoded here.
            // On the display a field's tile is never due.
            let after = match (whole, self.by_tick) {
                (false, _) => Some(LATENCY_TICKS),
                (true, true) => Some(field_ticks(layout.columns, layout.rows)),
                (true, false) => None,
            };
            let due = |k: &Key, r: &BTreeMap<Key, u64>| {
                after.is_some_and(|n| r.get(k).is_some_and(|&at| tick >= at + n))
            };
            let late = wanted.iter().any(|&t| {
                let key = (d.index, t);
                !self.cache.contains_key(&key) && due(&key, &self.requested)
            });
            if now || late {
                self.collect(&cooked, hooks, |k| k.0 == d.index, notes);
            }
            for &t in &wanted {
                let key = (d.index, t);
                if !self.cache.contains_key(&key) && (now || due(&key, &self.requested)) {
                    self.store(key, d.tiles.tile_again(t, dug.as_ref()), whole, notes);
                }
            }
            wants.push((wanted, now, after));
        }
        self.shade(drawn, &wants, settle, t0, hooks);
        // One terrain a frame joins the others: the first frame of each also
        // draws its part of the cover field.
        let mut joined = false;
        for (d, (wanted, now, after)) in drawn.iter().zip(wants) {
            let layout = d.tiles.layout();
            // Hand over what has arrived, parents first.
            let held = scene.terrain_tiles(d.render).cloned().unwrap_or_default();
            let mut shown: BTreeSet<u32> = BTreeSet::new();
            for &t in &wanted {
                let key = (d.index, t);
                let parent_shown = layout.parent(t).is_none_or(|p| shown.contains(&p));
                let ready = now
                    || after.is_none_or(|n| {
                        let asked = self.requested.get(&key);
                        asked.is_none_or(|&at| tick >= at + n)
                    });
                let ready = ready && (now || held.contains_key(&t) || !self.unshaded(&key, tick));
                let Some(c) = self.cache.get_mut(&key).filter(|_| ready) else {
                    waiting += 1;
                    continue;
                };
                c.used = self.frame;
                keep.insert(key);
                if !parent_shown {
                    waiting += 1;
                    continue;
                }
                match held.get(&t) {
                    Some(h) if Arc::ptr_eq(h, &c.tile) => {
                        shown.insert(t);
                    }
                    // The ground it shows, shaded anew.
                    Some(h) if h.ground() == c.tile.ground() => {
                        scene.set_terrain_tile(d.render, t, Some(c.tile.clone()));
                        shown.insert(t);
                    }
                    _ if now || handed < NEW_PER_FRAME => {
                        scene.set_terrain_tile(d.render, t, Some(c.tile.clone()));
                        shown.insert(t);
                        self.requested.remove(&key);
                        handed += 1;
                    }
                    _ => waiting += 1,
                }
            }
            for t in held.keys() {
                if !shown.contains(t) {
                    scene.set_terrain_tile(d.render, *t, None);
                }
            }
            let traced = !self.tracing.contains_key(&d.index);
            if let Some(first) = self.arriving.get_mut(&d.index) {
                let first = first.get_or_insert_with(|| wanted.iter().copied().collect());
                first.retain(|t| wanted.contains(t) && !shown.contains(t));
                if first.is_empty() && traced && !self.compiling && (settle || !joined) {
                    self.arriving.remove(&d.index);
                    joined = true;
                }
            }
        }
        self.requested.retain(|k, _| asked.contains(k));
        self.building.retain(|k, _| asked.contains(k));
        // A capture's settled tiles are not the display's hand-overs.
        if !settle {
            self.handed_at.1 = handed;
        }
        // The cache keeps twice the tile budgets, least recently used out first.
        let limit = budget_tiles * 2 + 16;
        if self.cache.len() > limit {
            let mut old: Vec<(u64, Key)> = self
                .cache
                .iter()
                .filter(|(k, _)| !keep.contains(k))
                .map(|(k, c)| (c.used, *k))
                .collect();
            og_core::sort::sort(&mut old);
            for (_, k) in old.into_iter().take(self.cache.len() - limit) {
                self.cache.remove(&k);
            }
        }
        let cache = &self.cache;
        self.shaded.retain(|k, _| cache.contains_key(k));
        self.shading.retain(|k, _| cache.contains_key(k));
        let ms = hooks.map_or(0.0, |h| h.now_ms()) - t0;
        self.stats = StreamStats {
            resident: drawn
                .iter()
                .map(|d| scene.terrain_tiles(d.render).map_or(0, |t| t.len() as u32))
                .sum(),
            waiting,
            in_flight: self.in_flight.len() as u32,
            cached: self.cache.len() as u32,
            cached_bytes: self.cache.values().map(|c| tile_bytes(&c.tile)).sum(),
            decoded: self.stats.decoded,
            worst_frame_ms: self.stats.worst_frame_ms.max(ms),
            handed: (handed - handed_before) as u32,
        };
    }

    /// Finds again what the horizons of terrain `index`'s kept tiles see of
    /// the places in `dug`, in the frame that shows them: how much sky the
    /// ground sees hangs on it too.
    fn look_again(&mut self, index: usize, field: &FieldTiles, dug: &Edits) {
        for (key, c) in self.cache.range_mut((index, 0)..=(index, u32::MAX)) {
            let was = &c.own.horizon;
            let Some(horizon) = field.horizon_again(key.1, was, &dug.within) else {
                continue;
            };
            let own = TerrainTile {
                horizon: horizon.into(),
                ..(*c.own).clone()
            };
            c.own = Arc::new(own);
            c.tile = match self.shaded.get(key) {
                Some(s) => Arc::new(c.own.with_beside(&s.horizon)),
                None => c.own.clone(),
            };
        }
    }

    /// Whether tile `key` waits for what stands beside its terrain, which is
    /// shown already.
    fn unshaded(&self, key: &Key, tick: u64) -> bool {
        self.around.of(key.0).is_some_and(|l| !l.is_empty())
            && !self.shaded.contains_key(key)
            && self.around.rested(key.0, tick)
            && !self.arriving(key.0)
    }

    /// Brings the wanted tiles' horizons to the terrains drawn beside them:
    /// takes what has been made (all of it, for a capture) and starts what is
    /// behind.
    fn shade(
        &mut self,
        drawn: &[Drawn],
        wants: &[(Vec<u32>, bool, Option<u64>)],
        settle: bool,
        t0: f64,
        hooks: Option<&dyn crate::Hooks>,
    ) {
        let tick = self.frame;
        let here: Vec<&Drawn> = drawn
            .iter()
            .filter(|d| settle || !self.arriving(d.index))
            .collect();
        self.around.update(&here, tick, settle);
        let fields: BTreeMap<usize, FieldTiles> = here
            .iter()
            .filter_map(|d| match &d.tiles {
                Tiles::Field(f) => Some((d.index, f.clone())),
                Tiles::Cooked(_) => None,
            })
            .collect();
        let over = || hooks.is_some_and(|h| h.now_ms() - t0 > FINISH_MS);
        loop {
            self.shaded_now(settle, &over);
            for (d, (wanted, ..)) in drawn.iter().zip(wants) {
                let Some(list) = self.around.of(d.index).cloned() else {
                    continue;
                };
                if !settle && !self.around.rested(d.index, tick) {
                    continue;
                }
                for &t in wanted {
                    let key = (d.index, t);
                    if !settle && self.shading.len() >= SHADING {
                        return;
                    }
                    if self.cache.contains_key(&key)
                        && !self.shading.contains_key(&key)
                        && !beside::current(self.shaded.get(&key), &list)
                        && let Some(job) = beside::job(key, &fields, self.shaded.get(&key), &list)
                    {
                        self.start(key, job, list.clone());
                    }
                }
            }
            if !settle || self.shading.is_empty() {
                return;
            }
        }
    }

    /// Starts one tile's part, on a worker where there is one.
    fn start(&mut self, key: Key, job: Job, by: Arc<[Near]>) {
        let after = LATENCY_TICKS + job.reads() as u64 / 8;
        let due = self.shade_due.remove(&key).unwrap_or(self.frame + after);
        #[cfg(not(target_arch = "wasm32"))]
        let (sent, job) = match self.send(key, Work::Beside(Box::new(job))) {
            Ok(sent) => (Some(sent), None),
            Err(Work::Beside(job)) => (None, Some(job)),
            Err(_) => (None, None),
        };
        #[cfg(target_arch = "wasm32")]
        let job = Some(Box::new(job));
        let done = None;
        self.shading.insert(
            key,
            Shading {
                #[cfg(not(target_arch = "wasm32"))]
                sent,
                by,
                due,
                job,
                done,
            },
        );
    }

    /// Puts the parts that are made into their tiles: on the display when
    /// they are, in a scripted run at their ticks, waited for then; all of
    /// them, waited for, when `settle`.
    fn shaded_now(&mut self, settle: bool, over: &impl Fn() -> bool) {
        let (tick, by_tick) = (self.frame, self.by_tick);
        let must = |due: u64| settle || (by_tick && tick >= due);
        #[cfg(not(target_arch = "wasm32"))]
        while self
            .shading
            .values()
            .any(|s| s.job.is_none() && s.done.is_none() && must(s.due))
            && self.receive()
        {}
        for s in self.shading.values_mut() {
            while s.done.is_none()
                && (must(s.due) || !over())
                && let Some(job) = &mut s.job
            {
                s.done = job.step();
            }
        }
        let ready: Vec<Key> = self
            .shading
            .iter()
            .filter(|(_, s)| s.done.is_some() && (must(s.due) || !by_tick))
            .map(|(k, _)| *k)
            .collect();
        for key in ready {
            let made = self.shading.remove(&key);
            let Some((by, Some(horizon))) = made.map(|s| (s.by, s.done)) else {
                continue;
            };
            if let Some(c) = self.cache.get_mut(&key) {
                c.tile = Arc::new(c.own.with_beside(&horizon));
            }
            let by = Some(by);
            self.shaded.insert(key, Shaded { by, horizon });
        }
    }

    /// What decides the tiles handed from here on, for a presentation
    /// checkpoint: the cache (the decoded tiles are shared, not copied),
    /// the requests and the tick's hand-overs.
    pub(crate) fn checkpoint(&self) -> StreamCheckpoint {
        StreamCheckpoint {
            frame: self.frame,
            cache: self.cache.clone(),
            requested: self.requested.clone(),
            handed_at: self.handed_at,
            dug: self.dug.clone(),
            around: self.around.clone(),
            shaded: self.shaded.clone(),
            shade_due: self.shading.iter().map(|(k, s)| (*k, s.due)).collect(),
            trace_due: self.tracing.iter().map(|(k, t)| (*k, t.due)).collect(),
            light: self.light,
        }
    }

    pub(crate) fn restore(&mut self, c: &StreamCheckpoint) {
        self.frame = c.frame;
        self.cache.clone_from(&c.cache);
        self.requested.clone_from(&c.requested);
        self.handed_at = c.handed_at;
        self.dug.clone_from(&c.dug);
        self.around.clone_from(&c.around);
        self.shaded.clone_from(&c.shaded);
        self.shade_due.clone_from(&c.shade_due);
        self.shading.clear();
        self.trace_due.clone_from(&c.trace_due);
        self.tracing.clear();
        self.remade.clear();
        self.light = c.light;
        // What is decoding now was asked for on the branch left behind; its
        // job ids are no longer in `native_jobs`, so completions are ignored.
        #[cfg(not(target_arch = "wasm32"))]
        self.native_jobs.clear();
        self.in_flight.clear();
        self.inflating.clear();
        self.building.clear();
    }
}

/// [`Streamer::checkpoint`].
#[derive(Clone, Default)]
pub(crate) struct StreamCheckpoint {
    frame: u64,
    cache: BTreeMap<Key, Cached>,
    requested: BTreeMap<Key, u64>,
    handed_at: (u64, usize),
    dug: BTreeMap<usize, Edits>,
    around: Around,
    shaded: BTreeMap<Key, Shaded>,
    shade_due: BTreeMap<Key, u64>,
    trace_due: BTreeMap<usize, u64>,
    light: Light,
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};
    use og_render::{Camera, Terrain, TerrainData};

    /// 256 m of 1 m samples: four finest tiles and the one above them.
    fn field(seed: f32) -> TerrainData {
        let mut d = TerrainData::flat(Vec2::splat(256.0), 257, 257);
        let heights = Arc::make_mut(&mut d.heights);
        for (i, h) in heights.iter_mut().enumerate() {
            let (x, z) = ((i % 257) as f32, (i / 257) as f32);
            *h = 9.0 * og_core::math::sin(x * 0.05 + seed) + 5.0 * og_core::math::cos(z * 0.08);
        }
        d
    }

    /// A cooked field of the same ground, as a bundle holds it.
    fn cooked() -> CookedTerrain {
        let root = crate::world::assets::free_tests::temp::TempDir::new("traced-cooked");
        for dir in ["content", "assets", "src"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
        std::fs::write(root.join("src/main.ts"), "export default {};").unwrap();
        std::fs::write(
            root.join("project.ts"),
            "import {defineProject} from '@origingame/engine/author';\
             export default defineProject({name:'lit',id:'lit',entry:'src/main.ts'});",
        )
        .unwrap();
        std::fs::write(
            root.join("content/land.ts"),
            "import {file} from '@origingame/engine/author';\
             export default file.terrain({generate:{size:{x:256,y:256},columns:257,rows:257,\
             seed:3,noise:{maxHeight:20,octaves:3,frequency:2}},tile:64,layers:[{}]});",
        )
        .unwrap();
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = og_bundle::runtime::Bundle::open(&root.join("cooked")).unwrap();
        bundle.load_terrain("base/land").unwrap()
    }

    struct World {
        scene: RenderScene,
        streamer: Streamer,
        lit: bool,
    }

    impl World {
        /// Terrains side by side, by index, the camera over the first.
        fn new(count: usize) -> World {
            let mut scene = RenderScene::new();
            for i in 0..count {
                let h = scene.add_terrain(field(i as f32));
                scene.world.terrains.push(Terrain {
                    transform: glam::Mat4::from_translation(Vec3::X * 256.0 * i as f32),
                    ..Terrain::new(h)
                });
            }
            World {
                scene,
                streamer: Streamer::default(),
                lit: false,
            }
        }

        fn held(&self, i: usize) -> IdMap<u32, Arc<TerrainTile>> {
            let h = self.scene.world.terrains[i].terrain;
            self.scene.terrain_tiles(h).cloned().unwrap_or_default()
        }

        /// Whether terrain `i` has what the light traces it as.
        fn traced(&self, i: usize) -> bool {
            let h = self.scene.world.terrains[i].terrain;
            self.scene.traced_terrain(h).is_some()
        }

        /// One frame of the first `count` terrains.
        fn frame(&mut self, count: usize, settle: bool) {
            self.frame_of(&(0..count).collect::<Vec<_>>(), settle);
        }

        /// One frame of the terrains `which`.
        fn frame_of(&mut self, which: &[usize], settle: bool) {
            self.scene.frame.tick += 1;
            let camera = Camera {
                position: Vec3::new(20.0, 40.0, 10.0),
                far: 2000.0,
                ..Default::default()
            };
            let terrains = self.scene.world.terrains.clone();
            let drawn: Vec<Drawn> = which
                .iter()
                .map(|&index| {
                    let render = terrains[index].terrain;
                    let (field, range) = self.scene.terrain_field_tiles(render).unwrap();
                    Drawn {
                        index,
                        render,
                        tiles: Tiles::Field(field),
                        range,
                        terrain: &terrains[index],
                        detail: 60.0,
                    }
                })
                .collect();
            let view = TerrainView::of(&camera, 720);
            let mut notes = Vec::new();
            let (streamer, scene) = (&mut self.streamer, &mut self.scene);
            streamer.update(
                &drawn,
                scene,
                view,
                self.lit,
                settle,
                None,
                &mut notes,
                &mut || (),
            );
            assert!(notes.is_empty(), "{notes:?}");
        }

        fn wait(&mut self, count: usize) {
            self.wait_of(&(0..count).collect::<Vec<_>>());
        }

        fn wait_of(&mut self, which: &[usize]) {
            // Those beside a terrain are read from the frame after it came.
            let mut quiet = 0;
            for _ in 0..2000 {
                self.frame_of(which, false);
                let s = &self.streamer;
                let rests = !s.any_arriving() && s.stats.waiting == 0 && s.shading.is_empty();
                quiet = if rests { quiet + 1 } else { 0 };
                if quiet == 2 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("tiles never came");
        }
    }

    #[test]
    fn a_field_that_joins_another_comes_later_with_the_tiles_a_capture_has() {
        let mut w = World::new(2);
        w.frame(1, true);
        let first = w.held(0);
        assert!(first.len() > 1);
        w.streamer.arrive(1);
        w.frame(2, false);
        // Nothing waits for it, and the one shown keeps its tiles.
        assert!(w.streamer.arriving(1) && w.held(1).is_empty());
        assert_eq!(w.held(0).len(), first.len());
        w.wait(2);
        let mut captured = World::new(2);
        captured.frame(2, true);
        assert_eq!(w.held(1), captured.held(1));
    }

    #[test]
    fn a_scripted_run_takes_a_fields_tiles_at_the_same_tick_each_time() {
        let came = |pause: u64| {
            let mut w = World::new(2);
            w.streamer.by_tick = true;
            w.frame(1, true);
            w.streamer.arrive(1);
            (0..60)
                .map(|_| {
                    w.frame(2, false);
                    std::thread::sleep(std::time::Duration::from_millis(pause));
                    let shade = |i| w.held(i).iter().map(|(_, t)| t.horizon.clone()).collect();
                    [shade(0), shade(1)] as [Vec<Arc<[u32]>>; 2]
                })
                .collect::<Vec<_>>()
        };
        let quick = came(0);
        assert_eq!(quick, came(12));
        assert!(quick[0][1].is_empty() && quick[59][1].len() > 1);
        assert_ne!(quick[0][0], quick[59][0], "the second shades the first");
    }

    #[test]
    fn a_field_that_joins_others_brings_what_the_light_traces_it_as() {
        // By the clock and by the ticks, whatever the workers take.
        let joined = |by_tick: bool, pause: u64| {
            let mut w = World::new(2);
            (w.lit, w.streamer.by_tick) = (true, by_tick);
            w.frame(1, true);
            assert!(w.traced(0) && !w.streamer.light_waits());
            w.streamer.arrive(1);
            for frame in 0..2000 {
                w.frame(2, false);
                assert!(!w.streamer.light_waits(), "the light stays on");
                if !w.streamer.arriving(1) {
                    assert!(w.traced(1), "drawn before it was made");
                    return frame;
                }
                std::thread::sleep(std::time::Duration::from_millis(pause));
            }
            panic!("it never came");
        };
        joined(false, 1);
        assert_eq!(joined(true, 0), joined(true, 12));
    }

    #[test]
    fn the_light_traces_a_cooked_terrain_and_waits_for_it() {
        let land = cooked();
        let mut scene = RenderScene::new();
        let render = scene.add_terrain_stream(land.layout, land.range);
        let terrain = Terrain::new(render);
        scene.world.terrains.push(terrain.clone());
        let mut streamer = Streamer::default();
        let mut waited = false;
        for _ in 0..2000 {
            scene.frame.tick += 1;
            let drawn = [Drawn {
                index: 0,
                render,
                tiles: Tiles::Cooked(land.clone()),
                range: land.range,
                terrain: &terrain,
                detail: 60.0,
            }];
            let view = TerrainView::of(&Camera::default(), 720);
            let mut notes = Vec::new();
            streamer.update(
                &drawn,
                &mut scene,
                view,
                true,
                false,
                None,
                &mut notes,
                &mut || (),
            );
            assert!(notes.is_empty(), "{notes:?}");
            if !streamer.light_waits() {
                break;
            }
            waited = true;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(waited && scene.traced_terrain(render).is_some());
        assert!(scene.terrain(render).is_none(), "it stays streamed");
    }

    #[test]
    fn a_light_that_starts_waits_for_the_terrains_drawn() {
        let mut w = World::new(3);
        w.frame(2, true);
        assert!(!w.traced(0) && !w.traced(1), "made for no light");
        w.lit = true;
        w.frame(2, false);
        assert!(w.streamer.light_waits() && w.streamer.any_arriving());
        // One more that comes meanwhile does not hold it up.
        w.streamer.arrive(2);
        w.wait(3);
        assert!([0, 1, 2].iter().all(|&i| w.traced(i)));
        // One replaced under the light has it in that frame: it goes on.
        let handle = w.scene.world.terrains[0].terrain;
        w.scene.set_terrain(handle, field(3.0));
        w.streamer.edited(0, None, None);
        w.frame(3, false);
        assert!(w.traced(0) && !w.streamer.light_waits());
        // One replaced while it is off is made when it is on again; a
        // capture waits for it.
        w.lit = false;
        w.scene.set_terrain(handle, field(5.0));
        w.streamer.edited(0, None, None);
        w.frame(3, false);
        assert!(!w.traced(0));
        w.lit = true;
        w.frame(3, true);
        assert!(w.traced(0) && !w.streamer.light_waits());
    }

    #[test]
    fn a_terrain_edited_in_every_frame_holds_nothing_up() {
        for by_tick in [false, true] {
            let mut w = World::new(2);
            w.streamer.by_tick = by_tick;
            w.frame(1, true);
            // Terrain `i` dug before each frame, until `there`.
            let dug = |w: &mut World, i: usize, there: &dyn Fn(&World) -> bool| {
                let handle = w.scene.world.terrains[i].terrain;
                let mut d = w.scene.terrain(handle).unwrap().clone();
                let at = Vec2::new(6.0 - 128.0, 5.0 - 128.0);
                let came = (0..60).any(|_| {
                    let layout = w.scene.terrain_layout(handle).unwrap();
                    let place = Dug::new(&d, &layout, at - 1.0, at + 1.0);
                    Arc::make_mut(&mut d.heights)[5 * 257 + 6] -= 0.1;
                    w.scene.edit_terrain(handle, d.clone(), at - 1.0, at + 1.0);
                    let within = Some(place);
                    w.streamer.edited(i, w.scene.terrain_tiles(handle), within);
                    w.frame(2 - usize::from(i == 0), false);
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    there(w)
                });
                assert!(came, "terrain {i} still waits, by_tick {by_tick}");
                assert!(w.traced(i), "the light traces it as it is dug");
            };
            w.lit = true;
            dug(&mut w, 0, &|w| !w.streamer.light_waits());
            w.streamer.arrive(1);
            dug(&mut w, 1, &|w| !w.streamer.arriving(1));
            assert!(w.held(1).len() > 1, "it arrives with its tiles");
        }
    }

    #[test]
    fn terrains_asked_for_together_join_one_a_frame() {
        let mut w = World::new(4);
        w.streamer.by_tick = true;
        w.frame(1, true);
        for i in 1..4 {
            w.streamer.arrive(i);
        }
        let mut waiting = vec![3];
        for _ in 0..60 {
            w.frame(4, false);
            waiting.push((1..4).filter(|&i| w.streamer.arriving(i)).count());
        }
        assert_eq!(waiting.last(), Some(&0));
        assert!(waiting.windows(2).all(|n| n[0] - n[1] <= 1), "{waiting:?}");
    }

    #[test]
    fn a_terrain_waits_for_the_pipelines_it_is_drawn_with() {
        let mut w = World::new(2);
        w.streamer.compiling = true;
        w.streamer.arrive(1);
        for _ in 0..4000 {
            w.frame(2, false);
            if w.streamer.made(1) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        w.frame(2, false);
        // Its tiles are there and it is not drawn: loading waits for it.
        assert!(w.streamer.made(1) && w.streamer.arriving(1));
        assert!(w.streamer.any_arriving());
        w.streamer.compiling = false;
        w.frame(2, false);
        assert!(!w.streamer.any_arriving());
    }

    #[test]
    fn an_edit_shows_in_its_frame_and_keeps_the_tiles_it_did_not_reach() {
        let mut w = World::new(1);
        w.frame(1, true);
        let before = w.held(0);
        // One corner of the field, away from the other tiles' edges.
        let mut d = field(0.0);
        let at = Vec2::new(6.0 - 128.0, 5.0 - 128.0);
        let handle = w.scene.world.terrains[0].terrain;
        let layout = w.scene.terrain_layout(handle).unwrap();
        let place = Dug::new(&d, &layout, at - 1.0, at + 1.0);
        Arc::make_mut(&mut d.heights)[5 * 257 + 6] += 30.0;
        w.scene.edit_terrain(handle, d.clone(), at - 1.0, at + 1.0);
        let within = Some(place);
        w.streamer.edited(0, w.scene.terrain_tiles(handle), within);
        w.frame(1, false);
        let after = w.held(0);
        assert_eq!(after.len(), before.len());
        let kept = after
            .iter()
            .filter(|(i, t)| t.ground() == before[*i].ground())
            .count();
        assert_eq!(kept, before.len() - 2, "its tile and the one above go");
        let mut anew = World::new(1);
        anew.scene.set_terrain(handle, d);
        anew.frame(1, true);
        assert_eq!(after, anew.held(0));
        assert!(
            after.iter().any(|(i, t)| {
                t.ground() == before[i].ground() && t.horizon != before[i].horizon
            })
        );
    }

    #[test]
    fn work_for_a_terrain_that_left_or_changed_is_thrown_away() {
        let mut w = World::new(3);
        w.frame(1, true);
        w.streamer.arrive(1);
        w.streamer.arrive(2);
        w.frame(3, false);
        // The third goes; the second becomes another field before it came.
        w.streamer.remove(2);
        let handle = w.scene.world.terrains[1].terrain;
        w.scene.set_terrain(handle, field(7.5));
        w.streamer.edited(1, w.scene.terrain_tiles(handle), None);
        w.wait(2);
        assert!(w.held(2).is_empty() && !w.streamer.arriving(2));
        let own = FieldTiles::new(field(7.5), w.scene.terrain_layout(handle).unwrap());
        for (i, t) in w.held(1).iter() {
            let own = own.tile(*i);
            assert_eq!((&t.heights, &t.normals), (&own.heights, &own.normals));
        }
    }

    #[test]
    fn terrains_side_by_side_end_shaded_alike_whatever_order_they_came_in() {
        let captured = |which: &[usize]| {
            let mut w = World::new(3);
            w.frame_of(which, true);
            [0, 1, 2].map(|i| w.held(i))
        };
        let all = captured(&[0, 1, 2]);
        for order in [[0, 1, 2], [2, 1, 0]] {
            let mut w = World::new(3);
            w.frame_of(&order[..1], true);
            for n in [2, 3] {
                w.streamer.arrive(order[n - 1]);
                w.wait_of(&order[..n]);
            }
            assert_eq!([0, 1, 2].map(|i| w.held(i)), all);
            // One goes: the others are as if it had never come.
            w.wait_of(&order[..2]);
            let left = captured(&order[..2]);
            for &i in &order[..2] {
                assert_eq!(w.held(i), left[i]);
                assert_ne!(left[i], all[i]);
            }
            // And as before once it is back, its own tiles thrown away.
            w.streamer.remove(order[2]);
            w.streamer.arrive(order[2]);
            w.wait_of(&order);
            assert_eq!([0, 1, 2].map(|i| w.held(i)), all);
        }
        // Alone, a terrain is what its field makes it.
        let w = World::new(3);
        let (own, _) = w
            .scene
            .terrain_field_tiles(w.scene.world.terrains[1].terrain)
            .unwrap();
        for (i, t) in captured(&[1])[1].iter() {
            assert_eq!(**t, own.tile(*i));
        }
    }

    #[test]
    fn a_tile_drawn_stays_drawn_while_what_shades_it_is_read() {
        let mut w = World::new(2);
        w.streamer.by_tick = true;
        w.frame(1, true);
        w.streamer.arrive(1);
        let mut before = [w.held(0), w.held(1)];
        for tick in 0..60 {
            w.frame(2, false);
            let now = [w.held(0), w.held(1)];
            for (was, is) in before.iter().zip(&now) {
                for (i, t) in was.iter() {
                    let same = is.get(i).is_some_and(|n| n.ground() == t.ground());
                    assert!(same, "tile {i} left at {tick}");
                }
            }
            before = now;
        }
        assert!(before[1].len() > 1);
    }

    #[test]
    fn a_hill_raised_on_one_terrain_comes_to_shade_the_next() {
        let mut w = World::new(2);
        w.frame(2, true);
        let before = w.held(0);
        let mut d = field(1.0);
        let heights = Arc::make_mut(&mut d.heights);
        heights[40 * 257 + 30] += 60.0;
        let at = Vec2::new(30.0 - 128.0, 40.0 - 128.0);
        let handle = w.scene.world.terrains[1].terrain;
        w.scene.edit_terrain(handle, d.clone(), at - 1.0, at + 1.0);
        w.streamer.edited(1, w.scene.terrain_tiles(handle), None);
        // The first keeps what it had until the ground rests.
        w.frame(2, false);
        assert_eq!(w.held(0), before);
        for _ in 0..20 {
            w.frame(2, false);
        }
        w.wait(2);
        let mut anew = World::new(2);
        anew.scene.set_terrain(handle, d);
        anew.frame(2, true);
        assert_eq!(w.held(0), anew.held(0));
        assert_ne!(w.held(0), before);
    }
}
