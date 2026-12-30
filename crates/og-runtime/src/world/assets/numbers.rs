//! The numbers a tick gives the assets it makes: the `og.assets` state
//! block.
//!
//! A handle a system makes goes into the world, so it must be the same on
//! every peer and in a tick that runs again. It is counted by the world:
//! one count for every kind, from [`TICKS`], which a snapshot, a save, the
//! hash and a rollback carry. What a process loaded, and when, does not
//! move it. An asset made outside a tick (a loading screen's, a page's)
//! keeps its place among those loaded ([`Slots`](super::Slots)).
//!
//! The block is added as the first system that makes an asset returns
//! (`World::assembled`), so a world whose ticks make none keeps its hash.
//!
//! What was made under each number is this process's ([`Made`]). A tick that
//! runs again keeps an asset it made before if it makes the same one and no
//! tick changed it since, and else makes it anew in its place ([`place`]).
//! What a tick rewrote of an asset goes back with the tick ([`rewound`]).
//! One it no longer makes goes once that tick is final, and so does one the
//! game destroys while ticks may run again ([`sweep`], [`later`]).

use super::slots::TICKS;
use crate::engine::{Engine, running};
use crate::host::codec::Layout;
use og_core::block_form::BlockForm;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Error, ErrorKind};
use og_ecs::World;
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// The block's name in snapshots.
pub(crate) const BLOCK: &str = "og.assets";

/// How many assets the world's ticks made, shared by the engine and its
/// world's block.
pub(crate) type Count = Arc<AtomicU32>;

struct Block(Count);

impl og_ecs::StateBlock for Block {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut out = Vec::new();
        ByteWriter::new(&mut out).u32(self.0.load(Ordering::Relaxed));
        writer
            .write_all(&out)
            .map_err(|e| Error::new(ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        let mut r = ByteReader::new(bytes, BLOCK);
        let count = r.u32()?;
        r.finish()?;
        Ok(Box::new(count))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let count = decoded.and_then(|d| d.downcast::<u32>().ok());
        self.0.store(count.map_or(0, |c| *c), Ordering::Relaxed);
    }

    /// A count.
    fn form(&self, _bytes: &[u8]) -> og_core::Result<BlockForm> {
        Ok(BlockForm::Global)
    }

    /// No world positions.
    fn shift(&mut self, _shift: &og_ecs::Shift) {}
}

/// Adds the block to `world` if it has none (`registry::LAZY_BLOCKS`).
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    let _ = world.add_state_block(BLOCK, Box::new(Block(eng.modules.numbers.clone())));
}

/// The kinds of asset numbered so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Geometry,
    Material,
    Target,
    /// A target's depth texture: it goes with its target.
    Depth,
    Terrain,
    Instances,
}

/// One asset a tick made.
struct Asset {
    kind: Kind,
    /// The call that made it and a hash of what it was given.
    name: String,
    /// The tick that made it.
    tick: u64,
    /// A tick changed it since.
    changed: bool,
    /// The world went back to before it was made, and no tick made it again.
    left: bool,
}

/// What a tick rewrote of an asset, as it was.
pub(crate) enum Was {
    Geometry(og_render::MeshData),
    Instances(Arc<og_render::InstanceSet>),
}

impl Was {
    fn kind(&self) -> Kind {
        match self {
            Was::Geometry(_) => Kind::Geometry,
            Was::Instances(_) => Kind::Instances,
        }
    }
}

/// One rewriting at a tick that may run again.
struct Change {
    tick: u64,
    index: usize,
    was: Was,
    /// Whether a tick had changed the asset before.
    changed: bool,
}

/// The assets the world's ticks made that this process holds, by index, and
/// those destroyed at a tick that is not final yet.
#[derive(Default)]
pub(crate) struct Made {
    assets: BTreeMap<usize, Asset>,
    destroyed: Vec<(u64, Kind, usize)>,
    changes: Vec<Change>,
}

/// Where a creation call puts its asset.
pub(crate) enum Place {
    /// It is there: this call made it when its tick ran before.
    Held(usize),
    /// Under this number, or outside a tick as the next one loaded.
    New(Option<usize>),
}

/// The place of the asset `name` the running call makes.
pub(crate) fn place(eng: &Engine, kind: Kind, name: &str) -> Result<Place, String> {
    place_if(eng, kind, name, true)
}

/// [`place`], for an asset made with another: held only if `held`.
pub(crate) fn place_if(eng: &Engine, kind: Kind, name: &str, held: bool) -> Result<Place, String> {
    let Some(index) = next(eng)? else {
        return Ok(Place::New(None));
    };
    let tick = running(eng.id).map_or(0, |f| {
        // SAFETY: the frame is published while its system runs.
        unsafe { f.ctx() }.time().tick
    });
    let before = eng.modules.made.borrow_mut().assets.remove(&index);
    let held = held
        && before
            .as_ref()
            .is_some_and(|b| b.kind == kind && b.name == name && !b.changed)
        && alive(eng, kind, index);
    if let Some(before) = before.filter(|_| !held) {
        free(eng, before.kind, index);
    }
    let mut made = eng.modules.made.borrow_mut();
    made.destroyed.retain(|&(_, _, i)| held || i != index);
    made.changes.retain(|c| held || c.index != index);
    let asset = Asset {
        kind,
        name: name.to_string(),
        tick,
        changed: false,
        left: false,
    };
    made.assets.insert(index, asset);
    Ok(match held {
        true => Place::Held(index),
        false => Place::New(Some(index)),
    })
}

