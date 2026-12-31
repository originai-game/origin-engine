//! A game's declarations assembled into a schema, an order and a world.

use super::*;

/// Phase, then declaration order, then `after`/`before`: among the systems
/// whose predecessors have all been placed, the earliest declared update
/// system goes next, else the earliest declared late one. So every update
/// system comes first; a constraint that would run an update system after a
/// late one is refused.
pub(super) fn order(systems: &[SystemDecl]) -> Result<Vec<usize>, String> {
    let index: BTreeMap<&str, usize> = og_core::sort::map(
        systems
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.as_str(), i)),
    );
    if index.len() != systems.len() {
        return Err("two systems of the game share a name".into());
    }
    let mut preds: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); systems.len()];
    for (i, s) in systems.iter().enumerate() {
        for a in &s.after {
            let j = *index.get(a.as_str()).ok_or_else(|| {
                format!(
                    "system '{}' runs after '{a}', which the game does not list",
                    s.name
                )
            })?;
            preds[i].insert(j);
        }
        for b in &s.before {
            let j = *index.get(b.as_str()).ok_or_else(|| {
                format!(
                    "system '{}' runs before '{b}', which the game does not list",
                    s.name
                )
            })?;
            preds[j].insert(i);
        }
    }
    for (i, p) in preds.iter().enumerate() {
        if let Some(&j) = p.iter().find(|&&j| systems[j].late && !systems[i].late) {
            return Err(format!(
                "system '{}' runs in the update phase, after '{}', which runs late (after og.physics): give '{}' phase \"late\" too, or drop the constraint",
                systems[i].name, systems[j].name, systems[i].name
            ));
        }
    }
    let mut placed = vec![false; systems.len()];
    let mut out = Vec::with_capacity(systems.len());
    while out.len() < systems.len() {
        let next = (0..systems.len())
            .filter(|&i| !placed[i] && preds[i].iter().all(|&p| placed[p]))
            .min_by_key(|&i| (systems[i].late, i))
            .ok_or_else(|| {
                let stuck: Vec<&str> = (0..systems.len())
                    .filter(|&i| !placed[i])
                    .map(|i| systems[i].name.as_str())
                    .collect();
                format!("the after/before constraints of {stuck:?} form a cycle")
            })?;
        placed[next] = true;
        out.push(next);
    }
    Ok(out)
}

/// Schedules game system `index` (its SystemEntry) on `world`, with its run
/// condition when it has one.
fn schedule_system(
    world: &mut World,
    engine_id: u32,
    desc: SystemDesc,
    index: usize,
    conditional: bool,
) -> Result<(), String> {
    let added = if conditional {
        world.add_system_if(
            desc,
            move |ctx| run_condition(engine_id, index, ctx),
            move |ctx| run_system(engine_id, index, ctx),
        )
    } else {
        world.add_system(desc, move |ctx| run_system(engine_id, index, ctx))
    };
    added.map_err(err)
}

/// A world assembled from a game's declarations, with the runtime's view of
/// it. Engine creation and hot reload both build one.
pub(crate) struct Assembled {
    pub world: World,
    pub probe: Option<og_probe::Probe>,
    pub layouts: BTreeMap<String, Layout>,
    pub names_by_id: Vec<String>,
    /// Game records only other games name, left unregistered until this
    /// game names one (crate::engine::lazy::ensure).
    pub deferred: BTreeSet<String>,
    pub resources: Vec<String>,
    pub systems: Vec<SystemEntry>,
    pub commands: BTreeMap<String, CommandDecl>,
    pub warnings: Vec<String>,
    pub game: GameDecl,
    /// Physics, the UI and the audio link of the new world.
    pub mounted: super::modules::Mounted,
    /// og-anim on the new world.
    pub anim: og_anim::AnimationSystem,
    /// Tweens, flipbooks, tilemaps, camera feel and sprites of the new world.
    pub feel: super::feel::Feel,
    pub feel_records: super::feel::Records,
}

