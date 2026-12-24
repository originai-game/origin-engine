//! The tiles of a generated world (IDL `terrain`: `stream`,
//! `streamTiles`): asked for by the simulation, made beside it, ready at a
//! tick.
//!
//! **What is asked for is world state.** The `og.tiles` block holds every
//! tile asked for and not mounted yet: its request number, the tick it is
//! due (the tick it was asked at and the stream's delay) and whether it is
//! ready. A snapshot, a save, the hash and a rollback carry it, so a tick
//! that runs again asks and answers as it did.
//!
//! **A tile is ready at a tick, never earlier than it is due**, whether it
//! was made or read back from the disk: what the disk holds is not seen by
//! the simulation. As a tick starts ([`before_tick`]) a scripted run and an
//! og.net session wait for the tiles due by it. The display does not wait:
//! a tile that is late is ready at the first tick after it is made. The
//! tick is journaled ([`Kind::Tile`]) as a load's is, and a replay makes
//! each ready at its recorded tick. A restored world's tiles come due before
//! its game has opened their stream again: they are ready at the same tick,
//! and made when `streamTiles` mounts them.
//!
//! **Making one** ([`Maker`]) is a thread's work, one tile at a time, its
//! parallel stages on a quarter of the cores (`og_lanes::background`). It is
//! kept on the disk with its macro level's slow stages (og-generation's
//! `DiskStore`), stamped
//! with the build of the simulation (`og_core::build_identity::sim_abi`),
//! which covers the generator's sources. The web has neither: it makes a
//! tile as a tick starts, at most one a tick unless it must wait.

use crate::engine::{Engine, engine, running};
use crate::host::wire;
use crate::world::uncooked::{Completion, Due, Kind};
use og_core::block_form::BlockForm;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Error, ErrorKind, Result, lock};
use og_ecs::World;
use og_generation::TerrainTiles;
use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

/// The block's name in snapshots.
pub(crate) const BLOCK: &str = "og.tiles";

/// A tile: its stream's desc, hashed, then its address.
type Key = (u64, i32, i32);
type Made = std::result::Result<Arc<wire::HeightmapResult>, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Asked,
    Ready,
    Failed,
}

/// A tile asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ask {
    /// Its number among the world's (`LoadCompletion.request`).
    request: u32,
    /// The first tick it may be ready at.
    due: u64,
    state: State,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Asks {
    next: u32,
    tiles: BTreeMap<Key, Ask>,
}

type Shared = Arc<Mutex<Asks>>;

/// A stream og.terrain.stream opened; its handle is its place in
/// [`ModuleState::streams`] and one.
struct Stream {
    key: u64,
    source: Arc<TerrainTiles>,
    radius: u32,
    delay: u32,
    cache_bytes: u32,
}

#[derive(Default)]
pub(crate) struct ModuleState {
    asks: Shared,
    streams: RefCell<Vec<Stream>>,
    maker: RefCell<Maker>,
}

// ── the block ───────────────────────────────────────────────────────────────

struct Block(Shared);

fn encode(asks: &Asks) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = ByteWriter::new(&mut out);
    w.u32(asks.next);
    w.length(asks.tiles.len());
    for (&(stream, x, z), a) in &asks.tiles {
        w.u64(stream);
        w.i32(x);
        w.i32(z);
        w.u32(a.request);
        w.u64(a.due);
        w.u8(a.state as u8);
    }
    out
}

fn decode(bytes: &[u8]) -> Result<Asks> {
    let mut r = ByteReader::new(bytes, BLOCK);
    let mut asks = Asks {
        next: r.u32()?,
        ..Asks::default()
    };
    for _ in 0..r.u32()? {
        let key = (r.u64()?, r.i32()?, r.i32()?);
        let (request, due) = (r.u32()?, r.u64()?);
        let state = match r.u8()? {
            0 => State::Asked,
            1 => State::Ready,
            2 => State::Failed,
            s => return Err(r.error(format!("{s} is no tile's state"))),
        };
        asks.tiles.insert(
            key,
            Ask {
                request,
                due,
                state,
            },
        );
    }
    r.finish()?;
    Ok(asks)
}

