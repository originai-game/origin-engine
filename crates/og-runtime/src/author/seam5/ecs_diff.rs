//! `ChangeTick`-driven incremental ECS diff tracker (strictly outside `StateScope::Sim`).

use og_core::reflect::Schema;
use og_ecs::World;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Maximum historical ticks retained per engine for [`EcsDiffTracker`].
const DIFF_HISTORY_TICKS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EcsDiffParams {
    pub since_tick: u64,
    #[serde(default)]
    pub components: Vec<String>,
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComponentDelta {
    pub entity: String,
    pub component: String,
    pub changed_fields: Vec<String>,
    pub current: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EcsDiffResult {
    pub from_tick: u64,
    pub to_tick: u64,
    pub spawned: Vec<String>,
    pub despawned: Vec<String>,
    pub modified: Vec<ComponentDelta>,
    pub resources_modified: Vec<String>,
    pub truncated: bool,
}

#[derive(Clone, Debug)]
struct TickCheckpoint {
    world_tick: u64,
    change_tick: u64,
    write_clock: u64,
    restores: u64,
    entities: BTreeMap<u64, String>,
    /// Per `(entity_bits, component_name)` packed field values for exact `changed_fields`.
    fields: BTreeMap<(u64, String), Vec<(String, Value)>>,
}

#[derive(Default)]
pub(crate) struct EcsDiffTracker {
    checkpoints: VecDeque<TickCheckpoint>,
}

fn decode_row(schema: &Schema, cols: &[&[u8]], row: usize) -> (Vec<(String, Value)>, Value) {
    let mut pairs = Vec::with_capacity(schema.fields.len());
    let mut obj = Map::with_capacity(schema.fields.len());
    for (idx, field) in schema.fields.iter().enumerate() {
        let size = field.ty.size();
        let Some(col) = cols.get(idx) else { continue };
        if col.len() < (row + 1) * size {
            continue;
        }
        let val = og_net::state::field_json(field, &col[row * size..(row + 1) * size]);
        obj.insert(field.name.clone(), val.clone());
        pairs.push((field.name.clone(), val));
    }
    (pairs, Value::Object(obj))
}

impl EcsDiffTracker {
    pub(crate) fn record(&mut self, world: &World) {
        let world_tick = world.time().tick;
        let change_tick = world.change_tick();
        let write_clock = world.write_clock();
        let restores = world.restores();

        let mut entities = BTreeMap::new();
        for e in world.entities() {
            entities.insert(e.to_bits(), og_probe::Names.id_of(world, e));
        }

        let mut fields = BTreeMap::new();
        for schema in world.schemas() {
            let Ok(id) = world.id_by_name(&schema.name) else {
                continue;
            };
            if world.has_resource_id(id) {
                continue;
            }
            world.scan_component(id, None, None, None, |ents, cols, _| {
                for (row, &e) in ents.iter().enumerate() {
                    let (pairs, _) = decode_row(&schema, cols, row);
                    fields.insert((e.to_bits(), schema.name.clone()), pairs);
                }
            });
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
            restores,
            entities,
            fields,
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
            for (&bits, name) in &cp.entities {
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
            world.scan_component(id, since_change, written_after, None, |ents, cols, rows| {
                let mut visit = |row: usize| {
                    let e = ents[row];
                    let bits = e.to_bits();
                    let (pairs, current) = decode_row(&schema, cols, row);
                    let changed_fields: Vec<String> =
                        match base.and_then(|cp| cp.fields.get(&(bits, schema.name.clone()))) {
                            Some(prev) => pairs
                                .iter()
                                .filter(|(k, v)| {
                                    prev.iter()
                                        .find(|(pk, _)| pk == k)
                                        .is_none_or(|(_, pv)| pv != v)
                                })
                                .map(|(k, _)| k.clone())
                                .collect(),
                            None => pairs.iter().map(|(k, _)| k.clone()).collect(),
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
