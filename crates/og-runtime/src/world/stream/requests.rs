//! The `og.stream` state block: the streaming groups the game asked for
//! (og.stream.request until og.stream.release; og.scene.preload's, until
//! og.scene.release), by name. World state: a snapshot, a save, the hash
//! and a rollback carry it, and a restore puts it back, so a restored
//! world asks for what a fresh run that reached it asks for.
//!
//! The block is added the first time a game asks for a group (a restore
//! of a save that holds it adds it first: `registry::LAZY_BLOCKS`), so a
//! world that never asks keeps its hash; a restore of a snapshot without it
//! removes it (`StateBlock::lazy`). Inside a system a request is
//! queued and written as the system returns; a read-only callback cannot
//! make one.

use crate::engine::{Engine, running};
use og_core::block_form::BlockForm;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Error, ErrorKind, Result};
use og_ecs::World;
use std::any::Any;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// The block's name in snapshots.
pub(crate) const BLOCK: &str = "og.stream";

/// The groups asked for, shared by the engine and its world's block.
pub(crate) type Shared = Arc<Mutex<BTreeSet<String>>>;

fn lock(s: &Shared) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
    s.lock().unwrap_or_else(|p| p.into_inner())
}

struct Block(Shared);

fn encode(groups: &BTreeSet<String>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = ByteWriter::new(&mut out);
    w.u32(groups.len() as u32);
    for g in groups {
        w.str(g);
    }
    out
}

fn decode(bytes: &[u8]) -> Result<BTreeSet<String>> {
    let mut r = ByteReader::new(bytes, BLOCK);
    let mut out = BTreeSet::new();
    for _ in 0..r.u32()? {
        out.insert(r.string()?);
    }
    if !r.is_done() {
        return Err(Error::new(
            ErrorKind::Parse,
            format!("{BLOCK} has bytes after its end"),
        ));
    }
    Ok(out)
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
            .and_then(|d| d.downcast::<BTreeSet<String>>().ok())
            .map(|s| *s)
            .unwrap_or_default();
    }

    /// Group names only.
    fn form(&self, _bytes: &[u8]) -> Result<BlockForm> {
        Ok(BlockForm::Global)
    }

    /// No world positions.
    fn shift(&mut self, _shift: &og_ecs::Shift) {}
}

/// Adds the block to `world` if it has none (`registry::LAZY_BLOCKS`).
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    let _ = attach(eng, world);
}

fn attach(eng: &Engine, world: &mut World) -> std::result::Result<(), String> {
    let shared = eng.modules.stream.requests.clone();
    match world.add_state_block(BLOCK, Box::new(Block(shared))) {
        Err(e) if !e.reason().contains("already added") => Err(e.reason().to_string()),
        _ => Ok(()),
    }
}

/// Whether the game asks for `group`.
pub(crate) fn asked(eng: &Engine, group: &str) -> bool {
    lock(&eng.modules.stream.requests).contains(group)
}

/// The groups the game asks for.
pub(crate) fn all(eng: &Engine) -> BTreeSet<String> {
    lock(&eng.modules.stream.requests).clone()
}

/// The game asks for `group` (`on`) or stops asking: written now between
/// ticks, as the system returns inside one.
pub(crate) fn set(eng: &Engine, group: &str, on: bool) -> std::result::Result<(), String> {
    let Some(f) = running(eng.id) else {
        return write(eng, &mut *eng.world()?, group, on);
    };
    let (id, group) = (eng.id, group.to_string());
    // SAFETY: the frame is published while its system runs.
    unsafe { f.ctx() }.defer(move |world| {
        let Ok(eng) = crate::engine::engine(id) else {
            return Ok(());
        };
        write(&eng, world, &group, on).map_err(|e| Error::new(ErrorKind::Invalid, e))
    });
    Ok(())
}

fn write(
    eng: &Engine,
    world: &mut World,
    group: &str,
    on: bool,
) -> std::result::Result<(), String> {
    // Releasing what was never asked for adds nothing to the world.
    if !on && !asked(eng, group) {
        return Ok(());
    }
    attach(eng, world)?;
    let mut asked = lock(&eng.modules.stream.requests);
    if on {
        asked.insert(group.to_string());
    } else {
        asked.remove(group);
    }
    Ok(())
}
