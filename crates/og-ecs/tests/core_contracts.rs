//! Contract tests for `og-ecs` v2:
//! - Zero-allocation streaming `World::world_hash()`
//! - `StateScope::{Sim, Session}` isolation across components, resources, events, state blocks
//! - `DirtyBitset` + per-world `ChangeTick` change detection
//! - `HierarchyIndex` `O(subtree)` recursive despawn
//! - `QueryIter::entity_count()` respecting `rows` change filters
//! - `ArchetypeEdges`, `TagStorage`, `QueryPlan`, and `StateBlock::capture_rollback`

use og_core::block_form::BlockForm;
use og_core::reflect::{FieldSchema, FieldType, Schema};
use og_ecs::transform::{Parent, Transform};
use og_ecs::{QueryDesc, Reflect, Result, Shift, StateBlock, StateScope, World, WorldDesc};
use std::any::Any;
use std::io::Write;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "test.Pos")]
struct Pos {
    x: f32,
    y: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "test.LocalPref")]
struct LocalPref {
    volume: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "test.LocalEvt")]
struct LocalEvt {
    key: u32,
}

struct DummyBlock {
    scope: StateScope,
    value: Arc<Mutex<u64>>,
}

impl StateBlock for DummyBlock {
    fn scope(&self) -> StateScope {
        self.scope
    }

    fn save(&self, out: &mut dyn Write) -> Result<()> {
        let v = *self.value.lock().unwrap();
        out.write_all(&v.to_le_bytes())
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        let mut arr = [0u8; 8];
        arr.copy_from_slice(&bytes[..8]);
        Ok(Box::new(u64::from_le_bytes(arr)))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let v = decoded
            .and_then(|b| b.downcast::<u64>().ok())
            .map_or(0, |b| *b);
        *self.value.lock().unwrap() = v;
    }

    fn shift(&mut self, _shift: &Shift) {}

    fn form(&self, _bytes: &[u8]) -> Result<BlockForm> {
        Ok(BlockForm::Global)
    }

    fn capture_rollback(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        Some(Arc::new(*self.value.lock().unwrap()))
    }

    fn restore_rollback(&mut self, snap: &dyn Any) -> bool {
        if let Some(&v) = snap.downcast_ref::<u64>() {
            *self.value.lock().unwrap() = v;
            true
        } else {
            false
        }
    }
}

#[test]
fn streaming_world_hash_makes_zero_heap_allocations() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let pos_id = world.register::<Pos>().unwrap();
    world.register::<Transform>().unwrap();
    let sim_val = Arc::new(Mutex::new(42u64));
    world
        .add_state_block(
            "test.sim_block",
            Box::new(DummyBlock {
                scope: StateScope::Sim,
                value: sim_val,
            }),
        )
        .unwrap();
    for i in 0..64 {
        let e = world
            .spawn((
                Pos {
                    x: i as f32,
                    y: (i * 2) as f32,
                },
                Transform::default(),
            ))
            .unwrap();
        world.set_name(e, &format!("ent_{i}")).unwrap();
    }
    world.track(pos_id).unwrap();
    world.step().unwrap();

    // Warm up allocator / TLS once, then assert strictly 0 heap allocations.
    let expected = world.world_hash();
    let before = og_core::alloc::thread_allocations();
    let actual = world.world_hash();
    let after = og_core::alloc::thread_allocations();
    assert_eq!(actual, expected);
    assert_eq!(
        after - before,
        0,
        "World::world_hash() must allocate 0 bytes on the heap"
    );
}

#[test]
fn state_scope_sim_session_isolates_world_hash() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    world.register::<Pos>().unwrap();
    world
        .register_scoped::<LocalPref>(StateScope::Session)
        .unwrap();
    world
        .register_scoped::<LocalEvt>(StateScope::Session)
        .unwrap();
    world.insert_resource(LocalPref { volume: 0.5 }).unwrap();

    let session_val = Arc::new(Mutex::new(10u64));
    let sim_val = Arc::new(Mutex::new(20u64));
    world
        .add_state_block(
            "test.session_block",
            Box::new(DummyBlock {
                scope: StateScope::Session,
                value: session_val.clone(),
            }),
        )
        .unwrap();
    world
        .add_state_block(
            "test.sim_block",
            Box::new(DummyBlock {
                scope: StateScope::Sim,
                value: sim_val.clone(),
            }),
        )
        .unwrap();

    let e = world
        .spawn((Pos { x: 1.0, y: 2.0 }, LocalPref { volume: 0.5 }))
        .unwrap();

    let h0 = world.world_hash();

    // Mutate Session resource, Session component, Session event, and Session state block.
    world.insert_resource(LocalPref { volume: 0.99 }).unwrap();
    world.insert(e, LocalPref { volume: 0.12 }).unwrap();
    world.send(LocalEvt { key: 65 }).unwrap();
    *session_val.lock().unwrap() = 9999;

    assert_eq!(
        world.world_hash(),
        h0,
        "Session state mutations must NEVER alter World::world_hash()"
    );

    // Mutate Sim state block -> hash MUST change.
    *sim_val.lock().unwrap() = 21;
    let h1 = world.world_hash();
    assert_ne!(h1, h0);

    // Mutate Sim component -> hash MUST change again.
    world.insert(e, Pos { x: 9.0, y: 2.0 }).unwrap();
    assert_ne!(world.world_hash(), h1);
}

