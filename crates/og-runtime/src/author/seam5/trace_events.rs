//! Fixed 4,096-entry FIFO causal event ring buffer strictly outside `StateScope::Sim`.

use og_core::Layout;
use og_core::reflect::Schema;
use og_ecs::{Entity, World};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, VecDeque};

/// Maximum buffered ECS events kept per engine in [`TraceEventRing`].
pub(crate) const TRACE_EVENT_CAPACITY: usize = 4_096;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TraceEventEntry {
    pub tick: u64,
    pub seq: u32,
    pub event: String,
    pub entity: Option<String>,
    pub payload: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TraceEventsParams {
    pub since_tick: Option<u64>,
    pub types: Option<Vec<String>>,
    pub entity: Option<String>,
    pub limit: Option<u32>,
    pub clear: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TraceEventsResult {
    pub events: Vec<TraceEventEntry>,
    pub dropped: u64,
}

pub(crate) struct TraceEventRing {
    capacity: usize,
    entries: VecDeque<TraceEventEntry>,
    dropped: u64,
}

impl Default for TraceEventRing {
    fn default() -> Self {
        Self::with_capacity(TRACE_EVENT_CAPACITY)
    }
}

fn decode_packed_record(schema: &Schema, bytes: &[u8]) -> Value {
    let layout = Layout::of(schema);
    let mut obj = Map::with_capacity(schema.fields.len());
    for (idx, field) in schema.fields.iter().enumerate() {
        let r = layout.range(idx);
        if r.end <= bytes.len() {
            obj.insert(
                field.name.clone(),
                og_net::state::field_json(field, &bytes[r]),
            );
        }
    }
    Value::Object(obj)
}

fn extract_event_entity(world: &World, payload: &Value) -> Option<String> {
    let obj = payload.as_object()?;
    for key in ["entity", "target", "agent", "source", "a"] {
        if let Some(bits) = obj.get(key).and_then(Value::as_u64)
            && bits != 0
        {
            let e = Entity::from_bits(bits);
            if world.is_alive(e) {
                return Some(og_probe::Names.id_of(world, e));
            }
            return Some(bits.to_string());
        }
    }
    None
}

impl TraceEventRing {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: VecDeque::with_capacity(capacity.min(TRACE_EVENT_CAPACITY)),
            dropped: 0,
        }
    }

    pub(crate) fn push(&mut self, entry: TraceEventEntry) {
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
            self.dropped += 1;
        }
        self.entries.push_back(entry);
    }

    /// Mirrors all pending ECS events emitted during the tick that just ended.
    pub(crate) fn mirror_world_events(&mut self, world: &World) {
        let tick = world.time().tick.saturating_sub(1);
        let mut seq = 0u32;
        for schema in world.schemas() {
            let Ok(id) = world.id_by_name(&schema.name) else {
                continue;
            };
            let Ok(items) = world.pending_events_bytes(id) else {
                continue;
            };
            if items.is_empty() {
                continue;
            }
            for bytes in &items {
                let payload = decode_packed_record(&schema, bytes);
                let entity = extract_event_entity(world, &payload);
                self.push(TraceEventEntry {
                    tick,
                    seq,
                    event: schema.name.clone(),
                    entity,
                    payload,
                });
                seq = seq.saturating_add(1);
            }
        }
    }

    pub(crate) fn query(&mut self, params: &TraceEventsParams) -> TraceEventsResult {
        let limit = params
            .limit
            .unwrap_or(256)
            .clamp(1, TRACE_EVENT_CAPACITY as u32) as usize;
        let type_filter: Option<BTreeSet<&str>> = params
            .types
            .as_ref()
            .filter(|t| !t.is_empty())
            .map(|t| t.iter().map(String::as_str).collect());
        let events: Vec<TraceEventEntry> = self
            .entries
            .iter()
            .filter(|e| params.since_tick.is_none_or(|t| e.tick >= t))
            .filter(|e| {
                type_filter
                    .as_ref()
                    .is_none_or(|set| set.contains(e.event.as_str()))
            })
            .filter(|e| {
                params
                    .entity
                    .as_deref()
                    .is_none_or(|target| e.entity.as_deref() == Some(target))
            })
            .take(limit)
            .cloned()
            .collect();
        let dropped = self.dropped;
        if params.clear.unwrap_or(false) {
            self.entries.clear();
            self.dropped = 0;
        }
        TraceEventsResult { events, dropped }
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
    #[reflect(name = "test.Damaged")]
    struct Damaged {
        entity: u64,
        amount: f32,
    }

    #[test]
    fn trace_event_ring_enforces_fifo_cap_and_filters() {
        let mut world = World::new(&WorldDesc::default()).expect("world");
        world.register::<Health>().unwrap();
        world.register::<Damaged>().unwrap();
        let hero = world
            .spawn((Health {
                hp: 100.0,
                max: 100.0,
            },))
            .unwrap();
        world.set_name(hero, "hero").unwrap();

        let mut ring = TraceEventRing::with_capacity(3);
        for i in 0..5u32 {
            world
                .send(Damaged {
                    entity: hero.to_bits(),
                    amount: (i + 1) as f32,
                })
                .unwrap();
            world.step().unwrap();
            world
                .send(Damaged {
                    entity: hero.to_bits(),
                    amount: (i + 10) as f32,
                })
                .unwrap();
            ring.mirror_world_events(&world);
        }
        let all = ring.query(&TraceEventsParams {
            types: Some(vec!["test.Damaged".into()]),
            entity: Some("hero".into()),
            ..Default::default()
        });
        assert_eq!(all.dropped, 2);
        assert_eq!(all.events.len(), 3);
        assert_eq!(all.events[0].payload["amount"], json!(12.0));
        assert_eq!(all.events[2].payload["amount"], json!(14.0));

        let cleared = ring.query(&TraceEventsParams {
            clear: Some(true),
            ..Default::default()
        });
        assert_eq!(cleared.events.len(), 3);
        let empty = ring.query(&TraceEventsParams::default());
        assert!(empty.events.is_empty());
        assert_eq!(empty.dropped, 0);
    }
}