/// Notes that a tick changed asset `index`: made again, it is made anew. A
/// change made outside a tick (a page's) is none of the world's and stays.
pub(crate) fn changed(eng: &Engine, index: usize) {
    if index < TICKS || running(eng.id).is_none() {
        return;
    }
    if let Some(asset) = eng.modules.made.borrow_mut().assets.get_mut(&index) {
        asset.changed = true;
    }
}

/// Keeps what the running tick is about to rewrite of asset `index`, one it
/// made or not, while that tick may run again.
pub(crate) fn rewriting(eng: &Engine, index: usize, was: impl FnOnce() -> Was) {
    let Some(frame) = running(eng.id) else {
        return;
    };
    if crate::bind::net::final_tick(eng.id).is_none() {
        return;
    }
    let was = was();
    let mut made = eng.modules.made.borrow_mut();
    let changed = made.assets.get(&index).is_some_and(|a| a.changed);
    made.changes.push(Change {
        // SAFETY: the frame is published while its system runs.
        tick: unsafe { frame.ctx() }.time().tick,
        index,
        was,
        changed,
    });
}

/// After a rollback to `tick`, which runs again: what the ticks from it on
/// rewrote is as it was before them.
pub(crate) fn rewound(eng: &Engine, tick: u64) -> Result<(), String> {
    let back: Vec<Change> = {
        let mut made = eng.modules.made.borrow_mut();
        let from = made.changes.partition_point(|c| c.tick < tick);
        made.changes.split_off(from)
    };
    for c in back.into_iter().rev() {
        match c.was {
            Was::Geometry(mesh) => crate::present::geometry::rewrite(eng, c.index, mesh)?,
            Was::Instances(set) => crate::bind::terrain::rewrite_instances(eng, c.index, set)?,
        }
        if let Some(asset) = eng.modules.made.borrow_mut().assets.get_mut(&c.index) {
            asset.changed = c.changed;
        }
    }
    Ok(())
}

/// Whether the world went back to before asset `index` was made, and no
/// tick made it again: what a tick reads must not depend on it.
pub(crate) fn left(eng: &Engine, index: usize) -> bool {
    index >= TICKS
        && (eng.modules.made.borrow().assets)
            .get(&index)
            .is_some_and(|a| a.left)
}

/// After a restore: the assets made past the restored count are left over.
pub(crate) fn restored(eng: &Engine) {
    let end = TICKS + eng.modules.numbers.load(Ordering::Relaxed) as usize;
    for (&i, asset) in &mut eng.modules.made.borrow_mut().assets {
        asset.left = i >= end;
    }
}

/// After a save or a peer's world: warns when a record names an asset a tick
/// made that this process never made (a save loaded into a new process, a
/// player joining late), which draws and collides as nothing.
pub(crate) fn warn_missing(eng: &Engine, world: &World) {
    if eng.modules.numbers.load(Ordering::Relaxed) == 0 {
        return;
    }
    let named = std::cell::Cell::new(0);
    let missing = |v: &serde_json::Value| {
        let Some(h) = v.as_u64() else {
            return false;
        };
        let index = (h & 0xffff_ffff) as usize;
        let missing = h >> 32 != 0
            && index >= TICKS
            && !eng.modules.made.borrow().assets.contains_key(&index);
        if missing {
            named.set(h);
        }
        missing
    };
    let names = |layout: &Layout, row: &serde_json::Value| {
        layout.fields.iter().any(|f| {
            use crate::host::codec::Kind;
            if !matches!(f.kind, Kind::Geometry | Kind::Material | Kind::Asset) {
                return false;
            }
            let value = &row[&f.name];
            value
                .as_array()
                .map_or_else(|| missing(value), |vs| vs.iter().any(missing))
        })
    };
    let found = super::naming(eng, world, &names);
    if let Some(super::Naming::Live(record) | super::Naming::Kept(record)) = found {
        eng.state.borrow_mut().log.push(serde_json::json!({
            "tick": world.time().tick, "warning": true,
            "text": format!(
                "a restored {record} names asset {}, which a system made in the process that saved it and this one never made: it draws and collides as nothing until the game makes another",
                named.get()
            ),
        }));
    }
}

/// Puts off the destroying of asset `index`, which nothing names now, until
/// this tick is final; `false` when no tick runs again, so it goes now.
pub(crate) fn later(eng: &Engine, call: &str, kind: Kind, index: usize) -> Result<bool, String> {
    let mut made = eng.modules.made.borrow_mut();
    if crate::bind::net::final_tick(eng.id).is_none() {
        made.assets.remove(&index);
        return Ok(false);
    }
    if made
        .destroyed
        .iter()
        .any(|&(_, k, i)| (k, i) == (kind, index))
    {
        return Err(format!("{call}: it was destroyed"));
    }
    let tick = eng.world_ref().map_or(0, |w| w.time().tick);
    made.destroyed.push((tick, kind, index));
    Ok(true)
}