/// Engine-owned records registered as `StateScope::Session` (local peer settings,
/// input, camera, and host-local session/network/platform/asset events).
pub(crate) fn schema_scope(name: &str) -> og_core::StateScope {
    match name {
        "og.Input"
        | "og.Pointers"
        | "og.Gamepad"
        | "og.PointerLock"
        | "og.Audio"
        | "og.SoundScatter"
        | "og.Camera"
        | "og.CameraBrain"
        | "og.VirtualCamera"
        | "og.CameraCut"
        | "og.CameraCocDropped"
        | "og.OrbitCamera"
        | "og.FollowCamera"
        | "og.Follow2D"
        | "og.FirstPersonCamera"
        | "og.PanCamera"
        | "og.FramingCamera"
        | "og.RenderSettings"
        | "og.PlatformGrants"
        | "og.Lockstep"
        | "og.SharedWorld"
        | "og.SharedJoined"
        | "og.SharedLeft"
        | "og.SharedCorrected"
        | "og.SharedObjectChanged"
        | "og.SharedObjectGone"
        | "og.SharedOpAnswered"
        | "og.PresenceEntered"
        | "og.PresenceLeft"
        | "og.KeyDown"
        | "og.KeyUp"
        | "og.TextInput"
        | "og.PointerDown"
        | "og.PointerUp"
        | "og.PointerMove"
        | "og.Wheel"
        | "og.A11yAction"
        | "og.RoomJoined"
        | "og.RoomPeerJoined"
        | "og.RoomPeerLeft"
        | "og.RoomMessage"
        | "og.Desync"
        | "og.PeerStalled"
        | "og.PlatformAnswered"
        | "og.PlatformNotice"
        | "og.ServerAnswered"
        | "og.ServerNotice"
        | "og.AssetReady"
        | "og.AssetFailed"
        | "og.StreamEvent"
        | "og.WorldRestored" => og_core::StateScope::Session,
        _ => og_core::StateScope::Sim,
    }
}

/// Registers a record's schema with `world` in its [`schema_scope`]: every
/// path that registers a record by its schema goes through here.
pub(crate) fn register_record(
    world: &mut World,
    schema: og_core::reflect::Schema,
) -> og_core::Result<og_ecs::SchemaId> {
    let scope = schema_scope(&schema.name);
    world.register_schema_scoped(schema, scope)
}

/// Engine-owned records og-probe or og-input register themselves.
pub(super) const REGISTERED_BY_MODULES: &[&str] = &[
    "og.Input",
    "og.KeyDown",
    "og.KeyUp",
    "og.PointerDown",
    "og.PointerUp",
    "og.PointerMove",
    "og.Wheel",
    "og.Pointers",
    "og.Gamepad",
    "og.PointerLock",
    "og.PauseIntent",
];

