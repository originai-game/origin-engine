//! Buildings made beside the simulation (IDL `procgen`: `buildingLater`):
//! asked for, due, journaled, saved and rolled back as a streamed world's
//! tiles are (`making.rs`, `tiles.rs`). One is named by its desc, hashed:
//! the desc itself is not world state, and a restored world's game hands it
//! over again when it asks again.

use crate::engine::{Engine, engine};
use crate::host::wire;
use crate::world::making::{self, Making, State};
use crate::world::uncooked::Kind;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{Result, lock};
use og_ecs::World;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The block's name in snapshots.
pub(crate) const BLOCK: &str = "og.buildings";

/// The most bytes kept of buildings answered: a rollback answers them again.
const KEPT: usize = 64 << 20;

impl making::Key for u64 {
    fn write(&self, w: &mut ByteWriter<'_>) {
        w.u64(*self);
    }

    fn read(r: &mut ByteReader<'_>) -> Result<u64> {
        r.u64()
    }
}

pub(crate) struct Buildings;

impl Making for Buildings {
    type Key = u64;
    /// Its desc.
    type Source = Arc<[u8]>;
    /// The call's whole answer, so the game's thread only copies it.
    type Made = Vec<u8>;
    const BLOCK: &'static str = BLOCK;
    const KIND: Kind = Kind::Building;

    #[cfg(target_arch = "wasm32")]
    fn make(_: u64, desc: &Self::Source) -> std::result::Result<Vec<u8>, String> {
        build(desc)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn worker() -> making::Worker<u64, Self::Source, making::Made<Self>> {
        making::Worker::new("og-buildings", || {
            |_, desc: &Self::Source| {
                std::panic::catch_unwind(|| build(desc))
                    .unwrap_or_else(|_| Err("the building's generator panicked".into()))
                    .map(Arc::new)
            }
        })
    }

    fn bytes(made: &Vec<u8>) -> usize {
        made.len()
    }
}

fn build(desc: &[u8]) -> std::result::Result<Vec<u8>, String> {
    og_generation::og_procgen_building(Some(desc)).map(|b| wire::encode_result(Ok(Some(b))))
}

#[derive(Default)]
pub(crate) struct ModuleState {
    desk: making::Desk<Buildings>,
    /// The descs of those asked for, by their hash.
    descs: RefCell<BTreeMap<u64, Arc<[u8]>>>,
}

/// Adds the block to `world` if it has none (`registry::LAZY_BLOCKS`).
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    let _ = making::attach(world, &eng.modules.buildings.desk);
}

/// As a tick starts: the buildings due by it are ready.
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    let state = &eng.modules.buildings;
    let mut descs = state.descs.borrow_mut();
    if descs.is_empty() && lock(&state.desk.asks).each.is_empty() {
        return;
    }
    making::before_tick(eng, world, &state.desk, KEPT, |key| descs.get(key).cloned());
    let asks = lock(&state.desk.asks);
    descs.retain(|key, _| asks.each.contains_key(key));
}

/// Whether a building asked for is not ready.
pub(crate) fn busy(eng: &Engine) -> bool {
    let state = &eng.modules.buildings;
    let descs = state.descs.borrow();
    (lock(&state.desk.asks).each.iter())
        .any(|(k, a)| a.state == State::Asked && descs.contains_key(k))
}

/// `og.procgen.buildingLater`: the call's answer, encoded.
pub fn og_procgen_building_later(world: u32, desc: &[u8], delay: u32) -> Vec<u8> {
    later(world, desc, delay).unwrap_or_else(|e| wire::encode_err(&e))
}

fn later(world: u32, desc: &[u8], delay: u32) -> std::result::Result<Vec<u8>, String> {
    let eng = engine(world)?;
    let tick = crate::host::platform::tick_now(world)?;
    let state = &eng.modules.buildings;
    let key = og_core::hash::hash_bytes(desc);
    if tick == 0 {
        // The opening's own (`making.rs`).
        let made = state
            .desk
            .maker
            .borrow_mut()
            .wait(&eng, key, &desc.into())?;
        return Ok((*made).clone());
    }
    (state.descs.borrow_mut().entry(key)).or_insert_with(|| desc.into());
    let asked = lock(&state.desk.asks).each.get(&key).map(|a| a.state);
    let none = || wire::encode_result(Ok(None::<wire::BuildingResult>));
    let recorded = match asked {
        None => {
            making::change(&eng, move |eng, world| {
                let desk = &eng.modules.buildings.desk;
                making::attach(world, desk)?;
                lock(&desk.asks).ask(key, tick + u64::from(delay));
                Ok(())
            })?;
            return Ok(none());
        }
        Some(State::Asked) => return Ok(none()),
        Some(state) => state,
    };
    // Answered: no longer asked for.
    making::change(&eng, move |eng, _| {
        lock(&eng.modules.buildings.desk.asks).each.remove(&key);
        Ok(())
    })?;
    // Ready before a restore and not held here is made again now.
    let made = state
        .desk
        .maker
        .borrow_mut()
        .wait(&eng, key, &desc.into())?;
    if recorded == State::Failed {
        return Err("the building failed in the recorded run".into());
    }
    Ok((*made).clone())
}