/// At a tick boundary: frees what was destroyed at a tick now final, unless
/// something names it again, and what a tick now final made only in a run
/// that was taken back. Without a session no tick is ever final: what a
/// loaded save left over stays until its number is taken, so a later save
/// of the same run still finds it.
pub(crate) fn sweep(eng: &Engine) {
    let last = crate::bind::net::final_tick(eng.id);
    let due: Vec<(Kind, usize, bool)> = {
        let mut made = eng.modules.made.borrow_mut();
        let made = &mut *made;
        // Its last tick is the final one's: a tick below it never runs again.
        made.changes.retain(|c| last.is_some_and(|l| c.tick >= l));
        let left = last.is_some() && made.assets.values().any(|a| a.left);
        if made.destroyed.is_empty() && !left {
            return;
        }
        let over = |tick: u64| last.is_none_or(|l| l >= tick);
        let destroyed = made.destroyed.iter().filter(|d| over(d.0));
        let mut due: Vec<_> = destroyed.map(|&(_, k, i)| (k, i, true)).collect();
        made.destroyed.retain(|d| !over(d.0));
        if let Some(last) = last {
            let left = (made.assets.iter()).filter(|(_, a)| a.left && last > a.tick);
            due.extend(left.map(|(&i, a)| (a.kind, i, false)));
        }
        due
    };
    for (kind, index, destroyed) in due {
        if destroyed && (!alive(eng, kind, index) || refuse(eng, kind, index).is_err()) {
            continue;
        }
        {
            let mut made = eng.modules.made.borrow_mut();
            made.assets.remove(&index);
            made.changes
                .retain(|c| (c.was.kind(), c.index) != (kind, index));
        }
        free(eng, kind, index);
    }
}

/// Whether asset `index` is there.
fn alive(eng: &Engine, kind: Kind, index: usize) -> bool {
    let rs = eng.render.try_borrow_frame().expect("render state");
    let scene = crate::present::extract::inputs(&rs.scene, &rs.backend, &rs.pending_frame);
    match kind {
        Kind::Geometry => (rs.geometries.get(index)).is_some_and(|m| scene.contains_mesh(*m)),
        Kind::Material => {
            rs.deferred_materials.iter().any(|(i, _)| *i == index)
                || rs
                    .materials
                    .get(index)
                    .is_some_and(|m| scene.contains_material(*m))
        }
        Kind::Target => rs.views.targets.get(index).is_some_and(Option::is_some),
        Kind::Depth => rs.textures.get(index).is_some(),
        Kind::Terrain => rs.terrain.loaded.get(index).is_some(),
        Kind::Instances => (rs.terrain.instance_sets.get(index)).is_some_and(Option::is_some),
    }
}

/// Refuses while a record names asset `index`.
fn refuse(eng: &Engine, kind: Kind, index: usize) -> Result<(), String> {
    match kind {
        Kind::Geometry => crate::present::geometry::refuse(eng, index),
        Kind::Material => crate::host::api::refuse_material(eng, index),
        Kind::Target => crate::present::views::refuse(eng, index),
        Kind::Depth => Ok(()),
        Kind::Terrain => crate::bind::terrain::refuse(eng, index),
        Kind::Instances => crate::bind::terrain::refuse_instances(eng, index),
    }
}

/// Frees asset `index` with everything kept by its handle.
fn free(eng: &Engine, kind: Kind, index: usize) {
    if !alive(eng, kind, index) {
        return;
    }
    match kind {
        Kind::Geometry => crate::present::geometry::free(eng, index),
        Kind::Material => crate::host::api::free_material(eng, index),
        Kind::Target => crate::present::views::free(eng, index),
        Kind::Depth => {}
        Kind::Terrain => crate::bind::terrain::free(eng, index, false),
        Kind::Instances => crate::bind::terrain::free_instances(eng, index),
    }
    eng.assets.borrow_mut().made.remove(&super::handle(index));
}

/// The index of the asset the running system makes next; none outside one.
fn next(eng: &Engine) -> Result<Option<usize>, String> {
    let Some(frame) = running(eng.id) else {
        return Ok(None);
    };
    let n = eng.modules.numbers.fetch_add(1, Ordering::Relaxed);
    if n == 0 {
        let id = eng.id;
        // SAFETY: the frame is published while its system runs.
        unsafe { frame.ctx() }.defer(move |world| {
            if let Ok(eng) = crate::engine::engine(id) {
                add_block(&eng, world);
            }
            Ok(())
        });
    }
    let index = TICKS + n as usize;
    if index > u32::MAX as usize {
        return Err(format!("a world's ticks make at most {TICKS} assets"));
    }
    Ok(Some(index))
}