/// Builds a world from game `game` and every declaration so far: the
/// engine's records (IDL order), the game's records (declaration order), the
/// probe (which registers `og.Input`), then the systems (phase, declared
/// order and `after`/`before`).
pub(crate) fn assemble(
    game: u32,
    seed: Option<u32>,
    mount: super::Mount<'_>,
    profile: u32,
    project: Option<&ProjectStartup>,
    previous: Option<(&Engine, &World)>,
) -> Result<Assembled, String> {
    let engine_id = mount.id;
    bump_layout_epoch();
    let (decl, others, records, errors, all_systems, all_hooks, commands) = DECL.with(|d| {
        let d = d.borrow();
        (
            d.games.get(game as usize).cloned(),
            d.games
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != game as usize)
                .map(|(_, g)| g.clone())
                .collect::<Vec<_>>(),
            d.records.clone(),
            d.errors.clone(),
            d.systems.clone(),
            d.hooks.clone(),
            d.commands.clone(),
        )
    });
    let game = decl.ok_or_else(|| format!("no game {game}: declare it with og.game first"))?;
    let game = match project {
        Some(p) => with_project(game, p)?,
        None => {
            super::check_migrations(&game)?;
            game
        }
    };
    if !errors.is_empty() {
        return Err(format!(
            "the bundle has refused declarations: {}",
            errors.join("; ")
        ));
    }
    let seed = seed.unwrap_or(game.seed);
    let mut world = World::new(&WorldDesc {
        tick_rate: game.tick,
        seed,
    })
    .map_err(err)?;
    // Systems timed by name for the probe's dump_world and og run --json
    // (measurement only: nothing in the tick reads it).
    world.set_clock(Some(rprobe::now_ms));
    let mut layouts = BTreeMap::new();
    let mut resources = vec![Time::NAME.to_string(), Rng::NAME.to_string()];
    let mut warnings = Vec::new();

    // Engine-owned records in IDL order. A record og-core cannot store yet
    // is left out with a warning; using its token is then refused by name.
    for decl in og_api::host::RECORDS {
        if decl.schema == Time::NAME
            || decl.schema == Rng::NAME
            || REGISTERED_BY_MODULES.contains(&decl.schema)
            || super::anim::REGISTERED_BY_ANIM.contains(&decl.schema)
            || super::feel::REGISTERED_BY_FEEL.contains(&decl.schema)
            || super::timeline::REGISTERED_BY_TIMELINE.contains(&decl.schema)
            || decl.schema == super::stream::EVENT
            || decl.schema == crate::bind::vfx::EVENT
        {
            continue;
        }
        // A lazy record (super::lazy): its layout now, registered with the
        // world when a game first uses it, so a world without it keeps its
        // type table and hash.
        if crate::engine::lazy::is_lazy(decl.schema) {
            match Layout::builtin_decl(decl) {
                Ok((l, _)) => {
                    layouts.insert(l.schema.clone(), l);
                }
                Err(e) => warnings.push(format!("{} not registered: {e}", decl.schema)),
            }
            continue;
        }
        match Layout::builtin_decl(decl).and_then(|(l, schema)| {
            register_record(&mut world, schema).map_err(err)?;
            Ok(l)
        }) {
            Ok(layout) => {
                if layout.kind == RecordKind::Resource {
                    // Profile defaults are actual world values, before the
                    // startup look and the game's start hook.
                    let bytes = layout.encode(None, initial(profile, &layout.schema).as_ref())?;
                    let id = world.id_by_name(&layout.schema).map_err(err)?;
                    world.insert_resource_bytes(id, &bytes).map_err(err)?;
                    resources.push(layout.schema.clone());
                }
                layouts.insert(layout.schema.clone(), layout);
            }
            Err(e) => warnings.push(format!("{} not registered: {e}", decl.schema)),
        }
    }
    // og-anim's events (their names are str64), before any system can read them.
    for layout in super::anim::register_records(&mut world)? {
        layouts.insert(layout.schema.clone(), layout);
    }
    {
        world.register::<og_anim::FlipbookEvent>().map_err(err)?;
        world.register::<og_anim::Skeleton2DEvent>().map_err(err)?;
        world.register::<og_tween::TweenEvent>().map_err(err)?;
        for name in super::feel::REGISTERED_BY_FEEL {
            let id = world.id_by_name(name).map_err(err)?;
            let layout = Layout::from_schema(world.schema(id).map_err(err)?, RecordKind::Event);
            layouts.insert(layout.schema.clone(), layout);
        }
    }
    // og.timeline's events (the marker's name is a str64).
    super::timeline::register_records(&mut world, &mut layouts)?;
    // og.VfxEvent (its name is a str64): its layout from its Rust type,
    // registered lazily (crate::engine::lazy) like og.Vfx.
    {
        use og_core::Reflect;
        let l = Layout::from_schema(&crate::bind::vfx::VfxEvent::schema(), RecordKind::Event);
        layouts.insert(l.schema.clone(), l);
    }
    // og.stream's event (its group is a str64), registered as it is sent.
    {
        world
            .register_scoped::<super::stream::StreamEvent>(schema_scope(super::stream::EVENT))
            .map_err(err)?;
        let id = world.id_by_name(super::stream::EVENT).map_err(err)?;
        let layout = Layout::from_schema(world.schema(id).map_err(err)?, RecordKind::Event);
        layouts.insert(layout.schema.clone(), layout);
    }
    // The game's own records, in declaration order; its resources start at
    // their defaults. A record only other games of the process name (a
    // second game's resource, declared beside this one in a test run) is
    // not this world's: it is registered when this game first names it
    // (crate::engine::lazy::ensure), so one game's declarations never reach
    // another's type table, snapshot or hash.
    let ours = named_by(&game, &all_systems, &all_hooks);
    let theirs: BTreeSet<String> = others
        .iter()
        .flat_map(|g| named_by(g, &all_systems, &all_hooks))
        .filter(|n| !ours.contains(n))
        .collect();
    let mut deferred = BTreeSet::new();
    for layout in &records {
        if theirs.contains(&layout.schema)
            && !previous.is_some_and(|(_, w)| w.id_by_name(&layout.schema).is_ok())
        {
            deferred.insert(layout.schema.clone());
            layouts.insert(layout.schema.clone(), layout.clone());
            continue;
        }
        register_record(&mut world, layout.schema()).map_err(err)?;
        if layout.kind == RecordKind::Resource {
            let bytes = layout.encode(None, None)?;
            let id = world.id_by_name(&layout.schema).map_err(err)?;
            world.insert_resource_bytes(id, &bytes).map_err(err)?;
            resources.push(layout.schema.clone());
        }
        layouts.insert(layout.schema.clone(), layout.clone());
    }
    for name in &game.resources {
        if !resources.contains(name) {
            return Err(format!(
                "the game lists resource '{name}', which was never declared with defineResource"
            ));
        }
    }
    // The probe, before any system that reads og.Input and before any snapshot.
    // Wired with RuntimeInputSink at the assembly layer so og-probe has zero
    // dependency on og-input.
    let input_router = previous
        .and_then(|(eng, _)| eng.state.borrow().input_router.clone())
        .unwrap_or_default();
    let probe = og_probe::Probe::with_input(
        &mut world,
        Box::new(crate::host::input_router::RuntimeInputSink::new(
            input_router.clone(),
        )),
    )
    .map_err(|e| format!("the probe could not attach: {}", e.reason()))?;
    resources.push("og.Input".to_string());
    resources.push("og.Pointers".to_string());
    resources.push("og.Gamepad".to_string());
    resources.push("og.PointerLock".to_string());
    // og-input's records (og.Input, its further resources and the input
    // events) are read through the layout og-input registered, so a value
    // carries every field the schema declares.
    for decl in og_api::host::RECORDS {
        if !REGISTERED_BY_MODULES.contains(&decl.schema) {
            continue;
        }
        let kind = match decl.kind {
            "event" => RecordKind::Event,
            "resource" => RecordKind::Resource,
            _ => continue,
        };
        let id = world.id_by_name(decl.schema).map_err(err)?;
        let mut layout = Layout::from_schema(world.schema(id).map_err(err)?, kind);
        // A resource's fields are as writable as the IDL says (og.PointerLock's
        // `wanted` is the game's); the host's input stays read only.
        if kind == RecordKind::Resource {
            for f in std::sync::Arc::make_mut(&mut layout.fields) {
                f.readonly = decl
                    .fields
                    .iter()
                    .find(|d| d.name == f.name)
                    .is_none_or(|d| d.readonly);
            }
        }
        layouts.insert(layout.schema.clone(), layout);
    }

    // The modules' systems before the game's (physics' collider recording,
    // the UI's begin), then the game's update systems, then the modules'
    // after them, the game's late systems among those after og.physics. Every
    // module is mounted from here, by the registry's lists (FRONT, MIDDLE,
    // BACK): their order is the order its systems run in, written out there.
    let (physics, actions) =
        super::modules::mount_front(&mut world, engine_id, profile, input_router.clone())?;
    let record_names: Vec<String> = layouts
        .keys()
        .filter(|n| world.id_by_name(n).is_ok())
        .cloned()
        .collect();
    let modules = crate::registry::Assembly {
        mount,
        profile,
        physics: &physics,
        records: &record_names,
        layouts: &layouts,
    };
    for m in crate::registry::FRONT {
        m(&mut world, &modules)?;
    }
    // Terrain's post-restore edit replay must run before og.physics.queries
    // initializes the live collider world before gameplay.
    if world.systems().contains(&"og.terrain")
        && world.systems().contains(&og_physics::QUERY_SYSTEM_NAME)
    {
        world
            .move_system_before("og.terrain", og_physics::QUERY_SYSTEM_NAME)
            .map_err(err)?;
    }

    // State machines, before the systems bound to them.
    for state in &game.states {
        world.add_state(state.clone()).map_err(err)?;
    }
    // Systems: the game's, ordered.
    let mut systems_decl = Vec::new();
    for &s in &game.systems {
        systems_decl.push(
            all_systems
                .get(s as usize)
                .cloned()
                .ok_or_else(|| format!("the game lists system {s}, which was never declared"))?,
        );
    }
    // Lazy records a game system or hook names, with their partners and
    // what their modules need: registered before the systems that declare
    // them, their modules granted them once mounted.
    let lazy_named: Vec<&'static str> = crate::registry::LAZY
        .iter()
        .map(|l| l.name)
        .filter(|&name| {
            // An insert, command or resource read can register a lazy type
            // after assembly. A reload does not rerun start. Carry forward
            // only engine records already registered by this world, through
            // the same grant and partner path as explicit declarations.
            if previous.is_some_and(|(_, w)| w.id_by_name(name).is_ok()) {
                return true;
            }
            systems_decl.iter().any(|s| {
                s.reads.iter().chain(&s.writes).any(|t| t.name == name)
                    || s.without
                        .iter()
                        .chain(&s.changed)
                        .chain(&s.added)
                        .chain(&s.removed)
                        .any(|n| n == name)
                    || s.queries.values().any(|q| {
                        q.all
                            .iter()
                            .chain(&q.write)
                            .chain(&q.none)
                            .chain(&q.changed)
                            .chain(&q.added)
                            .any(|n| n == name)
                    })
                    || s.access.as_ref().is_some_and(|a| {
                        a.read
                            .iter()
                            .chain(&a.write)
                            .chain(&a.resources)
                            .chain(&a.resources_write)
                            .any(|n| n == name)
                    })
            }) || game.hooks.iter().any(|&h| {
                all_hooks.get(h as usize).is_some_and(|h| {
                    h.component == name || h.reads.iter().chain(&h.writes).any(|t| t.name == name)
                })
            })
        })
        .flat_map(|n| {
            let mut v = crate::engine::lazy::with_partners(n);
            v.extend(crate::engine::lazy::needs(n));
            v
        })
        .collect();
    // In LAZY's order, once each (a partner joins at its own place).
    let lazy_named: Vec<&'static str> = crate::registry::LAZY
        .iter()
        .map(|l| l.name)
        .filter(|n| lazy_named.contains(n))
        .collect();
    for name in &lazy_named {
        if let Some(l) = layouts.get(*name) {
            let id = register_record(&mut world, l.schema()).map_err(err)?;
            if l.kind == RecordKind::Resource {
                world
                    .insert_resource_bytes(id, &l.encode(None, None)?)
                    .map_err(err)?;
            }
        }
    }
    let mut systems = Vec::new();
    // The late phase's systems, scheduled after og.physics by mount_back.
    let mut late = Vec::new();
    for i in order(&systems_decl)? {
        let s = &systems_decl[i];
        let is_component = |t: &Token| t.kind == "component";
        let mut ecs_queries = Vec::new();
        let mut query_write_set: BTreeSet<String> = BTreeSet::new();
        let mut query_read_set: BTreeSet<String> = BTreeSet::new();
        if s.queries.is_empty() {
            let mut q = QueryDesc::new();
            for t in s.writes.iter().filter(|t| is_component(t)) {
                q.write.push(t.name.clone());
                query_write_set.insert(t.name.clone());
            }
            for t in s.reads.iter().filter(|t| is_component(t)) {
                if !q.write.contains(&t.name) && !q.read.contains(&t.name) {
                    q.read.push(t.name.clone());
                    query_read_set.insert(t.name.clone());
                }
            }
            q.without = s.without.clone();
            // Change filters: changed and added components are read (and so
            // required); removed ones are only matched against.
            for name in s.changed.iter().chain(&s.added) {
                if !q.write.contains(name) && !q.read.contains(name) {
                    q.read.push(name.clone());
                    query_read_set.insert(name.clone());
                }
            }
            q.changed = s.changed.clone();
            q.added = s.added.clone();
            q.removed = s.removed.clone();
            ecs_queries.push(q);
        } else {
            for (q_name, qd) in &s.queries {
                if qd.tags.iter().chain(&qd.without_tags).any(|t| t.is_empty()) {
                    return Err(format!(
                        "system '{}' query '{q_name}' contains an empty tag name",
                        s.name
                    ));
                }
                let mut q = QueryDesc::new();
                for name in &qd.write {
                    if !q.write.contains(name) {
                        q.write.push(name.clone());
                    }
                    query_write_set.insert(name.clone());
                }
                for name in qd.all.iter().chain(&qd.changed).chain(&qd.added) {
                    if !q.write.contains(name) && !q.read.contains(name) {
                        q.read.push(name.clone());
                    }
                    query_read_set.insert(name.clone());
                }
                q.without = qd.none.clone();
                q.changed = qd.changed.clone();
                q.added = qd.added.clone();
                ecs_queries.push(q);
            }
        }
        let mut columns = Vec::new();
        for (names, writable) in [(&query_write_set, true), (&query_read_set, false)] {
            for name in names {
                if !writable && query_write_set.contains(name) {
                    continue;
                }
                let layout = layouts.get(name).ok_or_else(|| {
                    format!(
                        "system '{}' declares '{name}', which is not a registered component",
                        s.name
                    )
                })?;
                let id = world.id_by_name(name).map_err(err)?;
                for f in layout.fields.iter() {
                    columns.push(QueryColumn {
                        component: id.index(),
                        field: world.field_by_id(id, &f.name).map_err(err)?,
                        writable,
                    });
                }
            }
        }
        let names = |ts: &[Token]| ts.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let mut reads = names(&s.reads);
        let mut writes = names(&s.writes);
        let push_unique = |dst: &mut Vec<String>, name: &str| {
            if !dst.iter().any(|existing| existing == name) {
                dst.push(name.to_string());
            }
        };
        for name in s.changed.iter().chain(&s.added).chain(&s.removed) {
            push_unique(&mut reads, name);
        }
        for name in &query_write_set {
            push_unique(&mut writes, name);
        }
        for name in &query_read_set {
            push_unique(&mut reads, name);
        }
        if let Some(acc) = &s.access {
            for name in acc.read.iter().chain(&acc.resources) {
                push_unique(&mut reads, name);
            }
            for name in acc.write.iter().chain(&acc.resources_write) {
                push_unique(&mut writes, name);
            }
        }
        // A water query needs the same seabed as buoyancy, without adding
        // Terrain to the game's entity query.
        if reads
            .iter()
            .chain(&writes)
            .any(|n| matches!(n.as_str(), "og.Sea" | "og.TerrainWater"))
            && !writes.iter().any(|n| n == "og.Terrain")
        {
            push_unique(&mut reads, "og.Terrain");
        }
        let desc = SystemDesc {
            name: s.name.clone(),
            reads: reads.clone(),
            writes: writes.clone(),
            queries: ecs_queries,
            state: (!s.state.is_empty()).then(|| og_ecs::StateRun {
                state: s.state.clone(),
                value: s.value.clone(),
                when: s.when,
            }),
        };
        let index = systems.len();
        let conditional = s.condition.is_some();
        if s.late {
            late.push((desc, index, conditional));
        } else {
            schedule_system(&mut world, engine_id, desc, index, conditional)?;
        }
        systems.push(SystemEntry {
            name: s.name.clone(),
            callback: s.run,
            condition: s.condition,
            reads,
            writes,
            commands: s.commands,
            columns,
            matched: 0,
            ms: 0.0,
        });
    }
    // Hooks, in GameDesc.hooks' order: their entries follow the systems'.
    for &h in &game.hooks {
        let hook = all_hooks
            .get(h as usize)
            .cloned()
            .ok_or_else(|| format!("the game lists hook {h}, which was never declared"))?;
        let names = |ts: &[Token]| ts.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let index = systems.len();
        world
            .add_hook(
                og_ecs::HookDesc {
                    name: hook.name.clone(),
                    component: hook.component.clone(),
                    on: hook.on,
                    reads: names(&hook.reads),
                    writes: names(&hook.writes),
                },
                move |ctx, e| run_hook(engine_id, index, ctx, e),
            )
            .map_err(err)?;
        systems.push(SystemEntry {
            name: hook.name.clone(),
            callback: hook.run,
            condition: None,
            reads: names(&hook.reads),
            writes: names(&hook.writes),
            commands: true,
            columns: Vec::new(),
            matched: 0,
            ms: 0.0,
        });
    }
    let mut all_commands = commands;
    for (name, handler) in &game.commands {
        let (usage, doc) = game.command_help.get(name).cloned().unwrap_or_default();
        all_commands.insert(
            name.clone(),
            CommandDecl {
                handler: *handler,
                usage,
                doc,
            },
        );
    }
    for name in game.command_help.keys() {
        if !game.commands.iter().any(|(n, _)| n == name) {
            warnings.push(format!(
                "GameDesc.commandHelp names '{name}', which GameDesc.commands does not declare"
            ));
        }
    }
    // og-anim after the game's systems (they set players, parameters and IK
    // targets), before the UI's end and physics (root motion moves Transforms).
    // Tweens and flipbooks, then og-anim, then tilemaps and camera feel;
    // og.sprite after physics (the poses at the tick's end).
    // Only game-defined custom components go into `og.tween.custom` up front;
    // `og.Transform` and visual engine components live in their own buckets
    // (`og.tween.transform`, `og.tween.visual`), keeping physics/AI/anim/audio
    // components out of tween write sets.
    let custom_components: Vec<String> = layouts
        .values()
        .filter(|l| {
            l.kind == RecordKind::Component
                && !l.schema.starts_with("og.")
                && world.id_by_name(&l.schema).is_ok()
        })
        .map(|l| l.schema.clone())
        .collect();
    let feel =
        super::feel::install_front(&mut world, &custom_components, mount.modules.camera.clone())?;
    for m in crate::registry::MIDDLE {
        m(&mut world, &modules)?;
    }
    let contract = project.is_some_and(|p| p.look.is_some());
    let anim = super::anim::install(&mut world, super::art::step_default(contract, &layouts))?;
    anim.set_skeleton2d(feel.skeletons.clone());
    let surfaces = super::anim::surfaces(engine_id, &layouts);
    super::anim::connect_animation_physics(&mut world, &anim, physics.clone(), surfaces)
        .map_err(err)?;
    let feel_records = super::feel::Records::of(&world, &layouts)?;
    super::feel::install_middle(
        &mut world,
        engine_id,
        &feel,
        &feel_records,
        &physics,
        profile,
    )?;
    for m in crate::registry::BACK {
        m(&mut world, &modules)?;
    }
    let mounted = super::modules::mount_back(
        &mut world,
        engine_id,
        physics,
        previous.and_then(|(eng, _)| og_audio::link(eng.id)),
        actions,
        input_router,
        &feel,
        &feel_records,
        |world| {
            for (desc, index, conditional) in late {
                schedule_system(world, engine_id, desc, index, conditional)?;
            }
            Ok(())
        },
    )?;
    super::feel::install_back(&mut world, &feel, &feel_records)?;
    for name in lazy_named {
        crate::engine::lazy::enable(&mut world, mount, name)?;
    }
    world.assembled();
    let names_by_id = world.schemas().into_iter().map(|s| s.name).collect();
    Ok(Assembled {
        world,
        probe: Some(probe),
        layouts,
        names_by_id,
        deferred,
        resources,
        systems,
        commands: all_commands,
        warnings,
        game,
        mounted,
        anim,
        feel,
        feel_records,
    })
}

