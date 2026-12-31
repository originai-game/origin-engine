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
//! and made when `streamTiles` mounts them. The first tick's are answered as
//! they are asked for ([`making`]).
//!
//! **Making one** ([`making::Maker`]) is a thread's work, one tile at a time, its
//! parallel stages on a quarter of the cores (`og_lanes::background`). It is
//! kept on the disk with its macro level's slow stages (og-generation's
//! `DiskStore`), stamped
//! with the build of the simulation (`og_core::build_identity::sim_abi`),
//! which covers the generator's sources. The web has neither: it makes a
//! tile as a tick starts, at most one a tick unless it must wait.

use crate::engine::{Engine, engine};
use crate::host::wire;
use crate::world::making::{self, Making, State};
use crate::world::uncooked::Kind;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Result, lock};
use og_ecs::World;
use og_generation::TerrainTiles;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The block's name in snapshots.
pub(crate) const BLOCK: &str = "og.tiles";

/// A tile: its stream's desc, hashed, then its address.
type Key = (u64, i32, i32);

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
    desk: making::Desk<Tiles>,
    streams: RefCell<Vec<Stream>>,
}

// ── the block ───────────────────────────────────────────────────────────────

impl making::Key for Key {
    fn write(&self, w: &mut ByteWriter<'_>) {
        w.u64(self.0);
        w.i32(self.1);
        w.i32(self.2);
    }

    fn read(r: &mut ByteReader<'_>) -> Result<Key> {
        Ok((r.u64()?, r.i32()?, r.i32()?))
    }
}

/// Adds the block to `world` if it has none (`registry::LAZY_BLOCKS`).
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    let _ = making::attach(world, &eng.modules.tiles.desk);
}

// ── making tiles ────────────────────────────────────────────────────────────

/// What `t` takes in memory: its samples, holes, plots and roads.
fn bytes(t: &wire::HeightmapResult) -> usize {
    t.heights.len() * 4
        + t.control.as_ref().map_or(0, Vec::len)
        + t.tracks.as_ref().map_or(0, Vec::len)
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

/// The tiles of the streams this engine opened.
pub(crate) struct Tiles;

impl Making for Tiles {
    type Key = Key;
    type Source = Arc<TerrainTiles>;
    type Made = wire::HeightmapResult;
    const BLOCK: &'static str = BLOCK;
    const KIND: Kind = Kind::Tile;

    #[cfg(target_arch = "wasm32")]
    fn make(key: Key, source: &Self::Source) -> std::result::Result<Self::Made, String> {
        source.tile([key.1, key.2])
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn worker() -> making::Worker<Key, Self::Source, making::Made<Self>> {
        native::worker()
    }

    fn bytes(made: &Self::Made) -> usize {
        bytes(made)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{Arc, Key, TerrainTiles, Tiles};
    use crate::world::making::{Made, Worker};
    use og_generation::DiskStore;
    use std::time::Duration;

    /// The most the disk keeps.
    const DISK_BYTES: u64 = 1 << 30;
    /// The disk is trimmed after this many tiles.
    const TRIM_EVERY: u32 = 16;
    /// A macro stage is kept when it takes this long: its layers are large
    /// beside a tile.
    const SLOW: Duration = Duration::from_secs(1);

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

    fn make(source: &TerrainTiles, key: Key, disk: Option<&mut DiskStore>) -> Made<Tiles> {
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match disk {
            Some(d) => source.tile_kept([key.1, key.2], d),
            None => source.tile([key.1, key.2]),
        }));
        match made {
            Ok(made) => made.map(Arc::new),
            Err(_) => Err(format!("tile {}, {}: its generator panicked", key.1, key.2)),
        }
    }

    /// The thread that makes tiles.
    pub(super) fn worker() -> Worker<Key, Arc<TerrainTiles>, Made<Tiles>> {
        Worker::new("og-tiles", || {
            let mut disk = disk();
            let mut since = 0;
            move |key, source: &Arc<TerrainTiles>| {
                let made = make(source, key, disk.as_mut());
                if let Some(d) = &disk {
                    if since == 0 {
                        d.trim(DISK_BYTES);
                    }
                    since = (since + 1) % TRIM_EVERY;
                }
                made
            }
        })
    }
}

// ── the tick ────────────────────────────────────────────────────────────────

/// As a tick starts: the tiles due by it are ready.
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    let state = &eng.modules.tiles;
    let streams = state.streams.borrow();
    if streams.is_empty() && lock(&state.desk.asks).each.is_empty() {
        return;
    }
    let most = streams.iter().map(|s| s.cache_bytes).max().unwrap_or(0);
    making::before_tick(eng, world, &state.desk, most as usize, |key| {
        (streams.iter().find(|s| s.key == key.0)).map(|s| s.source.clone())
    });
}

/// Whether a tile asked for is not ready.
pub(crate) fn busy(eng: &Engine) -> bool {
    let streams = eng.modules.tiles.streams.borrow();
    lock(&eng.modules.tiles.desk.asks)
        .each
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
    if tick == 0 {
        // All the opening's ground, whatever the budget (`making.rs`).
        let mut maker = state.desk.maker.borrow_mut();
        let mounted = missing.iter().map(|&(x, z)| {
            let tile = maker.wait(&eng, (stream, x, z), &source)?;
            Ok(wire::ResidentTile {
                x,
                z,
                data: (*tile).clone(),
            })
        });
        return Ok(wire::TerrainChanges {
            loaded: mounted.collect::<std::result::Result<_, String>>()?,
            released,
            pending: 0,
        });
    }
    let asks = lock(&state.desk.asks).clone();
    let mut loaded = Vec::new();
    for &(i, j) in &missing {
        if loaded.len() == budget as usize {
            break;
        }
        let key = (stream, i, j);
        match asks.each.get(&key).map(|a| a.state) {
            // Ready before a restore and not held here is made again now.
            Some(State::Ready) => {
                let tile = state.desk.maker.borrow_mut().wait(&eng, key, &source)?;
                loaded.push(wire::ResidentTile {
                    x: i,
                    z: j,
                    data: (*tile).clone(),
                });
            }
            Some(State::Failed) => {
                state.desk.maker.borrow_mut().wait(&eng, key, &source)?;
                return Err(format!("tile [{i}, {j}] failed in the recorded run"));
            }
            _ => {}
        }
    }
    let pending = (missing.len() - loaded.len()) as u32;
    let nearest: Vec<Key> = missing.iter().map(|&(i, j)| (stream, i, j)).collect();
    state.desk.maker.borrow().order(&nearest);
    // A tile mounted or out of every square is no longer asked for.
    let wanted: BTreeSet<(i32, i32)> = missing.iter().copied().collect();
    let gone: Vec<Key> = asks
        .each
        .keys()
        .filter(|k| k.0 == stream && !wanted.contains(&(k.1, k.2)))
        .copied()
        .collect();
    let new: Vec<Key> = nearest
        .into_iter()
        .filter(|k| !asks.each.contains_key(k))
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

/// The world no longer asks for `gone` and asks for `new`, due at `due`.
fn write(eng: &Engine, gone: Vec<Key>, new: Vec<Key>, due: u64) -> std::result::Result<(), String> {
    making::change(eng, move |eng, world| {
        let desk = &eng.modules.tiles.desk;
        making::attach(world, desk)?;
        let mut asks = lock(&desk.asks);
        for key in &gone {
            asks.each.remove(key);
        }
        for key in new {
            asks.ask(key, due);
        }
        Ok(())
    })
}