impl og_ecs::StateBlock for Block {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn lazy(&self) -> bool {
        true
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> Result<()> {
        writer
            .write_all(&encode(&lock(&self.0)))
            .map_err(|e| Error::new(ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        Ok(Box::new(decode(bytes)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *lock(&self.0) = decoded
            .and_then(|d| d.downcast::<Asks>().ok())
            .map(|a| *a)
            .unwrap_or_default();
    }

    /// Tile addresses only.
    fn form(&self, _bytes: &[u8]) -> Result<BlockForm> {
        Ok(BlockForm::Global)
    }

    /// A tile's address is its place on its ground's grid of samples, which
    /// the origin does not move.
    fn shift(&mut self, _shift: &og_ecs::Shift) {}
}

/// Adds the block to `world` if it has none (`registry::LAZY_BLOCKS`).
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    let _ = attach(eng, world);
}

fn attach(eng: &Engine, world: &mut World) -> std::result::Result<(), String> {
    let shared = eng.modules.tiles.asks.clone();
    match world.add_state_block(BLOCK, Box::new(Block(shared))) {
        Err(e) if !e.reason().contains("already added") => Err(e.reason().to_string()),
        _ => Ok(()),
    }
}

// ── making tiles ────────────────────────────────────────────────────────────

/// The tiles made and being made. None of it is world state: a tile it does
/// not hold is made again.
#[derive(Default)]
struct Maker {
    /// Made and not mounted yet.
    done: BTreeMap<Key, Made>,
    /// Mounted or left behind, the last used last, with their [`bytes`].
    kept: VecDeque<(Key, Arc<wire::HeightmapResult>, usize)>,
    #[cfg(not(target_arch = "wasm32"))]
    worker: Option<native::Worker>,
}

/// What `t` takes in memory: its samples, holes, plots and roads.
fn bytes(t: &wire::HeightmapResult) -> usize {
    t.heights.len() * 4
        + t.control.as_ref().map_or(0, Vec::len)
        + t.holes.as_ref().map_or(0, Vec::len)
        + wire::encode_value(&t.settlement).len()
        + (t.roads.iter().flat_map(|r| &r.parts))
            .map(|p| {
                let m = &p.mesh;
                (m.positions.len() + m.normals.len() + m.uvs.len() + m.indices.len()) * 4
            })
            .chain((t.roads.iter()).map(|r| {
                let c = &r.collision;
                (c.positions.len() + c.indices.len()) * 4
            }))
            .sum::<usize>()
}

impl Maker {
    /// Tile `key` is wanted.
    fn ask(&mut self, key: Key, source: &Arc<TerrainTiles>) {
        if self.done.contains_key(&key) {
            return;
        }
        if let Some(at) = self.kept.iter().position(|(k, ..)| *k == key) {
            let (_, tile, _) = self.kept.remove(at).expect("just found");
            self.done.insert(key, Ok(tile));
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.worker
            .get_or_insert_with(native::Worker::new)
            .ask(key, source);
        #[cfg(target_arch = "wasm32")]
        let _ = source;
    }

    /// What has been made is put in `done`.
    fn collect(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.worker {
            self.done.append(&mut w.take());
        }
    }

    /// Tile `key`, waited for.
    fn wait(&mut self, key: Key, source: &Arc<TerrainTiles>) -> Made {
        self.ask(key, source);
        self.collect();
        if !self.done.contains_key(&key) {
            #[cfg(not(target_arch = "wasm32"))]
            let made = self.worker.as_ref().expect("asked").wait(key);
            #[cfg(target_arch = "wasm32")]
            let made = source.tile([key.1, key.2]).map(Arc::new);
            self.done.insert(key, made);
        }
        self.done[&key].clone()
    }

    /// Of a stream's tiles not begun, those first in `nearest` are made
    /// first, whenever they were asked for: a traveller who outruns the
    /// maker stands on the next one made. When the simulation sees a tile
    /// does not follow from it.
    fn order(&self, nearest: &[Key]) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.worker {
            w.order(nearest);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = nearest;
    }

    /// Only the tiles `asked` are wanted: the others made are kept up to
    /// `most` bytes, and those not begun are not made.
    fn retain(&mut self, asked: &BTreeSet<Key>, most: usize) {
        self.collect();
        let left: Vec<Key> = self
            .done
            .keys()
            .filter(|k| !asked.contains(k))
            .copied()
            .collect();
        for key in left {
            if let Some(Ok(tile)) = self.done.remove(&key) {
                let size = bytes(&tile);
                self.kept.push_back((key, tile, size));
            }
        }
        let mut total: usize = self.kept.iter().map(|(.., size)| size).sum();
        while total > most {
            let (.., size) = self.kept.pop_front().expect("it holds bytes");
            total -= size;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(w) = &self.worker {
            w.retain(asked);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{Arc, BTreeMap, BTreeSet, Key, Made, Mutex, TerrainTiles, VecDeque, lock};
    use og_generation::DiskStore;
    use std::sync::Condvar;
    use std::time::Duration;

    /// The most the disk keeps.
    const DISK_BYTES: u64 = 1 << 30;
    /// The disk is trimmed after this many tiles.
    const TRIM_EVERY: u32 = 16;
    /// A macro stage is kept when it takes this long: its layers are large
    /// beside a tile.
    const SLOW: Duration = Duration::from_secs(1);

    #[derive(Default)]
    struct Queue {
        /// The next to be made first.
        waiting: VecDeque<(Key, Arc<TerrainTiles>)>,
        making: Option<Key>,
        done: BTreeMap<Key, Made>,
        stop: bool,
    }

    #[derive(Default)]
    struct Desk {
        queue: Mutex<Queue>,
        /// A tile was asked for, or made.
        turn: Condvar,
    }

    /// The thread that makes tiles; it ends with the engine, after the
    /// tile it is on.
    pub(super) struct Worker(Arc<Desk>);

    impl Drop for Worker {
        fn drop(&mut self) {
            lock(&self.0.queue).stop = true;
            self.0.turn.notify_all();
        }
    }

    /// The stages kept on the disk: none for a build that does not know its
    /// own sources, whose tiles another's could be taken for.
    fn disk() -> Option<DiskStore> {
        if !og_core::build_identity::registered() {
            return None;
        }
        let dir = match std::env::var("OG_TERRAIN_CACHE") {
            Ok(v) if v == "off" => None,
            Ok(v) if !v.is_empty() => Some(v.into()),
            _ => og_render::user_cache_dir("terrain"),
        }?;
        let stamp = og_core::hash::hash_bytes(og_core::build_identity::sim_abi().as_bytes());
        Some(DiskStore::new(dir, stamp).slow(SLOW))
    }

    fn make(source: &TerrainTiles, key: Key, disk: Option<&mut DiskStore>) -> Made {
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match disk {
            Some(d) => source.tile_kept([key.1, key.2], d),
            None => source.tile([key.1, key.2]),
        }));
        match made {
            Ok(made) => made.map(Arc::new),
            Err(_) => Err(format!("tile {}, {}: its generator panicked", key.1, key.2)),
        }
    }

    impl Worker {
        pub(super) fn new() -> Worker {
            let desk = Arc::new(Desk::default());
            let here = desk.clone();
            std::thread::Builder::new()
                .name("og-tiles".into())
                .spawn(move || {
                    let mut disk = disk();
                    let mut since = 0;
                    loop {
                        let (key, source) = {
                            let mut q = lock(&here.queue);
                            loop {
                                if q.stop {
                                    return;
                                }
                                if let Some(job) = q.waiting.pop_front() {
                                    q.making = Some(job.0);
                                    break job;
                                }
                                q = here.turn.wait(q).unwrap_or_else(|e| e.into_inner());
                            }
                        };
                        let made = og_lanes::background(|| make(&source, key, disk.as_mut()));
                        drop(source);
                        {
                            let mut q = lock(&here.queue);
                            q.making = None;
                            q.done.insert(key, made);
                        }
                        here.turn.notify_all();
                        if let Some(d) = &disk {
                            if since == 0 {
                                d.trim(DISK_BYTES);
                            }
                            since = (since + 1) % TRIM_EVERY;
                        }
                    }
                })
                .expect("a tile thread");
            Worker(desk)
        }

        pub(super) fn ask(&self, key: Key, source: &Arc<TerrainTiles>) {
            let mut q = lock(&self.0.queue);
            if q.making == Some(key)
                || q.done.contains_key(&key)
                || q.waiting.iter().any(|(k, _)| *k == key)
            {
                return;
            }
            q.waiting.push_back((key, source.clone()));
            drop(q);
            self.0.turn.notify_all();
        }

        pub(super) fn take(&self) -> BTreeMap<Key, Made> {
            std::mem::take(&mut lock(&self.0.queue).done)
        }

        /// Tile `key`, asked for and not taken: made next, and waited for.
        pub(super) fn wait(&self, key: Key) -> Made {
            let mut q = lock(&self.0.queue);
            if let Some(at) = q.waiting.iter().position(|(k, _)| *k == key) {
                let job = q.waiting.remove(at).expect("just found");
                q.waiting.push_front(job);
            }
            loop {
                if let Some(made) = q.done.remove(&key) {
                    return made;
                }
                q = self.0.turn.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        }

        pub(super) fn order(&self, nearest: &[Key]) {
            let rank = |k: &Key| nearest.iter().position(|n| n == k);
            let mut q = lock(&self.0.queue);
            // Another stream's keep their places among these.
            let mut own: Vec<_> = (q.waiting.iter())
                .filter(|(k, _)| rank(k).is_some())
                .cloned()
                .collect();
            own.sort_by_key(|(k, _)| rank(k));
            let mut own = own.into_iter();
            for job in &mut q.waiting {
                if rank(&job.0).is_some() {
                    *job = own.next().expect("as many as were taken");
                }
            }
        }

        pub(super) fn retain(&self, asked: &BTreeSet<Key>) {
            lock(&self.0.queue)
                .waiting
                .retain(|(k, _)| asked.contains(k));
        }
    }
}

// ── the tick ────────────────────────────────────────────────────────────────

/// As a tick starts: the tiles due by it are ready.
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    let state = &eng.modules.tiles;
    if state.streams.borrow().is_empty() && lock(&state.asks).tiles.is_empty() {
        return;
    }
    let tick = world.time().tick;
    let (asked, mut waiting) = {
        let asks = lock(&state.asks);
        let asked: BTreeSet<Key> = asks.tiles.keys().copied().collect();
        let waiting: Vec<(Key, Ask)> = asks
            .tiles
            .iter()
            .filter(|(_, a)| a.state == State::Asked)
            .map(|(k, a)| (*k, *a))
            .collect();
        (asked, waiting)
    };
    waiting.sort_by_key(|(_, a)| a.request);
    let mut maker = state.maker.borrow_mut();
    let most = state.streams.borrow().iter().map(|s| s.cache_bytes).max();
    maker.retain(&asked, most.unwrap_or(0) as usize);
    if waiting.is_empty() {
        return;
    }
    let sources: BTreeMap<u64, Arc<TerrainTiles>> = state
        .streams
        .borrow()
        .iter()
        .map(|s| (s.key, s.source.clone()))
        .collect();
    for (key, _) in &waiting {
        if let Some(source) = sources.get(&key.0) {
            maker.ask(*key, source);
        }
    }
    let waits = crate::world::stream::cells::in_session(eng, world)
        || !eng.render.borrow().display.kind.displayed();
    let mut free = cfg!(target_arch = "wasm32");
    for (key, ask) in waiting {
        let due = eng.assets.borrow().uncooked.due(Kind::Tile, ask.request);
        let (failed, wait) = match due {
            Due::Never => continue,
            Due::At(at, ..) if at > tick => continue,
            Due::At(_, ok, _) => (!ok, true),
            Due::Free if ask.due > tick => continue,
            Due::Free => (false, waits),
        };
        // No source: a restored world's, whose game has not opened the
        // stream yet. The tick is due all the same; what it holds is made
        // when it is mounted.
        let source = sources.get(&key.0);
        let made = source.is_some()
            && (maker.done.contains_key(&key) || (!wait && std::mem::take(&mut free)));
        if !wait && !made {
            continue;
        }
        let ok = !failed && source.is_none_or(|s| maker.wait(key, s).is_ok());
        if let Some(a) = lock(&state.asks).tiles.get_mut(&key) {
            a.state = if ok { State::Ready } else { State::Failed };
        }
        eng.assets.borrow_mut().uncooked.complete(Completion {
            kind: Kind::Tile,
            request: ask.request,
            tick,
            ok,
            integrity: String::new(),
        });
    }
}

/// Whether a tile asked for is not ready.
pub(crate) fn busy(eng: &Engine) -> bool {
    let streams = eng.modules.tiles.streams.borrow();
    lock(&eng.modules.tiles.asks)
        .tiles
        .iter()
        .any(|(k, a)| a.state == State::Asked && streams.iter().any(|s| s.key == k.0))
}

// ── the calls ───────────────────────────────────────────────────────────────

/// `og.terrain.stream`.
pub fn og_terrain_stream(world: u32, desc: Option<&[u8]>) -> std::result::Result<u64, String> {
    let eng = engine(world)?;
    let desc = desc.unwrap_or_default();
    let key = og_core::hash::hash_bytes(desc);
    let mut streams = eng.modules.tiles.streams.borrow_mut();
    if let Some(at) = streams.iter().position(|s| s.key == key) {
        return Ok(at as u64 + 1);
    }
    let d: wire::TerrainStreamDesc = wire::decode(Some(desc), "desc")?;
    streams.push(Stream {
        key,
        radius: d.radius,
        delay: d.delay_ticks,
        cache_bytes: d.cache_bytes,
        source: Arc::new(TerrainTiles::new(d.terrain, d.heights, d.preserve, d.halo)?),
    });
    Ok(streams.len() as u64)
}

/// `og.terrain.streamTiles`.
pub fn og_terrain_stream_tiles(
    world: u32,
    stream: f64,
    resident: &[u8],
    centres: &[u8],
    budget: u32,
) -> std::result::Result<wire::TerrainChanges, String> {
    let eng = engine(world)?;
    let tick = crate::host::platform::tick_now(world)?;
    let resident: Vec<wire::TileAddress> = wire::decode(Some(resident), "resident")?;
    let centres: Vec<wire::TileAddress> = wire::decode(Some(centres), "centres")?;
    let state = &eng.modules.tiles;
    let (stream, source, radius, delay) = {
        let streams = state.streams.borrow();
        let s = (stream as usize)
            .checked_sub(1)
            .and_then(|i| streams.get(i))
            .ok_or_else(|| {
                format!("{stream} is not a stream og.terrain.stream opened on this world")
            })?;
        (s.key, s.source.clone(), s.radius, s.delay)
    };
    let ([west, north], [across, down]) = source.tiles();
    // Its last tiles; `TerrainTiles::new` checked they are whole numbers.
    let (east, south) = (west + (across - 1) as i32, north + (down - 1) as i32);
    if budget == 0 {
        return Err("budget is 0: at least one tile".into());
    }
    let mut live = BTreeSet::new();
    for t in resident.iter().chain(&centres) {
        if !(west..=east).contains(&t.x) || !(north..=south).contains(&t.z) {
            return Err(format!(
                "tile [{}, {}] is outside the world's [{west}, {north}] to [{east}, {south}]",
                t.x, t.z
            ));
        }
    }
    for t in &resident {
        if !live.insert((t.x, t.z)) {
            return Err(format!("tile [{}, {}] is resident twice", t.x, t.z));
        }
    }
    let released = resident
        .into_iter()
        .filter(|t| {
            !centres
                .iter()
                .any(|c| t.x.abs_diff(c.x) <= radius && t.z.abs_diff(c.z) <= radius)
        })
        .collect();
    // Each missing tile with its squared distance to the nearest centre.
    let mut far: BTreeMap<(i32, i32), u32> = BTreeMap::new();
    for c in &centres {
        let reach = radius as i32;
        for j in (c.z - reach).max(north)..=(c.z + reach).min(south) {
            for i in (c.x - reach).max(west)..=(c.x + reach).min(east) {
                if !live.contains(&(i, j)) {
                    let d = i.abs_diff(c.x).pow(2) + j.abs_diff(c.z).pow(2);
                    let least = far.entry((i, j)).or_insert(d);
                    *least = d.min(*least);
                }
            }
        }
    }
    let mut missing: Vec<(i32, i32)> = far.keys().copied().collect();
    // Nearest first, then by row and column.
    missing.sort_by_key(|t| (far[t], t.1, t.0));
    let asks = lock(&state.asks).clone();
    let mut loaded = Vec::new();
    for &(i, j) in &missing {
        if loaded.len() == budget as usize {
            break;
        }
        let key = (stream, i, j);
        match asks.tiles.get(&key).map(|a| a.state) {
            // Ready before a restore and not held here is made again now.
            Some(State::Ready) => {
                let tile = state.maker.borrow_mut().wait(key, &source)?;
                loaded.push(wire::ResidentTile {
                    x: i,
                    z: j,
                    data: (*tile).clone(),
                });
            }
            Some(State::Failed) => {
                state.maker.borrow_mut().wait(key, &source)?;
                return Err(format!("tile [{i}, {j}] failed in the recorded run"));
            }
            _ => {}
        }
    }
    let pending = (missing.len() - loaded.len()) as u32;
    let nearest: Vec<Key> = missing.iter().map(|&(i, j)| (stream, i, j)).collect();
    state.maker.borrow().order(&nearest);
    // A tile mounted or out of every square is no longer asked for.
    let wanted: BTreeSet<(i32, i32)> = missing.iter().copied().collect();
    let gone: Vec<Key> = asks
        .tiles
        .keys()
        .filter(|k| k.0 == stream && !wanted.contains(&(k.1, k.2)))
        .copied()
        .collect();
    let new: Vec<Key> = nearest
        .into_iter()
        .filter(|k| !asks.tiles.contains_key(k))
        .collect();
    if !gone.is_empty() || !new.is_empty() {
        write(&eng, gone, new, tick + u64::from(delay))?;
    }
    Ok(wire::TerrainChanges {
        loaded,
        released,
        pending,
    })
}

/// The world no longer asks for `gone` and asks for `new`, due at `due`:
/// now between ticks, as the system returns inside one.
fn write(eng: &Engine, gone: Vec<Key>, new: Vec<Key>, due: u64) -> std::result::Result<(), String> {
    let put = move |eng: &Engine, world: &mut World| {
        attach(eng, world)?;
        let mut asks = lock(&eng.modules.tiles.asks);
        for key in &gone {
            asks.tiles.remove(key);
        }
        for key in new {
            if asks.tiles.contains_key(&key) {
                continue;
            }
            let request = asks.next;
            asks.next += 1;
            asks.tiles.insert(
                key,
                Ask {
                    request,
                    due,
                    state: State::Asked,
                },
            );
        }
        Ok(())
    };
    let Some(f) = running(eng.id) else {
        return put(eng, &mut *eng.world()?);
    };
    let id = eng.id;
    // SAFETY: the frame is published while its system runs.
    unsafe { f.ctx() }.defer(move |world| {
        let Ok(eng) = engine(id) else {
            return Ok(());
        };
        put(&eng, world).map_err(|e: String| Error::new(ErrorKind::Invalid, e))
    });
    Ok(())
}