/// Every record name game `g` declares it uses: its resources and what its
/// systems and hooks read, write and filter on.
pub(super) fn named_by(
    g: &GameDecl,
    systems: &[SystemDecl],
    hooks: &[HookDecl],
) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = g.resources.iter().cloned().collect();
    for s in g.systems.iter().filter_map(|&i| systems.get(i as usize)) {
        names.extend(s.reads.iter().chain(&s.writes).map(|t| t.name.clone()));
        names.extend(
            s.without
                .iter()
                .chain(&s.changed)
                .chain(&s.added)
                .chain(&s.removed)
                .cloned(),
        );
    }
    for h in g.hooks.iter().filter_map(|&i| hooks.get(i as usize)) {
        names.insert(h.component.clone());
        names.extend(h.reads.iter().chain(&h.writes).map(|t| t.name.clone()));
    }
    names
}

/// The fields of resource `schema` whose default under `profile` differs
/// from its record's. A record's defaults are the realistic 3D world, so
/// only the flat 2D one differs. A world starts with them, a resource
/// registered later starts with them, and a look takes them for each field
/// it does not name, so a look overrides only what it names. Never inferred
/// from the camera: orthographic 3D still needs HDR light.
pub(crate) fn initial(profile: u32, schema: &str) -> Option<Value> {
    if profile != og_physics::PROFILE_2D {
        return None;
    }
    match schema {
        "og.RenderSettings" => Some(json!({
            "sky": false,
            "bloom": false,
            "autoExposure": false,
            "toneMapping": "none",
        })),
        "og.PostEffects" => Some(json!({ "ao": false, "ssr": false })),
        "og.GlobalIllumination" | "og.LensRain" | "og.Clouds" => Some(json!({ "enabled": false })),
        "og.Wind" => Some(json!({ "speed": 0 })),
        _ => None,
    }
}
