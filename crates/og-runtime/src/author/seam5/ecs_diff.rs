//! `ChangeTick`-driven incremental ECS diff tracker (strictly outside `StateScope::Sim`).
//!
//! Checkpoints store structural-gated entity maps and raw contiguous column byte
//! copies (`Arc`-shared across unchanged ticks) so per-tick recording does zero
//! JSON or per-entity heap allocations; JSON projection runs lazily in [`EcsDiffTracker::diff`].

use og_core::IdMap;
use og_core::reflect::Schema;
use og_ecs::{SchemaId, World};
pub(crate) use og_probe::protocol::{ComponentDelta, EcsDiffParams, EcsDiffResult};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// Maximum historical ticks retained per engine for [`EcsDiffTracker`].
const DIFF_HISTORY_TICKS: usize = 64;

#[derive(Clone, Debug)]
struct ArchetypeSnap {
    entities: Vec<u64>,
    columns: Vec<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
struct ComponentSnap {
    archetypes: Vec<ArchetypeSnap>,
}

impl ComponentSnap {
    fn index(&self) -> IdMap<u64, (usize, usize)> {
        let mut map = IdMap::new();
        for (ai, arch) in self.archetypes.iter().enumerate() {
            for (row, &bits) in arch.entities.iter().enumerate() {
                map.insert(bits, (ai, row));
            }
        }
        map
    }
}

#[derive(Clone, Debug)]
struct TickCheckpoint {
    world_tick: u64,
    change_tick: u64,
    write_clock: u64,
    structural: u64,
    restores: u64,
    entities: Arc<BTreeMap<u64, String>>,
    /// Per `SchemaId` raw column snapshot (`Arc`-shared when unchanged since prior tick).
    components: IdMap<u32, Arc<ComponentSnap>>,
}

#[derive(Default)]
pub(crate) struct EcsDiffTracker {
    checkpoints: VecDeque<TickCheckpoint>,
}

fn decode_row_json(schema: &Schema, cols: &[&[u8]], row: usize) -> Value {
    let mut obj = Map::with_capacity(schema.fields.len());
    for (idx, field) in schema.fields.iter().enumerate() {
        let size = field.ty.size();
        let Some(col) = cols.get(idx) else { continue };
        if col.len() < (row + 1) * size {
            continue;
        }
        let val = og_net::state::field_json(field, &col[row * size..(row + 1) * size]);
        obj.insert(field.name.clone(), val);
    }
    Value::Object(obj)
}

impl EcsDiffTracker {
    pub(crate) fn record(&mut self, world: &World) {
        let world_tick = world.time().tick;
        let change_tick = world.change_tick();
        let write_clock = world.write_clock();
        let structural = world.structural_changes();
        let restores = world.restores();

        let prev = self.checkpoints.back();
        let same_epoch = prev.is_some_and(|p| p.restores == restores);
        let same_structure = same_epoch && prev.is_some_and(|p| p.structural == structural);

        let entities = if same_structure {
            prev.unwrap().entities.clone()
        } else {
            let mut map = BTreeMap::new();
            for e in world.entities() {
                map.insert(e.to_bits(), og_probe::Names.id_of(world, e));
            }
            Arc::new(map)
        };

        let mut components = IdMap::new();
        let prev_clock = prev.filter(|_| same_epoch).map(|p| p.write_clock);

        for raw_id in 0..world.type_count() as u32 {
            let id = SchemaId::from_index(raw_id);
            if world.has_resource_id(id) {
                continue;
            }
            if let (true, Some(p), Some(clock)) = (same_structure, prev, prev_clock) {
                let mut dirty = false;
                world.scan_component(id, None, Some(clock), None, |_, _, _| {
                    dirty = true;
                });
                if !dirty {
                    if let Some(existing) = p.components.get(&raw_id) {
                        components.insert(raw_id, existing.clone());
                    }
                    continue;
                }
            }
            let mut archetypes = Vec::new();
            world.scan_component(id, None, None, None, |ents, cols, _| {
                if ents.is_empty() {
                    return;
                }
                archetypes.push(ArchetypeSnap {
                    entities: ents.iter().map(|e| e.to_bits()).collect(),
                    columns: cols.iter().map(|c| c.to_vec()).collect(),
                });
            });
            if !archetypes.is_empty() {
                components.insert(raw_id, Arc::new(ComponentSnap { archetypes }));
            }
        }

        if self
            .checkpoints
            .back()
            .is_some_and(|c| c.world_tick == world_tick)
        {
            self.checkpoints.pop_back();
        }
        self.checkpoints.push_back(TickCheckpoint {
            world_tick,
            change_tick,
            write_clock,
            structural,
            restores,
            entities,
            components,
        });
        while self.checkpoints.len() > DIFF_HISTORY_TICKS {
            self.checkpoints.pop_front();
        }
    }

