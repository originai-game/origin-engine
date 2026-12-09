//! `og replay`'s members (packages/engine/src/node/replay.ts), development
//! only:
//!
//! - `og_node_replay_hash`: the world's portable hash within a supplied
//!   type/field table, or its own table when passed null;
//! - `og_node_replay_diff`: what differs between a recorded save
//!   (`og-save:2:...`, local) and the world now (remote): og-net's
//!   `state::diff`;
//! - `og_node_restart_diff`: og-net's `state::restart_diff` of a fresh
//!   start's save (start) against the world now, within an ignore table,
//!   each module block in its per-entity form and registry handles by
//!   what they name, for `og run --restart-at`.

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use crate::wire::EnvScope;
use napi::Env;
use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;
use og_api::wire::{
    self, NativeReplayDiff, NativeReplayEntities, NativeReplayHash, NativeRestartDiff,
    NativeRestartEntities,
};
use og_net::Snapshot;
use og_net::state::{Ignore, diff, restart_diff, restart_kept};
use std::collections::BTreeMap;

fn world(engine: u32) -> Result<Snapshot, String> {
    Snapshot::decode(&og_runtime::world_snapshot_bytes(engine)?)
}

fn hash(
    engine: u32,
    table: Option<BTreeMap<String, Vec<String>>>,
) -> Result<NativeReplayHash, String> {
    let snapshot = world(engine)?;
    let discover = table.is_none();
    let table = table.unwrap_or_else(|| snapshot.portable_table());
    Ok(NativeReplayHash {
        hash: format!("{:016x}", snapshot.portable_hash(&table)),
        table: discover.then_some(table),
    })
}

/// OGWire Result<NativeReplayHash>; `table` is an OGWire optional type/field map.
#[napi(js_name = "og_node_replay_hash")]
pub fn og_node_replay_hash(env: Env, engine: u32, table: Uint8Array) -> Uint8Array {
    let _env = EnvScope::enter(&env);
    wire::encode_result(
        wire::decode(Some(table.as_ref()), "table").and_then(|table| hash(engine, table)),
    )
    .into()
}

/// og-net's diff of a recorded save (local) against the world (remote).
#[napi(js_name = "og_node_replay_diff")]
pub fn og_node_replay_diff(env: Env, engine: u32, save_text: String) -> Uint8Array {
    let _env = EnvScope::enter(&env);
    let diffed = og_runtime::save_snapshot_bytes(&save_text)
        .and_then(|b| Snapshot::decode(&b))
        .and_then(|recorded| Ok(diff(&recorded, &world(engine)?)))
        .map(|d| NativeReplayDiff {
            differs: d.differs,
            components: d.components.into_iter().map(Into::into).collect(),
            entities: NativeReplayEntities {
                only_local: d.only_local,
                only_remote: d.only_remote,
            },
            resources: d.resources.into_iter().map(Into::into).collect(),
            events: d.events.into_iter().map(Into::into).collect(),
            blocks: d.blocks.into_iter().map(Into::into).collect(),
            allocator: d.allocator,
            truncated: d.truncated as u32,
        });
    wire::encode_result(diffed).into()
}

/// og-net's structural restart diff of a fresh start's save against the
/// world, leaving out `ignore` (`{type: [field, ...]}`, `[]` the whole
/// type, the engine's own) and the game's `keep` (`["Type.field", ...]`,
/// the progress it carries across a restart, which must exist), each kept
/// field reported under `kept` with its start and restart values.
#[napi(js_name = "og_node_restart_diff")]
pub fn og_node_restart_diff(
    env: Env,
    engine: u32,
    save_text: String,
    ignore: Uint8Array,
    keep: Uint8Array,
) -> Uint8Array {
    let _env = EnvScope::enter(&env);
    let diffed = wire::decode::<Ignore>(Some(ignore.as_ref()), "ignore")
        .and_then(|ignore| {
            let keep = wire::decode::<Vec<String>>(Some(keep.as_ref()), "keep")?;
            Ok((ignore, keep))
        })
        .and_then(|(mut ignore, keep)| {
            let mut start = Snapshot::decode(&og_runtime::save_snapshot_bytes(&save_text)?)?;
            let mut now = world(engine)?;
            // A snapshot carries no units or defaults: the stamps on the clock
            // are named here, so each reads from its own world's clock.
            let stamps = og_runtime::world_clock_fields(engine);
            for s in [&mut start, &mut now] {
                for t in &mut s.types {
                    for f in &mut t.schema.fields {
                        if let Some((_, g)) = stamps
                            .iter()
                            .find(|(ty, g)| *ty == t.name && g.name == f.name && g.ty == f.ty)
                        {
                            f.unit = g.unit.clone();
                            f.default = g.default.clone();
                        }
                    }
                }
            }
            let (kept_ignore, kept) = restart_kept(&start, &now, &keep)?;
            // The queue of an event the input path delivered is input, as og.KeyDown's is.
            for name in og_runtime::world_input_events(engine) {
                ignore.insert(name, Vec::new());
            }
            for (ty, fields) in kept_ignore {
                match ignore.get_mut(&ty) {
                    // An empty list already leaves the whole type out.
                    Some(entry) if entry.is_empty() => {}
                    Some(entry) => entry.extend(fields),
                    None => {
                        ignore.insert(ty, fields);
                    }
                }
            }
            // Each module block read by the world's own block code, by entity.
            let forms = |name: &str, bytes: &[u8]| {
                let blocks = [(name.to_owned(), bytes.to_vec())];
                match og_runtime::world_block_forms(engine, &blocks) {
                    Ok(mut v) => v.pop().flatten(),
                    Err(e) => Some(Err(e)),
                }
            };
            // A handle by what it names, read as its field's column.
            let names = |ty: &str, field: &str, h: u64| {
                og_runtime::world_handle_names(engine, ty, field, h)
            };
            let d = restart_diff(&start, &now, &ignore, &forms, &names);
            Ok(NativeRestartDiff {
                differs: d.differs,
                hash: d.hash,
                start_hash: d.start_hash,
                components: d.components.into_iter().map(Into::into).collect(),
                names: d.names.into_iter().map(Into::into).collect(),
                entities: NativeRestartEntities {
                    missing: d.missing,
                    extra: d.extra,
                },
                resources: d.resources.into_iter().map(Into::into).collect(),
                events: d.events.into_iter().map(Into::into).collect(),
                blocks: d.blocks.into_iter().map(Into::into).collect(),
                records: d.records.into_iter().map(Into::into).collect(),
                unchecked: d.unchecked,
                truncated: d.truncated as u32,
                kept: kept.into_iter().map(Into::into).collect(),
            })
        });
    wire::encode_result(diffed).into()
}