/// Two archetypes that only a session component keeps apart: a rewind
/// brings each entity back with what it carried, a despawned one too.
#[test]
fn a_sim_snapshot_restores_entities_with_their_session_components() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    world.register::<Pos>().unwrap();
    (world.register_scoped::<LocalPref>(StateScope::Session)).unwrap();
    let plain = world.spawn((Pos { x: 1.0, y: 2.0 },)).unwrap();
    let both = |v: f32| (Pos { x: v, y: 0.0 }, LocalPref { volume: v });
    let (kept, gone) = (
        world.spawn(both(0.5)).unwrap(),
        world.spawn(both(0.7)).unwrap(),
    );
    let (hash, snapshot) = (world.world_hash(), world.snapshot_sim());
    world.insert(kept, LocalPref { volume: 0.9 }).unwrap();
    assert_eq!(
        world.world_hash(),
        hash,
        "a session component is not hashed"
    );
    world.despawn(gone).unwrap();
    world.restore(&snapshot).unwrap();
    assert_eq!(world.world_hash(), hash);
    assert_eq!(world.get::<LocalPref>(kept).unwrap().volume, 0.5);
    assert_eq!(world.get::<LocalPref>(gone).unwrap().volume, 0.7);
    assert!(world.get::<LocalPref>(plain).is_err());
}

#[test]
fn dirty_bitset_and_entity_count_respect_changed_rows() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let pos_id = world.register::<Pos>().unwrap();
    world.track(pos_id).unwrap();

    let mut entities = Vec::new();
    for i in 0..10 {
        entities.push(
            world
                .spawn((Pos {
                    x: i as f32,
                    y: 0.0,
                },))
                .unwrap(),
        );
    }

    // Step twice so initial spawns age past `world_since()` (step_start - 1).
    world.step().unwrap();
    world.step().unwrap();
    let changed_desc = QueryDesc::new().changed::<Pos>();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 0);

    // Mutate only 2 of the 10 entities via raw column slice (tests DirtyBitset + row_hash).
    let x_field = world.field::<Pos>("x").unwrap();
    {
        let mut iter = world.query(&QueryDesc::new().write::<Pos>()).unwrap();
        let view = iter.next().unwrap();
        let mut xs = view.write::<f32>(x_field).unwrap();
        xs[2] = 200.0;
        xs[7] = 700.0;
    }
    world.step().unwrap();

    // entity_count() MUST return 2 (filtered rows), NOT 10 (total archetype len)!
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 2);

    // Overwriting with identical value must NOT spuriously trigger Changed.
    world.insert(entities[0], Pos { x: 0.0, y: 0.0 }).unwrap();
    world.step().unwrap();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 0);

    // Explicit insert with new value triggers Changed for exactly 1 entity.
    world.insert(entities[4], Pos { x: 42.0, y: 1.0 }).unwrap();
    world.step().unwrap();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 1);
}

#[test]
fn hierarchy_index_despawn_recursive_and_reparenting() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    world.register::<Transform>().unwrap();
    world.register::<Parent>().unwrap();

    // Build 100 independent parented subtrees (1,000 entities total).
    let mut roots = Vec::new();
    for _ in 0..100 {
        let root = world.spawn((Transform::default(),)).unwrap();
        let mut prev = root;
        for _ in 0..9 {
            let child = world
                .spawn((
                    Transform::default(),
                    Parent {
                        entity: prev.to_bits(),
                    },
                ))
                .unwrap();
            prev = child;
        }
        roots.push(root);
    }
    assert_eq!(world.entity_count(), 1000);
    assert_eq!(world.descendants_of(roots[0]).len(), 10);

    // Recursively despawn subtree 0: must remove exactly 10 entities, leaving 990 alive.
    let removed = world.despawn_recursive(roots[0]).unwrap();
    assert_eq!(removed, 10);
    assert_eq!(world.entity_count(), 990);
    assert!(!world.is_alive(roots[0]));
    assert!(world.is_alive(roots[1]));

    // Reparenting updates persistent index cleanly.
    let child = world.children_of(roots[1])[0];
    world
        .insert(
            child,
            Parent {
                entity: roots[2].to_bits(),
            },
        )
        .unwrap();
    assert!(world.children_of(roots[1]).is_empty());
    assert_eq!(world.parent_of(child), Some(roots[2]));
    assert_eq!(world.descendants_of(roots[2]).len(), 19);
}