    pub(crate) fn diff(&self, world: &World, params: &EcsDiffParams) -> EcsDiffResult {
        let to_tick = world.time().tick;
        let limit = params.limit.unwrap_or(256).clamp(1, 4_096) as usize;
        let filter: BTreeSet<&str> = params.components.iter().map(String::as_str).collect();
        let base = self
            .checkpoints
            .iter()
            .rev()
            .find(|c| c.world_tick <= params.since_tick);

        let mut current_entities = BTreeMap::new();
        for e in world.entities() {
            current_entities.insert(e.to_bits(), og_probe::Names.id_of(world, e));
        }

        let mut spawned = Vec::new();
        let mut despawned = Vec::new();
        if let Some(cp) = base {
            for (&bits, name) in &current_entities {
                if !cp.entities.contains_key(&bits) {
                    spawned.push(name.clone());
                }
            }
            for (&bits, name) in cp.entities.as_ref() {
                if !current_entities.contains_key(&bits) {
                    despawned.push(name.clone());
                }
            }
        }

        let restored = base.is_some_and(|cp| cp.restores != world.restores());
        let since_change = base.filter(|_| !restored).map(|cp| cp.change_tick);
        let written_after = base.filter(|_| !restored).map(|cp| cp.write_clock);

        let mut modified = Vec::new();
        let mut resources_modified = Vec::new();
        let mut truncated = false;

        for schema in world.schemas() {
            if !filter.is_empty() && !filter.contains(schema.name.as_str()) {
                continue;
            }
            let Ok(id) = world.id_by_name(&schema.name) else {
                continue;
            };
            if world.has_resource_id(id) {
                let changed = match written_after {
                    Some(w) => world.resource_written(id).is_some_and(|at| at > w),
                    None => true,
                };
                if changed {
                    resources_modified.push(schema.name.clone());
                }
                continue;
            }
            let prev_snap = base.and_then(|cp| cp.components.get(&id.index()));
            let prev_index = prev_snap.map(|s| s.index());
            world.scan_component(id, since_change, written_after, None, |ents, cols, rows| {
                let mut visit = |row: usize| {
                    let e = ents[row];
                    let bits = e.to_bits();
                    let changed_fields: Vec<String> = match (prev_snap, &prev_index) {
                        (Some(snap), Some(idx_map)) => match idx_map.get(&bits) {
                            Some(&(ai, prow)) => {
                                let parch = &snap.archetypes[ai];
                                schema
                                    .fields
                                    .iter()
                                    .enumerate()
                                    .filter(|&(fi, field)| {
                                        let size = field.ty.size();
                                        let cur = cols
                                            .get(fi)
                                            .and_then(|c| c.get(row * size..(row + 1) * size));
                                        let old = parch
                                            .columns
                                            .get(fi)
                                            .and_then(|c| c.get(prow * size..(prow + 1) * size));
                                        cur != old
                                    })
                                    .map(|(_, field)| field.name.clone())
                                    .collect()
                            }
                            None => schema.fields.iter().map(|f| f.name.clone()).collect(),
                        },
                        _ => schema.fields.iter().map(|f| f.name.clone()).collect(),
                    };
                    if base.is_some()
                        && changed_fields.is_empty()
                        && base.is_some_and(|cp| cp.entities.contains_key(&bits))
                    {
                        return;
                    }
                    if modified.len() >= limit {
                        truncated = true;
                        return;
                    }
                    let current = decode_row_json(&schema, cols, row);
                    modified.push(ComponentDelta {
                        entity: og_probe::Names.id_of(world, e),
                        component: schema.name.clone(),
                        changed_fields,
                        current,
                    });
                };
                match rows {
                    Some(rows) => {
                        for &r in rows {
                            visit(r as usize);
                        }
                    }
                    None => {
                        for r in 0..ents.len() {
                            visit(r);
                        }
                    }
                }
            });
        }

        EcsDiffResult {
            from_tick: base.map_or(params.since_tick, |cp| cp.world_tick),
            to_tick,
            spawned,
            despawned,
            modified,
            resources_modified,
            truncated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::Reflect;
    use og_ecs::WorldDesc;
    use serde_json::json;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
    #[reflect(name = "test.Health")]
    struct Health {
        hp: f32,
        max: f32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
    #[reflect(name = "test.Score")]
    struct Score {
        points: u32,
    }

    #[test]
    fn ecs_diff_tracks_spawn_despawn_modify_and_resource_changes() {
        let mut world = World::new(&WorldDesc::default()).expect("world");
        world.register::<Health>().unwrap();
        world.register::<Score>().unwrap();
        world.insert_resource(Score { points: 0 }).unwrap();
        let a = world
            .spawn((Health {
                hp: 100.0,
                max: 100.0,
            },))
            .unwrap();
        world.set_name(a, "hero").unwrap();
        let b = world
            .spawn((Health {
                hp: 50.0,
                max: 50.0,
            },))
            .unwrap();
        world.set_name(b, "goblin").unwrap();

        let mut tracker = EcsDiffTracker::default();
        tracker.record(&world);
        let baseline_tick = world.time().tick;

        world
            .insert(
                a,
                Health {
                    hp: 75.0,
                    max: 100.0,
                },
            )
            .unwrap();
        world.despawn(b).unwrap();
        let c = world
            .spawn((Health {
                hp: 80.0,
                max: 80.0,
            },))
            .unwrap();
        world.set_name(c, "orc").unwrap();
        world.resource_mut::<Score>().unwrap().points = 10;
        world.step().unwrap();

        let res = tracker.diff(
            &world,
            &EcsDiffParams {
                since_tick: baseline_tick,
                components: vec![],
                limit: Some(64),
            },
        );
        assert_eq!(res.from_tick, baseline_tick);
        assert_eq!(res.to_tick, baseline_tick + 1);
        assert_eq!(res.spawned, vec!["orc".to_string()]);
        assert_eq!(res.despawned, vec!["goblin".to_string()]);
        assert!(res.resources_modified.iter().any(|r| r == "test.Score"));
        let hero_delta = res
            .modified
            .iter()
            .find(|d| d.entity == "hero" && d.component == "test.Health")
            .expect("hero Health delta");
        assert_eq!(hero_delta.changed_fields, vec!["hp".to_string()]);
        assert_eq!(hero_delta.current["hp"], json!(75.0));
    }
}