#[test]
fn sparse_tags_avoid_archetype_fragmentation_and_query_plan_caches() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    world.register::<Pos>().unwrap();
    let tag_a = world
        .register_schema(Schema {
            name: "test.Stunned".into(),
            doc: String::new(),
            fields: vec![],
        })
        .unwrap();
    let tag_b = world
        .register_schema(Schema {
            name: "test.Selected".into(),
            doc: String::new(),
            fields: vec![],
        })
        .unwrap();

    let e1 = world.spawn((Pos { x: 1.0, y: 0.0 },)).unwrap();
    let e2 = world.spawn((Pos { x: 2.0, y: 0.0 },)).unwrap();
    let arch_before = world.archetype_count();

    assert!(world.add_tag(e1, tag_a).unwrap());
    assert!(world.add_tag(e2, tag_b).unwrap());
    assert_eq!(
        world.archetype_count(),
        arch_before,
        "sparse ZST tags must not fragment archetypes"
    );
    assert!(world.has_tag(e1, tag_a).unwrap());
    assert!(!world.has_tag(e1, tag_b).unwrap());

    // QueryPlan compiles once and incrementally picks up new archetypes.
    let mut plan = world
        .compile_query(&QueryDesc::new().read::<Pos>())
        .unwrap();
    assert_eq!(world.query_plan(&mut plan).entity_count(), 2);

    // ArchetypeEdges caches transitions across insert/remove.
    let extra = world
        .register_schema(Schema {
            name: "test.Extra".into(),
            doc: String::new(),
            fields: vec![FieldSchema::new("v", FieldType::U32)],
        })
        .unwrap();
    world.insert_bytes(e1, extra, &7u32.to_le_bytes()).unwrap();
    assert_eq!(world.query_plan(&mut plan).entity_count(), 2);
    world.remove_id(e1, extra).unwrap();
    assert_eq!(world.query_plan(&mut plan).entity_count(), 2);

    // StateBlock rollback capture/restore default contract.
    let val = Arc::new(Mutex::new(100u64));
    let mut blk = DummyBlock {
        scope: StateScope::Sim,
        value: val.clone(),
    };
    let snap = blk.capture_rollback().unwrap();
    *val.lock().unwrap() = 555;
    assert!(blk.restore_rollback(&*snap));
    assert_eq!(*val.lock().unwrap(), 100);
}

#[test]
fn sparse_single_row_diff_on_4096_rows_and_bulk_fallback() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let pos_id = world.register::<Pos>().unwrap();
    world.track(pos_id).unwrap();

    let mut entities = Vec::with_capacity(4096);
    for i in 0..4096 {
        entities.push(
            world
                .spawn((Pos {
                    x: i as f32,
                    y: 0.0,
                },))
                .unwrap(),
        );
    }

    world.step().unwrap();
    world.step().unwrap();
    let changed_desc = QueryDesc::new().changed::<Pos>();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 0);

    // Single-row mutation via insert_bytes / set_row must mark only that row changed.
    let mut bytes = [0u8; 8];
    bytes[0..4].copy_from_slice(&9999.0f32.to_le_bytes());
    bytes[4..8].copy_from_slice(&1.0f32.to_le_bytes());
    world.insert_bytes(entities[2048], pos_id, &bytes).unwrap();
    world.step().unwrap();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 1);

    // Next step without mutations must see 0 changed.
    world.step().unwrap();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 0);

    // Bulk column slice write must fall back to full scan and catch every mutated row.
    let x_field = world.field::<Pos>("x").unwrap();
    {
        let mut iter = world.query(&QueryDesc::new().write::<Pos>()).unwrap();
        let view = iter.next().unwrap();
        let mut xs = view.write::<f32>(x_field).unwrap();
        xs[10] = -10.0;
        xs[3000] = -3000.0;
    }
    world.step().unwrap();
    assert_eq!(world.query(&changed_desc).unwrap().entity_count(), 2);
}
