// Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate.
//! The host contract, generated from the IDL: one trait per module with
//! callables, each method a binding symbol with its wire signature (see
//! og-idl's `gen/host.rs` for the wire forms). `og-host-web` and
//! `og-host-node` implement every trait, and their generated glue calls
//! the methods, so a member missing on either host is a build error.
//!
//! The IDL's prose is not repeated here: a method names its TypeScript
//! path, documented in crates/og-api/api/ and packages/knowledge/wiki/<module>.md.
//! An edit to the docs alone then leaves this file, and so the hosts
//! and the wasm, unchanged; field docs stay in RECORDS, which the
//! runtime's reflection serves.

/// What aliases engine memory, chosen per host.
pub trait Wire {
    /// A typed array the host hands out (`ArchetypeView.entities`).
    type Array;
    /// A component's column views (`ArchetypeView.column`).
    type Views;
    /// A JavaScript function the engine calls back.
    type Function;
    /// Bytes copied across, either way (a resource's packed record).
    type Bytes;
    /// The shared buffer as the host hands it out (`og_host_shared`).
    type Shared;
}

/// Engine lifecycle: what the TypeScript loaders drive.
pub trait Lifecycle: Wire {
    /// Install the function the engine calls for systems, commands and facts: `dispatcher(kind, engine, id, query, tick, dt, elapsed, payload)` (payload: a command's arguments as a JSON list) returns `""` on success, the error otherwise (`kind`: 0 system, 1 command, 2 facts, whose answer is `"="` then JSON). A system's call has an empty payload: its time scale and its query's archetypes are in the shared buffer (og_host_shared) when the dispatcher is entered.
    fn og_host_set_dispatcher(&self, dispatcher: Self::Function);
    /// The shared buffer: 65536 bytes the engine and the runtime both see, where what crosses on every system call is written as numbers instead of text. Valid until the next engine call. A system's call: four f64 (the time scale, the hit stop's ticks left, the scaled dt and the scaled elapsed time) at bytes 0 to 31, then its query's archetypes from word 8 as og_engine_query_archetypes writes them.
    fn og_host_shared(&self) -> Self::Shared;
    /// Assemble a world from a declared game (`og.game`) and the declarations made so far. `options` is JSON `{ seed?, root? }`: a replay seed, and the project directory (native) or URL base (web) whose `cooked/` bundle is opened and whose GameDesc.scene is spawned before the first tick. The answer is a Result of the engine id, which is also the world handle.
    fn og_engine_create(&self, game: u32, options: String) -> String;
    /// Drop an engine and everything it owns. False for an unknown engine.
    fn og_engine_destroy(&self, engine: u32) -> bool;
    /// Take fixed steps regardless of the wall clock: a Result of the tick reached, or the first failing system with its tick.
    fn og_engine_advance(&self, engine: u32, steps: u32) -> String;
    /// Run a registered command action now, between ticks (`args` is a JSON list of strings). The scheduled channel is `og.commands.schedule`.
    fn og_engine_command(&self, engine: u32, action: String, args: String) -> String;
    /// One display frame: feed `elapsed_ms` of wall clock to the fixed-tick accumulator (unless paused), run the command steps due, take the ticks it allows up to `GameDesc.maxCatchUpTicks` through the probe, then render when a renderer is attached. JSON `{ ok, ticks, tick, rendered, paused, quit }` or a refusal; `quit` is true once a `quit` command ran.
    fn og_engine_frame(&self, engine: u32, elapsed_ms: f64) -> String;
    /// A new game bundle is about to be imported (hot reload): its component, resource and command declarations replace the previous bundle's; systems and games keep their handles. The probe's `reload` then assembles the latest `og.game` and restores the world into it.
    fn og_host_begin_bundle(&self);
    /// The probe's JSON-RPC 2.0 entry: one request frame in, its answer frame out (og-probe `Probe::call`). The native loopback WebSocket and the web request ring carry exactly these frames. Call it between ticks, never from a system.
    fn og_engine_call(&self, engine: u32, frame: String) -> String;
    /// The files the command channel produced since the last call (`screenshot`, `dump_*`, `help`), as JSON `[{ tick, action, file, kind, data }]`: `file` is og-probe's `Output::file_name()`, `kind` is `png`, `json`, `text` or `wav`, `data` is base64 for a PNG or a WAV and the text otherwise. The host writes them (og run) or posts them.
    fn og_engine_take_outputs(&self, engine: u32) -> String;
    /// Log lines since the last call, as JSON `[{ tick, warning, text }]`: the command channel's and the probe's warnings and the loader's, each naming the fix.
    fn og_engine_take_log(&self, engine: u32) -> String;
    /// Write some fields of a resource as OGWire binary: the runtime's path for a write a publish build refuses (logged once per system). A Result.
    fn og_engine_write_resource(&self, world: u32, resource: String, value: Self::Bytes) -> Self::Bytes;
    /// A resource's packed layout, how the runtime reads and writes its fields as bytes: a Result of `{ epoch, size, fields: [{ name, kind, offset, size, readonly, capacity, variants, element }] }` (`kind`: f32, f64, u32, i32, bool, Vector2, Vector3, Quaternion, Color, Matrix4, handle, str, enum, or list: `element` one of f32, f64, u32, i32, handle and `capacity` its elements, a count lane first, each lane the element's size). Refused for og.Time and og.Rng, whose handles are computed, and for what is not a registered resource.
    fn og_engine_resource_layout(&self, world: u32, resource: String) -> Self::Bytes;
    /// A resource's packed bytes, then the layout epoch as a little-endian u32 (it moves when any layout is declared again: a new engine, a reload). Empty when refused (undeclared in the running system, not a resource): the runtime then asks og_world_resource for the reason.
    fn og_engine_read_resource(&self, world: u32, resource: String) -> Self::Bytes;
    /// Overwrite a resource with packed bytes followed by the layout epoch they were made with (as og_engine_read_resource answers): how the runtime flushes a handle's field writes, once before the next engine call and at the end of every system. Read-only fields keep their value. A Result; refused for a stale epoch, a wrong size, an invalid value or a resource the running system did not declare among its writes.
    fn og_engine_write_resource_bytes(&self, world: u32, resource: String, bytes: Self::Bytes) -> Self::Bytes;
    /// A component's number in this world (its schema id index): what og_engine_query_archetypes lists as an archetype's types and og_engine_view_column takes. 4294967295 for a name this world has not registered as a component. It holds until the layout epoch moves.
    fn og_engine_component_id(&self, world: u32, component: String) -> u32;
    /// A component's packed layout, as og_engine_resource_layout answers a resource's, with its number (`id`, og_engine_component_id's) and its fields in the order world.get answers them (by name). A Result; refused for a name this world has not registered as a component.
    fn og_engine_component_layout(&self, world: u32, component: String) -> Self::Bytes;
    /// world.get without text: write the packed bytes of a component (og_engine_component_id's number) of an entity to the start of the shared buffer, and answer the layout epoch they were read under. 0 when refused (no such entity or component, undeclared in the running system, a column a view holds): the runtime then asks og_world_get for the reason.
    fn og_engine_read_component(&self, world: u32, entity: f64, component: u32) -> u32;
    /// world.set without text: overwrite fields of a component the entity has from the shared buffer. The packed record is at the buffer's start; from the next word boundary after it come a count and that many (offset, size) word pairs, the byte ranges to take (the fields the value named); the rest keeps its value. `epoch` is the layout epoch the bytes were made with. The answer is the layout epoch now, and the write happened only when the two are equal. 0 when refused (as og_engine_read_component, or an invalid value): the runtime then calls og_world_set, which says why.
    fn og_engine_write_component(&self, world: u32, entity: f64, component: u32, epoch: u32) -> u32;
    /// Write a query's archetypes, from its `from`th, to the shared buffer as u32 words from word 0, and answer how many were written: the query's archetype count, how many follow, their tick and the layout epoch; then per archetype its view handle, its entity count, its type count and its types (og_engine_component_id's numbers). What did not fit is asked for with a later `from`. `from` 0 makes a world query's views (Query.archetypes outside systems).
    fn og_engine_query_archetypes(&self, query: u32, from: u32) -> u32;
    /// ArchetypeView.column: the columns of a component (og_engine_component_id's number) in a view, one per field in field order. A running system's view borrows them when first asked and holds them until the system returns. Empty when refused (a stale view, a component the system did not declare or the archetype lacks, a column borrowed otherwise).
    fn og_engine_view_column(&self, view: u32, component: u32) -> Self::Views;
    /// ArchetypeView.addScaled: target += source * scale over the view's rows (every row, or those its change filters pass), in place in the columns og_engine_view_column hands out, the fields given by their place in that call's answer. Each f32 element is computed in f64 and rounded once. A Result; refused, with nothing changed, as og_engine_view_column is, for a read-only target or for columns of different sizes.
    fn og_engine_view_add_scaled(&self, view: u32, target: u32, target_field: u32, source: u32, source_field: u32, scale: f64) -> Self::Bytes;
    /// Apply a binary UI source/computation patch batch. Replies are binary results in request order. Source values and the dependency graph belong to this engine; the TypeScript runtime executes requested computation IDs outside the engine lock.
    fn og_engine_ui_patch(&self, world: u32, bytes: Self::Bytes) -> Self::Bytes;
    /// The development inspector's panel since the last call, for the TSX panel the runtime mounts: its values as JSON while it is open and they changed, `null` once when it closed, empty when nothing changed (always empty in a publish build).
    fn og_engine_inspector_panel(&self, engine: u32) -> String;
    /// One event of the inspector's TSX panel, JSON `{ kind, name, row, value }`, done at the next frame: `click` and `changed` (a control's prop) as the panel names them, `input` and `commit` of a field part's text, `cancel`, `focus` and `blur` of a text box, `panel` (the panel's node). False for a malformed event or a publish build.
    fn og_engine_inspector_event(&self, engine: u32, event: String) -> bool;
    /// The platform calls (IDL `platform`) made since the last call, oldest first, as JSON `[{ request, method, args, tick }]`. The host answers each but `telemetry` (one-way) with og_platform_answer.
    fn og_platform_take(&self, engine: u32) -> String;
    /// Answer one platform call: JSON `{ ok: true, data }` or `{ ok: false, error: { code, message, retryable } }`. It is applied at the start of the next tick (og.platform sends PlatformAnswered). False for an unknown, one-way or answered request, or a malformed answer.
    fn og_platform_answer(&self, engine: u32, request: u32, answer: String) -> bool;
    /// Say what answers this engine's platform calls: JSON `{ host, capabilities }` (`player`, `local` or `none`; the methods it answers), as og.platform.info reports.
    fn og_platform_set_host(&self, engine: u32, info: String);
    /// Unasked host input for og.platform (docs/design.md §2.8): `{ kind, data, time? }`, kind `purchase` (a purchase settled: `{ purchase, product, quantity, state }`), `entitlements` (`{ entitlements }`, changed without a call) or `invite` (`{ invite, from, payload, time }`). Applied at the start of the next tick (og.PlatformNotice) and logged with the answers. False for a malformed notice or an unknown kind.
    fn og_platform_notify(&self, engine: u32, notice: String) -> bool;
    /// The room ops (IDL `platform` rooms, og.net's lockstep) made since the last call, oldest first, as JSON `[op]`: `{ op: "create", name, capacity }`, `{ op: "join", room, name }`, `{ op: "leave" }`, `{ op: "send", to?, channel?, data? | bytes? }` (bytes base64; a channel starting `og.` is the engine's own). The host carries each in order (docs/design.md §2.8).
    fn og_room_take(&self, engine: u32) -> String;
    /// One room event from the host, JSON: `{ type: "joined", room, peer, peers: [{ peer, name }] }`, `{ type: "peer_joined", peer, name }`, `{ type: "peer_left", peer }`, `{ type: "message", from, channel?, data? | bytes? }`, `{ type: "left", reason }` or `{ type: "error", op, code, message }`. Lockstep's messages act between ticks at once; the game's events are sent at the start of the next tick. False for a malformed event.
    fn og_room_deliver(&self, engine: u32, event: String) -> bool;
    /// Say what carries this engine's rooms: JSON `{ host, join? }` (`relay`, `player` or `none`), as og.platform.roomInfo reports; with `none` roomCreate and roomJoin are refused. `join` is the room a Play link named (`?room=<id>`): the engine joins it once, itself, and og.RoomJoined answers.
    fn og_room_set_host(&self, engine: u32, info: String);
    /// The shared-world ops (IDL `shared`) made since the last call, oldest first, as JSON `[op]`: `{ op: "connect", world, reconnect }` (ask the session provider for a connection and open it; `reconnect` after a lost one), `{ op: "send", bytes }` (one binary message, base64, on the open connection) or `{ op: "close" }`. The host carries each in order (docs/design.md §2.12).
    fn og_shared_take(&self, engine: u32) -> String;
    /// One shared-world event from the host, JSON: `{ type: "host", host }` (what carries sessions here: the provider's name, or `none`), `{ type: "open", transport, token }` (connected; the token is the provider's, sent in hello as it is), `{ type: "message", bytes }` (base64), `{ type: "closed", reason }` or `{ type: "refused", code, message }` (the provider refused). Applied at the start of the next tick and journaled (og.platform.journal) without the token. False for a malformed event.
    fn og_shared_deliver(&self, engine: u32, event: String) -> bool;
    /// Name the content base og.load.data reads catalogs from, for an engine created with `contentLater`: a page that learns it from its Player's hello. Empty for none: waiting data loads then fail `unavailable`. Until it is named they stay pending (30 s at most on the web).
    fn og_engine_set_content(&self, engine: u32, base: String);
    /// Turn an engine's trace on or off (`og run --trace`, the shell's `trace()`). Engine 0xffffffff is the loads made before an engine exists: its boot scene's.
    fn og_engine_trace(&self, engine: u32, on: bool);
    /// The trace's spans since the last take, as JSON `{ now, events }`: Chrome trace events on the engine's clock. `last` waits for the GPU's frames in flight where the host can (natively; the web's arrive in a later take).
    fn og_engine_trace_take(&self, engine: u32, last: bool) -> String;
    /// Turn an engine's performance record on (a fresh one) or off (`og run --perf`, the shell's `perf()`).
    fn og_engine_perf(&self, engine: u32, on: bool);
    /// The performance record's report so far, as JSON `{ json, text }`: each line's mean, median, p95, p99 and max, flagged against `budgets` (a JSON object of line to milliseconds), and the hitches with their causes. The record is the engine's only one of frame times: `frame interval` (a presenting host's, og_present_frame's) and `frame work` are its lines.
    fn og_engine_perf_report(&self, engine: u32, budgets: String) -> String;
    /// The performance record's frames since the last call, binned (field telemetry's `frames`): JSON `{ count, ms, bins, interval, work, hitches, longHitches, max }`, `bins` the 11 upper edges in ms (8.4 to 250) and `interval` and `work` 12 counts each, the last above 250 ms. A hitch is a frame whose interval is more than twice the median of the 64 before it, a long one also 250 ms or more. `null` while the record is off.
    fn og_engine_perf_frames(&self, engine: u32) -> String;
}

/// What a presenting host tells the engine and asks of it: the frames it shows on a display.
pub trait Present: Wire {
    /// One display frame of a presenting host at `now_ms`, the host's monotonic clock (requestAnimationFrame's timestamp, the desktop window loop's). The engine keeps the frame cap (og.render.setDisplay, DisplayInfo.maxFps) by drawing only some display frames, measures the display's interval from these timestamps unless og_present_refresh told it, and runs a drawn one as og_engine_frame with the time since the last drawn one, which the performance record takes as its interval. JSON: og_engine_frame's answer with `drawn: true`, or `{ ok: true, drawn: false }`; both with `nextMs`, the host time the next frame to draw is due, which a host without a display callback waits until (winit's ControlFlow::WaitUntil). A host calls it on every display frame, drawn or not, and names its locale at og_engine_create (`locale`).
    fn og_present_frame(&self, engine: u32, now_ms: f64) -> String;
    /// The clock stopped, held or went on (play paused or resumed, a probe capture's wait): the next og_present_frame draws, and is handed no time from before.
    fn og_present_resume(&self, engine: u32);
    /// The display's refresh rate as the host reads it from the display (the desktop window's monitor), Hz; 0 or less is unknown. A host that does not tell it calls og_present_frame on every display frame (requestAnimationFrame), whose timestamps measure it.
    fn og_present_refresh(&self, engine: u32, hz: f64);
    /// The host's window went fullscreen or left it (the page's fullscreenchange, the desktop window): DisplayInfo.fullscreen, and the player's setting follows it, so a player who leaves with Escape finds Fullscreen off. The frame answer's `fullscreen` is what the player asks for, which the host carries out.
    fn og_present_fullscreen(&self, engine: u32, on: bool);
}

/// `reflect`: packages/knowledge/wiki/reflect.md.
pub trait ReflectApi: Wire {
    /// `defineComponent`
    fn og_reflect_define_component(&self, name: String, fields: Self::Bytes) -> Self::Bytes;
    /// `defineResource`
    fn og_reflect_define_resource(&self, name: String, fields: Self::Bytes) -> Self::Bytes;
    /// `defineEvent`
    fn og_reflect_define_event(&self, name: String, fields: Self::Bytes) -> Self::Bytes;
}

/// `world`: packages/knowledge/wiki/world.md.
pub trait WorldApi: Wire {
    /// `SaveEdit.version`
    fn og_save_edit_get_version(&self, save_edit: u32) -> u32;
    /// `SaveEdit.types`
    fn og_save_edit_types(&self, save_edit: u32) -> Self::Bytes;
    /// `SaveEdit.records`
    fn og_save_edit_records(&self, save_edit: u32, name: String) -> Self::Bytes;
    /// `SaveEdit.setRecords`
    fn og_save_edit_set_records(&self, save_edit: u32, name: String, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `SaveEdit.renameType`
    fn og_save_edit_rename_type(&self, save_edit: u32, from: String, to: String) -> Self::Bytes;
    /// `SaveEdit.renameField`
    fn og_save_edit_rename_field(&self, save_edit: u32, name: String, from: String, to: String) -> Self::Bytes;
    /// `SaveEdit.dropType`
    fn og_save_edit_drop_type(&self, save_edit: u32, name: String) -> Self::Bytes;
    /// `SaveEdit.spawn`
    fn og_save_edit_spawn(&self, save_edit: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `SaveEdit.text`
    fn og_save_edit_text(&self, save_edit: u32) -> Self::Bytes;
    /// `SaveEdit.close`
    fn og_save_edit_close(&self, save_edit: u32);
    /// `SpatialIndex.count`
    fn og_spatial_index_get_count(&self, spatial_index: u32) -> u32;
    /// `SpatialIndex.within`
    fn og_spatial_index_within(&self, spatial_index: u32, center: Self::Bytes, radius: f64) -> Self::Bytes;
    /// `SpatialIndex.nearest`
    fn og_spatial_index_nearest(&self, spatial_index: u32, center: Self::Bytes, count: u32) -> Self::Bytes;
    /// `World.tick`
    fn og_world_get_tick(&self, world: u32) -> u32;
    /// `World.spawn`
    fn og_world_spawn(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `World.despawn`
    fn og_world_despawn(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `World.alive`
    fn og_world_alive(&self, world: u32, entity: f64) -> bool;
    /// `World.has`
    fn og_world_has(&self, world: u32, entity: f64, component: String) -> bool;
    /// `World.insert`
    fn og_world_insert(&self, world: u32, entity: f64, component: String, value: Option<Self::Bytes>) -> Self::Bytes;
    /// `World.remove`
    fn og_world_remove(&self, world: u32, entity: f64, component: String) -> Self::Bytes;
    /// `World.get`
    fn og_world_get(&self, world: u32, entity: f64, component: String) -> Self::Bytes;
    /// `World.set`
    fn og_world_set(&self, world: u32, entity: f64, component: String, value: Self::Bytes) -> Self::Bytes;
    /// `World.resource`
    fn og_world_resource(&self, world: u32, resource: String) -> Self::Bytes;
    /// `World.children`
    fn og_world_children(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `World.removed`
    fn og_world_removed(&self, world: u32, component: String) -> Self::Bytes;
    /// `World.spatial`
    fn og_world_spatial(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `World.state`
    fn og_world_state(&self, world: u32, name: String) -> Self::Bytes;
    /// `World.setState`
    fn og_world_set_state(&self, world: u32, name: String, value: String) -> Self::Bytes;
    /// `World.find`
    fn og_world_find(&self, world: u32, name: String) -> Self::Bytes;
    /// `World.prefabOf`
    fn og_world_prefab_of(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `World.nameOf`
    fn og_world_name_of(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `World.setName`
    fn og_world_set_name(&self, world: u32, entity: f64, name: String) -> Self::Bytes;
    /// `World.query`
    fn og_world_query(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `World.events`
    fn og_world_events(&self, world: u32, event: String) -> Self::Bytes;
    /// `World.emit`
    fn og_world_emit(&self, world: u32, event: String, payload: Self::Bytes) -> Self::Bytes;
    /// `World.instantiate`
    fn og_world_instantiate(&self, world: u32, asset: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `World.snapshot`
    fn og_world_snapshot(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `World.openSave`
    fn og_world_open_save(&self, world: u32, save: String) -> Self::Bytes;
    /// `World.restore`
    fn og_world_restore(&self, world: u32, save: String, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `Query.count`
    fn og_query_count(&self, query: u32) -> u32;
    /// `ArchetypeView.count`
    fn og_archetype_view_get_count(&self, archetype_view: u32) -> u32;
    /// `ArchetypeView.tick`
    fn og_archetype_view_get_tick(&self, archetype_view: u32) -> u32;
    /// `ArchetypeView.entities`
    fn og_archetype_view_get_entities(&self, archetype_view: u32) -> Self::Array;
    /// `ArchetypeView.rows`
    fn og_archetype_view_get_rows(&self, archetype_view: u32) -> Self::Array;
    /// `ArchetypeView.entity`
    fn og_archetype_view_entity(&self, archetype_view: u32, index: u32) -> f64;
}

/// `system`: packages/knowledge/wiki/system.md.
pub trait SystemApi: Wire {
    /// `Hook.name`
    fn og_hook_get_name(&self, hook: u32) -> String;
    /// `defineHook`
    fn og_system_define_hook(&self, name: String, component: String, desc: Self::Bytes, run: u32) -> u32;
    /// `System.name`
    fn og_system_get_name(&self, system: u32) -> String;
    /// `System.reads`
    fn og_system_get_reads(&self, system: u32) -> Self::Bytes;
    /// `System.writes`
    fn og_system_get_writes(&self, system: u32) -> Self::Bytes;
    /// `defineSystem`
    fn og_system_define_system(&self, name: String, desc: Self::Bytes, run: u32) -> u32;
}

/// `game`: packages/knowledge/wiki/game.md.
pub trait GameApi: Wire {
    /// `Game.tick`
    fn og_game_get_tick(&self, game: u32) -> u32;
    /// `Game.systems`
    fn og_game_get_systems(&self, game: u32) -> Self::Bytes;
    /// `og.game`
    fn og_game_game(&self, desc: Option<Self::Bytes>) -> u32;
}

/// `transform`: packages/knowledge/wiki/transform.md.
pub trait TransformApi: Wire {
    /// `og.transform.compose`
    fn og_transform_compose(&self, position: Self::Bytes, quaternion: Self::Bytes, scale: Self::Bytes) -> Self::Bytes;
    /// `og.transform.decompose`
    fn og_transform_decompose(&self, matrix: Self::Bytes) -> Self::Bytes;
    /// `og.transform.matrixWorld`
    fn og_transform_matrix_world(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.transform.lookAt`
    fn og_transform_look_at(&self, eye: Self::Bytes, target: Self::Bytes, up: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.transform.face`
    fn og_transform_face(&self, position: Self::Bytes, target: Self::Bytes, up: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.transform.forward`
    fn og_transform_forward(&self, quaternion: Self::Bytes) -> Self::Bytes;
    /// `og.transform.right`
    fn og_transform_right(&self, quaternion: Self::Bytes) -> Self::Bytes;
    /// `og.transform.up`
    fn og_transform_up(&self, quaternion: Self::Bytes) -> Self::Bytes;
    /// `og.transform.cameraForward`
    fn og_transform_camera_forward(&self, quaternion: Self::Bytes) -> Self::Bytes;
    /// `og.transform.cameraRight`
    fn og_transform_camera_right(&self, quaternion: Self::Bytes) -> Self::Bytes;
    /// `og.transform.heading`
    fn og_transform_heading(&self, quaternion: Self::Bytes) -> f64;
    /// `og.transform.fromHeading`
    fn og_transform_from_heading(&self, heading: f64) -> Self::Bytes;
    /// `og.transform.face2d`
    fn og_transform_face2d(&self, position: Self::Bytes, target: Self::Bytes) -> Self::Bytes;
    /// `og.transform.forward2d`
    fn og_transform_forward2d(&self, quaternion: Self::Bytes) -> Self::Bytes;
    /// `og.transform.heading2d`
    fn og_transform_heading2d(&self, quaternion: Self::Bytes) -> f64;
    /// `og.transform.fromHeading2d`
    fn og_transform_from_heading2d(&self, heading: f64) -> Self::Bytes;
    /// `og.transform.fromAxisAngle`
    fn og_transform_from_axis_angle(&self, axis: Self::Bytes, angle: f64) -> Self::Bytes;
}

/// `time`: packages/knowledge/wiki/time.md.
pub trait TimeApi: Wire {
    /// `og.time.setScale`
    fn og_time_set_scale(&self, world: u32, scale: f64) -> Self::Bytes;
    /// `og.time.hitStop`
    fn og_time_hit_stop(&self, world: u32, ticks: u32) -> Self::Bytes;
    /// `og.time.setGroupScale`
    fn og_time_set_group_scale(&self, world: u32, group: u32, scale: f64) -> Self::Bytes;
    /// `og.time.groupDt`
    fn og_time_group_dt(&self, world: u32, entity: f64) -> f64;
}

/// `rng`: packages/knowledge/wiki/rng.md.
pub trait RngApi: Wire {
    /// `RngStream.seed`
    fn og_rng_stream_get_seed(&self, rng_stream: u32) -> u32;
    /// `RngStream.next`
    fn og_rng_stream_next(&self, rng_stream: u32) -> f64;
    /// `RngStream.range`
    fn og_rng_stream_range(&self, rng_stream: u32, low: f64, high: f64) -> f64;
    /// `RngStream.integer`
    fn og_rng_stream_integer(&self, rng_stream: u32, low: i32, high: i32) -> i32;
    /// `RngStream.chance`
    fn og_rng_stream_chance(&self, rng_stream: u32, p: f64) -> bool;
    /// `RngStream.weighted`
    fn og_rng_stream_weighted(&self, rng_stream: u32, weights: Self::Bytes) -> i32;
    /// `RngStream.permutation`
    fn og_rng_stream_permutation(&self, rng_stream: u32, n: u32) -> Self::Bytes;
    /// `RngStream.fork`
    fn og_rng_stream_fork(&self, rng_stream: u32, label: String) -> u32;
    /// `Rng.next`
    fn og_rng_next(&self, world: u32) -> f64;
    /// `Rng.range`
    fn og_rng_range(&self, world: u32, low: f64, high: f64) -> f64;
    /// `Rng.integer`
    fn og_rng_integer(&self, world: u32, low: i32, high: i32) -> i32;
    /// `Rng.chance`
    fn og_rng_chance(&self, world: u32, p: f64) -> bool;
    /// `Rng.weighted`
    fn og_rng_weighted(&self, world: u32, weights: Self::Bytes) -> i32;
    /// `Rng.permutation`
    fn og_rng_permutation(&self, world: u32, n: u32) -> Self::Bytes;
    /// `Rng.fork`
    fn og_rng_fork(&self, world: u32, label: String) -> u32;
    /// `Rng.reset`
    fn og_rng_reset(&self, world: u32);
}

/// `procgen`: packages/knowledge/wiki/procgen.md.
pub trait ProcgenApi: Wire {
    /// `og.procgen.noise`
    fn og_procgen_noise(&self, desc: Self::Bytes, x: f64, y: f64, z: f64) -> Self::Bytes;
    /// `og.procgen.noiseGrad`
    fn og_procgen_noise_grad(&self, desc: Self::Bytes, x: f64, y: f64, z: f64) -> Self::Bytes;
    /// `og.procgen.curlNoise`
    fn og_procgen_curl_noise(&self, desc: Self::Bytes, x: f64, y: f64, z: f64) -> Self::Bytes;
    /// `og.procgen.worley`
    fn og_procgen_worley(&self, seed: u32, x: f64, y: f64, z: f64, three_d: bool, sites: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.noiseGrid`
    fn og_procgen_noise_grid(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.poissonDisk`
    fn og_procgen_poisson_disk(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.place`
    fn og_procgen_place(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.bsp`
    fn og_procgen_bsp(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.wfc`
    fn og_procgen_wfc(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.caves`
    fn og_procgen_caves(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.roomGraph`
    fn og_procgen_room_graph(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.wfcOverlap`
    fn og_procgen_wfc_overlap(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.heightmap`
    fn og_procgen_heightmap(&self, desc: Option<Self::Bytes>, heights: Option<Self::Bytes>, preserve: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.terrainTile`
    fn og_procgen_terrain_tile(&self, desc: Self::Bytes, x: u32, z: u32, heights: Option<Self::Bytes>, preserve: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.terrainVolume`
    fn og_procgen_terrain_volume(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.splineConform`
    fn og_procgen_spline_conform(&self, desc: Option<Self::Bytes>, section: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.splineAlong`
    fn og_procgen_spline_along(&self, desc: Option<Self::Bytes>, along: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.splineRibbon`
    fn og_procgen_spline_ribbon(&self, desc: Option<Self::Bytes>, ribbon: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.building`
    fn og_procgen_building(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.modular`
    fn og_procgen_modular(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.plant`
    fn og_procgen_plant(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.procgen.fracture`
    fn og_procgen_fracture(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
}

/// `input`: packages/knowledge/wiki/input.md.
pub trait InputApi: Wire {
    /// `og.input.intent`
    fn og_input_intent(&self, world: u32, event: String, payload: Self::Bytes) -> Self::Bytes;
    /// `og.input.takeIntents`
    fn og_input_take_intents(&self, world: u32) -> Self::Bytes;
    /// `og.input.replayIntent`
    fn og_input_replay_intent(&self, world: u32, intent: Self::Bytes) -> Self::Bytes;
    /// `og.input.defineAction`
    fn og_input_define_action(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.actions`
    fn og_input_actions(&self, world: u32) -> Self::Bytes;
    /// `og.input.action`
    fn og_input_action(&self, world: u32, name: String) -> Self::Bytes;
    /// `og.input.consume`
    fn og_input_consume(&self, world: u32, name: String) -> bool;
    /// `og.input.isActionDown`
    fn og_input_is_action_down(&self, world: u32, name: String) -> bool;
    /// `og.input.isActionJustPressed`
    fn og_input_is_action_just_pressed(&self, world: u32, name: String) -> bool;
    /// `og.input.isActionJustReleased`
    fn og_input_is_action_just_released(&self, world: u32, name: String) -> bool;
    /// `og.input.isActionLongPressed`
    fn og_input_is_action_long_pressed(&self, world: u32, name: String) -> bool;
    /// `og.input.actionValue`
    fn og_input_action_value(&self, world: u32, name: String) -> f64;
    /// `og.input.actionVector`
    fn og_input_action_vector(&self, world: u32, name: String) -> Self::Bytes;
    /// `og.input.moveRelative`
    fn og_input_move_relative(&self, world: u32, name: String, camera: Self::Bytes) -> Self::Bytes;
    /// `og.input.setActionMaps`
    fn og_input_set_action_maps(&self, world: u32, action_maps: Self::Bytes);
    /// `og.input.actionMaps`
    fn og_input_action_maps(&self, world: u32) -> Self::Bytes;
    /// `og.input.rebind`
    fn og_input_rebind(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.conflicts`
    fn og_input_conflicts(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.resetBindings`
    fn og_input_reset_bindings(&self, world: u32, action: Option<String>) -> Self::Bytes;
    /// `og.input.setToggle`
    fn og_input_set_toggle(&self, world: u32, action: String, on: bool) -> Self::Bytes;
    /// `og.input.saveBindings`
    fn og_input_save_bindings(&self, world: u32) -> String;
    /// `og.input.loadBindings`
    fn og_input_load_bindings(&self, world: u32, text: String) -> Self::Bytes;
    /// `og.input.startCapture`
    fn og_input_start_capture(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.capture`
    fn og_input_capture(&self, world: u32) -> Self::Bytes;
    /// `og.input.cancelCapture`
    fn og_input_cancel_capture(&self, world: u32);
    /// `og.input.applyCapture`
    fn og_input_apply_capture(&self, world: u32, policy: Option<String>) -> Self::Bytes;
    /// `og.input.glyph`
    fn og_input_glyph(&self, world: u32, action: String, device: Option<String>) -> Self::Bytes;
    /// `og.input.glyphs`
    fn og_input_glyphs(&self, world: u32, action: String, device: Option<String>) -> Self::Bytes;
    /// `og.input.controlGlyph`
    fn og_input_control_glyph(&self, control: String, device: Option<String>) -> Self::Bytes;
    /// `og.input.device`
    fn og_input_device(&self, world: u32) -> String;
    /// `og.input.padDevice`
    fn og_input_pad_device(&self, world: u32, pad: u32) -> Self::Bytes;
    /// `og.input.setDeadzones`
    fn og_input_set_deadzones(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.setSensitivity`
    fn og_input_set_sensitivity(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.sensitivity`
    fn og_input_sensitivity(&self, world: u32, action: String, device: Option<String>) -> Self::Bytes;
    /// `og.input.setKeyboardLayout`
    fn og_input_set_keyboard_layout(&self, labels: Self::Bytes);
    /// `og.input.keyboardLayout`
    fn og_input_keyboard_layout(&self) -> Self::Bytes;
    /// `og.input.setMouse`
    fn og_input_set_mouse(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.input.mouse`
    fn og_input_mouse(&self, world: u32) -> Self::Bytes;
    /// `og.input.rumble`
    fn og_input_rumble(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `Input.down`
    fn og_input_down(&self, world: u32, key: String) -> bool;
    /// `Input.justPressed`
    fn og_input_just_pressed(&self, world: u32, key: String) -> bool;
    /// `Input.justReleased`
    fn og_input_just_released(&self, world: u32, key: String) -> bool;
    /// `Input.axis`
    fn og_input_axis(&self, world: u32, negative: String, positive: String) -> f64;
    /// `Input.axis2`
    fn og_input_axis2(&self, world: u32, left: String, right: String, down: String, up: String) -> Self::Bytes;
    /// `Input.buttonDown`
    fn og_input_button_down(&self, world: u32, button: String) -> bool;
    /// `Input.buttonJustPressed`
    fn og_input_button_just_pressed(&self, world: u32, button: String) -> bool;
    /// `Input.buttonJustReleased`
    fn og_input_button_just_released(&self, world: u32, button: String) -> bool;
    /// `Pointers.down`
    fn og_pointers_down(&self, world: u32, id: u32) -> bool;
    /// `Pointers.justPressed`
    fn og_pointers_just_pressed(&self, world: u32, id: u32) -> bool;
    /// `Pointers.justReleased`
    fn og_pointers_just_released(&self, world: u32, id: u32) -> bool;
    /// `Pointers.position`
    fn og_pointers_position(&self, world: u32, id: u32) -> Self::Bytes;
    /// `Pointers.start`
    fn og_pointers_start(&self, world: u32, id: u32) -> Self::Bytes;
    /// `Pointers.count`
    fn og_pointers_count(&self, world: u32) -> u32;
    /// `Gamepad.connected`
    fn og_gamepad_connected(&self, world: u32, pad: Option<u32>) -> bool;
    /// `Gamepad.down`
    fn og_gamepad_down(&self, world: u32, button: String, pad: Option<u32>) -> bool;
    /// `Gamepad.justPressed`
    fn og_gamepad_just_pressed(&self, world: u32, button: String, pad: Option<u32>) -> bool;
    /// `Gamepad.justReleased`
    fn og_gamepad_just_released(&self, world: u32, button: String, pad: Option<u32>) -> bool;
    /// `Gamepad.axis`
    fn og_gamepad_axis(&self, world: u32, axis: String, pad: Option<u32>) -> f64;
}

/// `camera`: packages/knowledge/wiki/camera.md.
pub trait CameraApi: Wire {
    /// `Camera.lookAt`
    fn og_camera_look_at(&self, world: u32, target: Self::Bytes);
    /// `Camera.worldToScreen`
    fn og_camera_world_to_screen(&self, world: u32, point: Self::Bytes) -> Self::Bytes;
    /// `Camera.screenToRay`
    fn og_camera_screen_to_ray(&self, world: u32, x: f64, y: f64) -> Self::Bytes;
    /// `og.camera.shake`
    fn og_camera_shake(&self, world: u32, trauma: f64) -> Self::Bytes;
    /// `og.camera.punch`
    fn og_camera_punch(&self, world: u32, amount: f64) -> Self::Bytes;
    /// `og.camera.kick`
    fn og_camera_kick(&self, world: u32, direction: Self::Bytes, distance: f64) -> Self::Bytes;
}

/// `render`: packages/knowledge/wiki/render.md.
pub trait RenderApi: Wire {
    /// `og.render.snap`
    fn og_render_snap(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.render.snapCamera`
    fn og_render_snap_camera(&self, world: u32);
    /// `og.render.compile`
    fn og_render_compile(&self, world: u32);
    /// `og.render.reveal`
    fn og_render_reveal(&self, world: u32, entity: f64, seconds: f64) -> Self::Bytes;
    /// `og.render.ribbon`
    fn og_render_ribbon(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.sprite`
    fn og_render_sprite(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.floatingText`
    fn og_render_floating_text(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.measureText`
    fn og_render_measure_text(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.boxGeometry`
    fn og_render_box_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.planeGeometry`
    fn og_render_plane_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.sphereGeometry`
    fn og_render_sphere_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.standardMaterial`
    fn og_render_standard_material(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.updateMaterial`
    fn og_render_update_material(&self, world: u32, material: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.shaderMaterial`
    fn og_render_shader_material(&self, world: u32, shader: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.setMaterialShader`
    fn og_render_set_material_shader(&self, world: u32, material: f64, shader: Self::Bytes) -> Self::Bytes;
    /// `og.render.setShaderParam`
    fn og_render_set_shader_param(&self, world: u32, material: f64, name: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.render.applyLook`
    fn og_render_apply_look(&self, world: u32, look: f64) -> Self::Bytes;
    /// `og.render.applyQuality`
    fn og_render_apply_quality(&self, world: u32, preset: String) -> Self::Bytes;
    /// `og.render.setDisplay`
    fn og_render_set_display(&self, world: u32, settings: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.resetDisplay`
    fn og_render_reset_display(&self, world: u32) -> Self::Bytes;
    /// `og.render.display`
    fn og_render_display(&self, world: u32) -> Self::Bytes;
    /// `og.render.look`
    fn og_render_look(&self, world: u32) -> Self::Bytes;
    /// `og.render.capabilities`
    fn og_render_capabilities(&self, world: u32) -> Self::Bytes;
    /// `og.render.text`
    fn og_render_text(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.bufferGeometry`
    fn og_render_buffer_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.updateGeometry`
    fn og_render_update_geometry(&self, world: u32, geometry: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.geometryInfo`
    fn og_render_geometry_info(&self, world: u32, geometry: f64) -> Self::Bytes;
    /// `og.render.cylinderGeometry`
    fn og_render_cylinder_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.coneGeometry`
    fn og_render_cone_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.capsuleGeometry`
    fn og_render_capsule_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.torusGeometry`
    fn og_render_torus_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.ringGeometry`
    fn og_render_ring_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.circleGeometry`
    fn og_render_circle_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.tubeGeometry`
    fn og_render_tube_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.shapeGeometry`
    fn og_render_shape_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.extrudeGeometry`
    fn og_render_extrude_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.latheGeometry`
    fn og_render_lathe_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.polyhedronGeometry`
    fn og_render_polyhedron_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.icosahedronGeometry`
    fn og_render_icosahedron_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.dodecahedronGeometry`
    fn og_render_dodecahedron_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.octahedronGeometry`
    fn og_render_octahedron_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.tetrahedronGeometry`
    fn og_render_tetrahedron_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.rockGeometry`
    fn og_render_rock_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.sweepGeometry`
    fn og_render_sweep_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.csgGeometry`
    fn og_render_csg_geometry(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.mergeGeometries`
    fn og_render_merge_geometries(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.lines`
    fn og_render_lines(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.points`
    fn og_render_points(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.raycast`
    fn og_render_raycast(&self, world: u32, ray: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.light2dAt`
    fn og_render_light2d_at(&self, world: u32, point: Self::Bytes, layers: Option<u32>) -> Self::Bytes;
    /// `og.render.renderTarget`
    fn og_render_render_target(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.render.setPostParam`
    fn og_render_set_post_param(&self, world: u32, post: f64, name: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.render.postErrors`
    fn og_render_post_errors(&self, world: u32) -> Self::Bytes;
    /// `og.render.bakedLighting`
    fn og_render_baked_lighting(&self, world: u32) -> Self::Bytes;
}

/// `load`: packages/knowledge/wiki/load.md.
pub trait LoadApi: Wire {
    /// `og.load.field`
    fn og_load_field(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.bundle`
    fn og_load_bundle(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.bundleInfo`
    fn og_load_bundle_info(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.progress`
    fn og_load_progress(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.defaultBundle`
    fn og_load_default_bundle(&self, world: u32) -> Self::Bytes;
    /// `og.load.gltf`
    fn og_load_gltf(&self, world: u32, path: String, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.load.scene`
    fn og_load_scene(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.prefab`
    fn og_load_prefab(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.font`
    fn og_load_font(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.fontInfo`
    fn og_load_font_info(&self, world: u32, font: f64) -> Self::Bytes;
    /// `og.load.sound`
    fn og_load_sound(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.lut`
    fn og_load_lut(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.environment`
    fn og_load_environment(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.environmentSun`
    fn og_load_environment_sun(&self, world: u32, map: f64, rotation: Option<f64>, intensity: Option<f64>) -> Self::Bytes;
    /// `og.load.emitter`
    fn og_load_emitter(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.effect`
    fn og_load_effect(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.shader`
    fn og_load_shader(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.post`
    fn og_load_post(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.vector`
    fn og_load_vector(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.uiMaterial`
    fn og_load_ui_material(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.texture`
    fn og_load_texture(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.textureArray`
    fn og_load_texture_array(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.style`
    fn og_load_style(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.look`
    fn og_load_look(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.lookInfo`
    fn og_load_look_info(&self, world: u32, look: f64) -> Self::Bytes;
    /// `og.load.palette`
    fn og_load_palette(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.soundInfo`
    fn og_load_sound_info(&self, world: u32, sound: f64) -> Self::Bytes;
    /// `og.load.status`
    fn og_load_status(&self, world: u32, asset: f64) -> String;
    /// `og.load.error`
    fn og_load_error(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.gltfInfo`
    fn og_load_gltf_info(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.animation`
    fn og_load_animation(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.animgraph`
    fn og_load_animgraph(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.rig`
    fn og_load_rig(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.flipbook`
    fn og_load_flipbook(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.tilemap`
    fn og_load_tilemap(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.video`
    fn og_load_video(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.videoInfo`
    fn og_load_video_info(&self, world: u32, video: f64) -> Self::Bytes;
    /// `og.load.timeline`
    fn og_load_timeline(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.vfx`
    fn og_load_vfx(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.rig2d`
    fn og_load_rig2d(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.load.imageData`
    fn og_load_image_data(&self, world: u32, name: String, bytes: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.load.gltfData`
    fn og_load_gltf_data(&self, world: u32, name: String, bytes: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.load.environmentData`
    fn og_load_environment_data(&self, world: u32, name: String, bytes: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.load.data`
    fn og_load_data(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.load.dataJson`
    fn og_load_data_json(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.dataBytes`
    fn og_load_data_bytes(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.pack`
    fn og_load_pack(&self, world: u32, entry: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.load.environmentInfo`
    fn og_load_environment_info(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.release`
    fn og_load_release(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.imageInfo`
    fn og_load_image_info(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.load.completions`
    fn og_load_completions(&self, world: u32) -> Self::Bytes;
    /// `og.load.replayCompletions`
    fn og_load_replay_completions(&self, world: u32, completions: Self::Bytes) -> Self::Bytes;
}

/// `physics`: packages/knowledge/wiki/physics.md.
pub trait PhysicsApi: Wire {
    /// `og.physics.resizeCharacter`
    fn og_physics_resize_character(&self, world: u32, entity: f64, height: f64, radius: f64) -> Self::Bytes;
    /// `og.physics.water`
    fn og_physics_water(&self, world: u32, point: Self::Bytes) -> Self::Bytes;
    /// `og.physics.waterHeight`
    fn og_physics_water_height(&self, world: u32, entity: f64, x: f64, z: f64) -> Self::Bytes;
    /// `og.physics.castRay`
    fn og_physics_cast_ray(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.castRayAll`
    fn og_physics_cast_ray_all(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.projectPoint`
    fn og_physics_project_point(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.castShape`
    fn og_physics_cast_shape(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.castShapeAll`
    fn og_physics_cast_shape_all(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.overlap`
    fn og_physics_overlap(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.overlapPoint`
    fn og_physics_overlap_point(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.massProperties`
    fn og_physics_mass_properties(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.velocityAtPoint`
    fn og_physics_velocity_at_point(&self, world: u32, entity: f64, point: Self::Bytes) -> Self::Bytes;
    /// `og.physics.sensorContents`
    fn og_physics_sensor_contents(&self, world: u32, sensor: f64) -> Self::Bytes;
    /// `og.physics.applyForce`
    fn og_physics_apply_force(&self, world: u32, entity: f64, force: Self::Bytes, point: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.applyImpulse`
    fn og_physics_apply_impulse(&self, world: u32, entity: f64, impulse: Self::Bytes, point: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.applyTorque`
    fn og_physics_apply_torque(&self, world: u32, entity: f64, torque: Self::Bytes) -> Self::Bytes;
    /// `og.physics.applyTorqueImpulse`
    fn og_physics_apply_torque_impulse(&self, world: u32, entity: f64, torque: Self::Bytes) -> Self::Bytes;
    /// `og.physics.setMesh`
    fn og_physics_set_mesh(&self, world: u32, mesh: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.ropePoints`
    fn og_physics_rope_points(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.garmentPoints`
    fn og_physics_garment_points(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.clothPoints`
    fn og_physics_cloth_points(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.softBodyPoints`
    fn og_physics_soft_body_points(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.fluidParticles`
    fn og_physics_fluid_particles(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.fluid3dParticles`
    fn og_physics_fluid3d_particles(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.vehicleWheels`
    fn og_physics_vehicle_wheels(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.ragdollRigFromSkeleton`
    fn og_physics_ragdoll_rig_from_skeleton(&self, world: u32, skeleton: f64, bones: Self::Bytes) -> Self::Bytes;
    /// `og.physics.setRagdollRig`
    fn og_physics_set_ragdoll_rig(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.physics.ragdollPose`
    fn og_physics_ragdoll_pose(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.physics.applyRagdollImpulse`
    fn og_physics_apply_ragdoll_impulse(&self, world: u32, entity: f64, bone_index: u32, impulse: Self::Bytes, point: Self::Bytes) -> Self::Bytes;
    /// `og.physics.stats`
    fn og_physics_stats(&self, world: u32) -> Self::Bytes;
}

/// `atmosphere`: packages/knowledge/wiki/atmosphere.md.
pub trait AtmosphereApi: Wire {
    /// `og.atmosphere.timeOfDay`
    fn og_atmosphere_time_of_day(&self, world: u32) -> f64;
    /// `og.atmosphere.season`
    fn og_atmosphere_season(&self, world: u32) -> Self::Bytes;
}

/// `anim`: packages/knowledge/wiki/anim.md.
pub trait AnimApi: Wire {
    /// `og.anim.getNodeMatrix`
    fn og_anim_get_node_matrix(&self, world: u32, entity: f64, node: u32) -> Self::Bytes;
    /// `og.anim.graph`
    fn og_anim_graph(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.anim.humanoid`
    fn og_anim_humanoid(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.anim.retarget`
    fn og_anim_retarget(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.anim.mirror`
    fn og_anim_mirror(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.anim.rig2dInfo`
    fn og_anim_rig2d_info(&self, world: u32, rig: f64) -> Self::Bytes;
    /// `og.anim.skeleton2dBoxes`
    fn og_anim_skeleton2d_boxes(&self, world: u32, entity: f64) -> Self::Bytes;
}

/// `tween`: packages/knowledge/wiki/tween.md.
pub trait TweenApi: Wire {
    /// `TweenTimeline.tween`
    fn og_tween_timeline_get_tween(&self, tween_timeline: u32) -> f64;
    /// `TweenTimeline.error`
    fn og_tween_timeline_get_error(&self, tween_timeline: u32) -> Self::Bytes;
    /// `TweenTimeline.to`
    fn og_tween_timeline_to(&self, tween_timeline: u32, targets: Self::Bytes, vars: Option<Self::Bytes>, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.from`
    fn og_tween_timeline_from(&self, tween_timeline: u32, targets: Self::Bytes, vars: Option<Self::Bytes>, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.fromTo`
    fn og_tween_timeline_from_to(&self, tween_timeline: u32, targets: Self::Bytes, vars: Option<Self::Bytes>, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.set`
    fn og_tween_timeline_set(&self, tween_timeline: u32, targets: Self::Bytes, vars: Option<Self::Bytes>, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.call`
    fn og_tween_timeline_call(&self, tween_timeline: u32, name: String, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.addLabel`
    fn og_tween_timeline_add_label(&self, tween_timeline: u32, label: String, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.add`
    fn og_tween_timeline_add(&self, tween_timeline: u32, child: Self::Bytes, position: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.play`
    fn og_tween_timeline_play(&self, tween_timeline: u32, from: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.pause`
    fn og_tween_timeline_pause(&self, tween_timeline: u32, at: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.resume`
    fn og_tween_timeline_resume(&self, tween_timeline: u32) -> u32;
    /// `TweenTimeline.reverse`
    fn og_tween_timeline_reverse(&self, tween_timeline: u32, from: Option<Self::Bytes>) -> u32;
    /// `TweenTimeline.restart`
    fn og_tween_timeline_restart(&self, tween_timeline: u32) -> u32;
    /// `TweenTimeline.seek`
    fn og_tween_timeline_seek(&self, tween_timeline: u32, position: Self::Bytes) -> u32;
    /// `TweenTimeline.progress`
    fn og_tween_timeline_progress(&self, tween_timeline: u32, value: Option<f64>) -> f64;
    /// `TweenTimeline.time`
    fn og_tween_timeline_time(&self, tween_timeline: u32) -> f64;
    /// `TweenTimeline.duration`
    fn og_tween_timeline_duration(&self, tween_timeline: u32) -> f64;
    /// `TweenTimeline.timeScale`
    fn og_tween_timeline_time_scale(&self, tween_timeline: u32, value: Option<f64>) -> f64;
    /// `TweenTimeline.isActive`
    fn og_tween_timeline_is_active(&self, tween_timeline: u32) -> bool;
    /// `TweenTimeline.kill`
    fn og_tween_timeline_kill(&self, tween_timeline: u32) -> bool;
    /// `og.tween.to`
    fn og_tween_to(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tween.from`
    fn og_tween_from(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tween.fromTo`
    fn og_tween_from_to(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tween.sequence`
    fn og_tween_sequence(&self, world: u32, steps: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tween.parallel`
    fn og_tween_parallel(&self, world: u32, tweens: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tween.timeline`
    fn og_tween_timeline(&self, world: u32, desc: Option<Self::Bytes>) -> u32;
    /// `og.tween.cancel`
    fn og_tween_cancel(&self, world: u32, tween: f64) -> bool;
    /// `og.tween.cancelEntity`
    fn og_tween_cancel_entity(&self, world: u32, entity: f64) -> u32;
    /// `og.tween.active`
    fn og_tween_active(&self, world: u32, tween: f64) -> bool;
    /// `og.tween.squash`
    fn og_tween_squash(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tween.flash`
    fn og_tween_flash(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
}

/// `tilemap`: packages/knowledge/wiki/tilemap.md.
pub trait TilemapApi: Wire {
    /// `og.tilemap.setTile`
    fn og_tilemap_set_tile(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tilemap.fill`
    fn og_tilemap_fill(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tilemap.create`
    fn og_tilemap_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tilemap.resize`
    fn og_tilemap_resize(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.tilemap.neighbours`
    fn og_tilemap_neighbours(&self, world: u32, map: f64, x: u32, y: u32) -> Self::Bytes;
    /// `og.tilemap.getTile`
    fn og_tilemap_get_tile(&self, world: u32, entity: f64, layer: String, x: u32, y: u32) -> i32;
    /// `og.tilemap.cellAt`
    fn og_tilemap_cell_at(&self, world: u32, entity: f64, point: Self::Bytes) -> Self::Bytes;
    /// `og.tilemap.cellCenter`
    fn og_tilemap_cell_center(&self, world: u32, entity: f64, x: u32, y: u32) -> Self::Bytes;
}

/// `audio`: packages/knowledge/wiki/audio.md.
pub trait AudioApi: Wire {
    /// `og.audio.playFeedback`
    fn og_audio_play_feedback(&self, world: u32, sound: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.audio.createSound`
    fn og_audio_create_sound(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.audio.synth`
    fn og_audio_synth(&self, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.audio.createSynthSound`
    fn og_audio_create_synth_sound(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.audio.outputLatency`
    fn og_audio_output_latency(&self, world: u32) -> f64;
}

/// `nav`: packages/knowledge/wiki/nav.md.
pub trait NavApi: Wire {
    /// `og.nav.grid`
    fn og_nav_grid(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.gridFromTilemap`
    fn og_nav_grid_from_tilemap(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.setCost`
    fn og_nav_set_cost(&self, world: u32, grid: f64, x: u32, y: u32, cost: u32) -> Self::Bytes;
    /// `og.nav.cellAt`
    fn og_nav_cell_at(&self, world: u32, grid: f64, point: Self::Bytes) -> Self::Bytes;
    /// `og.nav.findPath`
    fn og_nav_find_path(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.flowField`
    fn og_nav_flow_field(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.setFlowTargets`
    fn og_nav_set_flow_targets(&self, world: u32, field: f64, targets: Self::Bytes) -> Self::Bytes;
    /// `og.nav.flowAt`
    fn og_nav_flow_at(&self, world: u32, field: f64, point: Self::Bytes) -> Self::Bytes;
    /// `og.nav.load`
    fn og_nav_load(&self, world: u32, path: String, profile: Option<String>) -> Self::Bytes;
    /// `og.nav.build`
    fn og_nav_build(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.setObstacle`
    fn og_nav_set_obstacle(&self, world: u32, mesh: f64, id: u32, obstacle: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.carve`
    fn og_nav_carve(&self, world: u32, mesh: f64, id: u32, shape: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.setArea`
    fn og_nav_set_area(&self, world: u32, mesh: f64, id: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.setLink`
    fn og_nav_set_link(&self, world: u32, mesh: f64, id: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.setLinkOpen`
    fn og_nav_set_link_open(&self, world: u32, mesh: f64, id: u32, open: bool) -> Self::Bytes;
    /// `og.nav.finishLink`
    fn og_nav_finish_link(&self, world: u32, entity: f64) -> bool;
    /// `og.nav.nearest`
    fn og_nav_nearest(&self, world: u32, mesh: f64, point: Self::Bytes, extent: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.nav.pathOf`
    fn og_nav_path_of(&self, world: u32, entity: f64) -> Self::Bytes;
}

/// `ai`: packages/knowledge/wiki/ai.md.
pub trait AiApi: Wire {
    /// `og.ai.load`
    fn og_ai_load(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.ai.create`
    fn og_ai_create(&self, world: u32, definition: Self::Bytes) -> Self::Bytes;
    /// `og.ai.get`
    fn og_ai_get(&self, world: u32, entity: f64, key: String) -> Self::Bytes;
    /// `og.ai.set`
    fn og_ai_set(&self, world: u32, entity: f64, key: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.ai.restart`
    fn og_ai_restart(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.ai.finish`
    fn og_ai_finish(&self, world: u32, entity: f64, success: bool, action: Option<String>) -> bool;
    /// `og.ai.noise`
    fn og_ai_noise(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.ai.describe`
    fn og_ai_describe(&self, world: u32, entity: f64) -> Self::Bytes;
}

/// `story`: packages/knowledge/wiki/story.md.
pub trait StoryApi: Wire {
    /// `og.story.setSaliency`
    fn og_story_set_saliency(&self, world: u32, strategy: String) -> Self::Bytes;
    /// `og.story.load`
    fn og_story_load(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.story.start`
    fn og_story_start(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.story.view`
    fn og_story_view(&self, world: u32, conversation: u32) -> Self::Bytes;
    /// `og.story.graph`
    fn og_story_graph(&self, world: u32, dialogue: String) -> Self::Bytes;
    /// `og.story.history`
    fn og_story_history(&self, world: u32, conversation: u32) -> Self::Bytes;
    /// `og.story.conversations`
    fn og_story_conversations(&self, world: u32) -> Self::Bytes;
    /// `og.story.advance`
    fn og_story_advance(&self, world: u32, conversation: u32) -> Self::Bytes;
    /// `og.story.choose`
    fn og_story_choose(&self, world: u32, conversation: u32, index: u32) -> Self::Bytes;
    /// `og.story.stop`
    fn og_story_stop(&self, world: u32, conversation: u32) -> bool;
    /// `og.story.bark`
    fn og_story_bark(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.story.ambient`
    fn og_story_ambient(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.story.barks`
    fn og_story_barks(&self, world: u32) -> Self::Bytes;
    /// `og.story.get`
    fn og_story_get(&self, world: u32, name: String) -> Self::Bytes;
    /// `og.story.set`
    fn og_story_set(&self, world: u32, name: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.story.reset`
    fn og_story_reset(&self, world: u32);
    /// `og.story.startQuest`
    fn og_story_start_quest(&self, world: u32, id: String) -> Self::Bytes;
    /// `og.story.progress`
    fn og_story_progress(&self, world: u32, quest: String, objective: String, amount: Option<u32>) -> bool;
    /// `og.story.setStage`
    fn og_story_set_stage(&self, world: u32, quest: String, stage: String) -> Self::Bytes;
    /// `og.story.completeQuest`
    fn og_story_complete_quest(&self, world: u32, quest: String) -> Self::Bytes;
    /// `og.story.failQuest`
    fn og_story_fail_quest(&self, world: u32, quest: String) -> Self::Bytes;
    /// `og.story.quest`
    fn og_story_quest(&self, world: u32, id: String) -> Self::Bytes;
    /// `og.story.quests`
    fn og_story_quests(&self, world: u32) -> Self::Bytes;
    /// `og.story.track`
    fn og_story_track(&self, world: u32, id: String, on: bool) -> bool;
    /// `og.story.markSeen`
    fn og_story_mark_seen(&self, world: u32, id: String) -> bool;
    /// `og.story.mark`
    fn og_story_mark(&self, world: u32, id: String, desc: Option<Self::Bytes>) -> bool;
}

/// `platform`: packages/knowledge/wiki/platform.md.
pub trait PlatformApi: Wire {
    /// `og.platform.storeGet`
    fn og_platform_store_get(&self, world: u32, key: String) -> Self::Bytes;
    /// `og.platform.storeSet`
    fn og_platform_store_set(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.catalogHead`
    fn og_platform_catalog_head(&self, world: u32, catalog: String) -> Self::Bytes;
    /// `og.platform.storeList`
    fn og_platform_store_list(&self, world: u32) -> u32;
    /// `og.platform.leaderboardSubmit`
    fn og_platform_leaderboard_submit(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.leaderboardTop`
    fn og_platform_leaderboard_top(&self, world: u32, desc: Option<Self::Bytes>) -> u32;
    /// `og.platform.leaderboardAround`
    fn og_platform_leaderboard_around(&self, world: u32, desc: Option<Self::Bytes>) -> u32;
    /// `og.platform.telemetry`
    fn og_platform_telemetry(&self, world: u32, name: String, attrs: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.point`
    fn og_platform_point(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.aiMark`
    fn og_platform_ai_mark(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.loadSettings`
    fn og_platform_load_settings(&self, world: u32) -> u32;
    /// `og.platform.saveSettings`
    fn og_platform_save_settings(&self, world: u32, value: Self::Bytes) -> Self::Bytes;
    /// `og.platform.saveSlot`
    fn og_platform_save_slot(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.loadSlot`
    fn og_platform_load_slot(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.products`
    fn og_platform_products(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.purchase`
    fn og_platform_purchase(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.entitlements`
    fn og_platform_entitlements(&self, world: u32) -> u32;
    /// `og.platform.consume`
    fn og_platform_consume(&self, world: u32, purchase: String) -> Self::Bytes;
    /// `og.platform.grant`
    fn og_platform_grant(&self, world: u32, purchase: String) -> Self::Bytes;
    /// `og.platform.granted`
    fn og_platform_granted(&self, world: u32, purchase: String) -> bool;
    /// `og.platform.adReady`
    fn og_platform_ad_ready(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.showAd`
    fn og_platform_show_ad(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.achievementUnlock`
    fn og_platform_achievement_unlock(&self, world: u32, id: String) -> Self::Bytes;
    /// `og.platform.achievementProgress`
    fn og_platform_achievement_progress(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.achievements`
    fn og_platform_achievements(&self, world: u32) -> u32;
    /// `og.platform.player`
    fn og_platform_player(&self, world: u32) -> u32;
    /// `og.platform.friends`
    fn og_platform_friends(&self, world: u32, desc: Option<Self::Bytes>) -> u32;
    /// `og.platform.inviteSend`
    fn og_platform_invite_send(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.invites`
    fn og_platform_invites(&self, world: u32) -> u32;
    /// `og.platform.share`
    fn og_platform_share(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.supports`
    fn og_platform_supports(&self, world: u32, method: String) -> bool;
    /// `og.platform.notice`
    fn og_platform_notice(&self, world: u32, notice: u32) -> Self::Bytes;
    /// `og.platform.result`
    fn og_platform_result(&self, world: u32, request: u32) -> Self::Bytes;
    /// `og.platform.info`
    fn og_platform_info(&self, world: u32) -> Self::Bytes;
    /// `og.platform.journal`
    fn og_platform_journal(&self, world: u32) -> Self::Bytes;
    /// `og.platform.now`
    fn og_platform_now(&self, world: u32) -> f64;
    /// `og.platform.roomCreate`
    fn og_platform_room_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.roomJoin`
    fn og_platform_room_join(&self, world: u32, room: String) -> Self::Bytes;
    /// `og.platform.quickPlay`
    fn og_platform_quick_play(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.platform.roomLeave`
    fn og_platform_room_leave(&self, world: u32) -> Self::Bytes;
    /// `og.platform.roomSend`
    fn og_platform_room_send(&self, world: u32, data: Self::Bytes, to: Option<u32>) -> Self::Bytes;
    /// `og.platform.roomPeers`
    fn og_platform_room_peers(&self, world: u32) -> Self::Bytes;
    /// `og.platform.roomInfo`
    fn og_platform_room_info(&self, world: u32) -> Self::Bytes;
    /// `og.platform.roomMessage`
    fn og_platform_room_message(&self, world: u32, message: u32) -> Self::Bytes;
}

/// `i18n`: packages/knowledge/wiki/i18n.md.
pub trait I18nApi: Wire {
    /// `og.i18n.load`
    fn og_i18n_load(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.i18n.setLocale`
    fn og_i18n_set_locale(&self, world: u32, locale: String) -> Self::Bytes;
    /// `og.i18n.locale`
    fn og_i18n_locale(&self, world: u32) -> Self::Bytes;
    /// `og.i18n.t`
    fn og_i18n_t(&self, world: u32, key: String, args: Option<Self::Bytes>) -> String;
    /// `og.i18n.has`
    fn og_i18n_has(&self, world: u32, key: String) -> bool;
    /// `og.i18n.formatNumber`
    fn og_i18n_format_number(&self, world: u32, value: f64, format: Option<Self::Bytes>) -> String;
    /// `og.i18n.formatCompact`
    fn og_i18n_format_compact(&self, world: u32, value: f64, decimals: Option<u32>) -> String;
    /// `og.i18n.formatCurrency`
    fn og_i18n_format_currency(&self, world: u32, amount: f64, currency: String) -> String;
    /// `og.i18n.formatDate`
    fn og_i18n_format_date(&self, world: u32, time_ms: f64, format: Option<Self::Bytes>) -> String;
    /// `og.i18n.formatTime`
    fn og_i18n_format_time(&self, world: u32, time_ms: f64, format: Option<Self::Bytes>) -> String;
    /// `og.i18n.formatDuration`
    fn og_i18n_format_duration(&self, world: u32, seconds: f64, style: Option<String>) -> String;
}

/// `ui`: packages/knowledge/wiki/ui.md.
pub trait UiApi: Wire {
    /// `og.ui.configure`
    fn og_ui_configure(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.ui.viewport`
    fn og_ui_viewport(&self, world: u32) -> Self::Bytes;
    /// `og.ui.theme`
    fn og_ui_theme(&self, world: u32) -> Self::Bytes;
    /// `og.ui.framePointer`
    fn og_ui_frame_pointer(&self) -> Self::Bytes;
    /// `og.ui.frameCursor`
    fn og_ui_frame_cursor(&self) -> String;
    /// `og.ui.frameViewport`
    fn og_ui_frame_viewport(&self) -> Self::Bytes;
    /// `og.ui.nodeRect`
    fn og_ui_node_rect(&self, world: u32, node: u32) -> Self::Bytes;
    /// `og.ui.hasIcon`
    fn og_ui_has_icon(&self, name: String) -> bool;
    /// `og.ui.seconds`
    fn og_ui_seconds(&self) -> f64;
    /// `og.ui.frameDirection`
    fn og_ui_frame_direction(&self) -> String;
    /// `og.ui.frameTheme`
    fn og_ui_frame_theme(&self) -> Self::Bytes;
    /// `og.ui.setVirtualCursor`
    fn og_ui_set_virtual_cursor(&self, desc: Self::Bytes);
    /// `og.ui.virtualCursor`
    fn og_ui_virtual_cursor(&self) -> Self::Bytes;
    /// `og.ui.feedback`
    fn og_ui_feedback(&self, event: String, rise: f64);
    /// `og.ui.setHaptics`
    fn og_ui_set_haptics(&self, intensity: f64);
    /// `og.ui.tick`
    fn og_ui_tick(&self) -> u32;
    /// `og.ui.previewViewport`
    fn og_ui_preview_viewport(&self, world: u32, viewport: Self::Bytes);
}

/// `commands`: packages/knowledge/wiki/commands.md.
pub trait CommandsApi: Wire {
    /// `og.commands.register`
    fn og_commands_register(&self, name: String, handler: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.commands.parse`
    fn og_commands_parse(&self, script: String) -> Self::Bytes;
    /// `og.commands.help`
    fn og_commands_help(&self, world: u32) -> Self::Bytes;
    /// `og.commands.schedule`
    fn og_commands_schedule(&self, world: u32, script: String) -> Self::Bytes;
}

/// `probe`: packages/knowledge/wiki/probe.md.
pub trait ProbeApi: Wire {
    /// `RuntimeProbe.engineBuild`
    fn og_runtime_probe_get_engine_build(&self, runtime_probe: u32) -> String;
    /// `RuntimeProbe.tick`
    fn og_runtime_probe_tick(&self, runtime_probe: u32) -> u32;
    /// `RuntimeProbe.state`
    fn og_runtime_probe_state(&self, runtime_probe: u32) -> Self::Bytes;
    /// `RuntimeProbe.advance`
    fn og_runtime_probe_advance(&self, runtime_probe: u32, steps: u32) -> u32;
    /// `RuntimeProbe.pause`
    fn og_runtime_probe_pause(&self, runtime_probe: u32) -> bool;
    /// `RuntimeProbe.resume`
    fn og_runtime_probe_resume(&self, runtime_probe: u32) -> bool;
    /// `RuntimeProbe.input`
    fn og_runtime_probe_input(&self, runtime_probe: u32, event: Self::Bytes) -> bool;
    /// `RuntimeProbe.accepted`
    fn og_runtime_probe_accepted(&self, runtime_probe: u32) -> u32;
    /// `RuntimeProbe.pick`
    fn og_runtime_probe_pick(&self, runtime_probe: u32, x: f64, y: f64) -> Self::Bytes;
    /// `RuntimeProbe.entity`
    fn og_runtime_probe_entity(&self, runtime_probe: u32, id: String) -> Self::Bytes;
    /// `RuntimeProbe.bounds`
    fn og_runtime_probe_bounds(&self, runtime_probe: u32, id: String) -> Self::Bytes;
    /// `RuntimeProbe.patch`
    fn og_runtime_probe_patch(&self, runtime_probe: u32, id: String, parameter: String, value: Self::Bytes) -> bool;
    /// `RuntimeProbe.run`
    fn og_runtime_probe_run(&self, runtime_probe: u32, program: Self::Bytes) -> Self::Bytes;
    /// `EngineProbe.hello`
    fn og_engine_probe_hello(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.capture`
    fn og_engine_probe_capture(&self, engine_probe: u32, width: Option<u32>, height: Option<u32>, fit: Option<u32>, region: Option<Self::Bytes>) -> Self::Bytes;
    /// `EngineProbe.captureViews`
    fn og_engine_probe_capture_views(&self, engine_probe: u32, views: Self::Bytes, width: Option<u32>, height: Option<u32>, fit: Option<u32>) -> Self::Bytes;
    /// `EngineProbe.visible`
    fn og_engine_probe_visible(&self, engine_probe: u32, id: String) -> Self::Bytes;
    /// `EngineProbe.marks`
    fn og_engine_probe_marks(&self, engine_probe: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `EngineProbe.timeline`
    fn og_engine_probe_timeline(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.sweep`
    fn og_engine_probe_sweep(&self, engine_probe: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `EngineProbe.reload`
    fn og_engine_probe_reload(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.snapshot`
    fn og_engine_probe_snapshot(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.restore`
    fn og_engine_probe_restore(&self, engine_probe: u32, id: String) -> bool;
    /// `EngineProbe.dump`
    fn og_engine_probe_dump(&self, engine_probe: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `EngineProbe.commands`
    fn og_engine_probe_commands(&self, engine_probe: u32, script: String) -> Self::Bytes;
    /// `EngineProbe.listen`
    fn og_engine_probe_listen(&self, engine_probe: u32, seconds: Option<f64>) -> Self::Bytes;
    /// `EngineProbe.memory`
    fn og_engine_probe_memory(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.describe`
    fn og_engine_probe_describe(&self, engine_probe: u32, joints: Option<String>) -> Self::Bytes;
    /// `EngineProbe.expect`
    fn og_engine_probe_expect(&self, engine_probe: u32, what: String) -> Self::Bytes;
    /// `EngineProbe.expectations`
    fn og_engine_probe_expectations(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.assertions`
    fn og_engine_probe_assertions(&self, engine_probe: u32, take: Option<bool>) -> Self::Bytes;
    /// `EngineProbe.assertionEvents`
    fn og_engine_probe_assertion_events(&self, engine_probe: u32) -> Self::Bytes;
    /// `EngineProbe.observe`
    fn og_engine_probe_observe(&self, engine_probe: u32, records: Option<Self::Bytes>, types: Option<bool>) -> Self::Bytes;
    /// `EngineProbe.pickUi`
    fn og_engine_probe_pick_ui(&self, engine_probe: u32, x: f64, y: f64) -> Self::Bytes;
    /// `EngineProbe.ui`
    fn og_engine_probe_ui(&self, engine_probe: u32, within: Option<Self::Bytes>) -> Self::Bytes;
    /// `EngineProbe.uiAct`
    fn og_engine_probe_ui_act(&self, engine_probe: u32, request: Self::Bytes) -> Self::Bytes;
    /// `EngineProbe.logs`
    fn og_engine_probe_logs(&self, engine_probe: u32, take: Option<bool>) -> Self::Bytes;
    /// `EngineProbe.set`
    fn og_engine_probe_set(&self, engine_probe: u32, target: String, value: Self::Bytes) -> Self::Bytes;
    /// `EngineProbe.get`
    fn og_engine_probe_get(&self, engine_probe: u32, target: String) -> Self::Bytes;
}

/// `terrain`: packages/knowledge/wiki/terrain.md.
pub trait TerrainApi: Wire {
    /// `og.terrain.load`
    fn og_terrain_load(&self, world: u32, path: String) -> Self::Bytes;
    /// `og.terrain.create`
    fn og_terrain_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.terrain.sample`
    fn og_terrain_sample(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.terrain.bounds`
    fn og_terrain_bounds(&self, world: u32, data: f64, origin: Option<Self::Bytes>, quaternion: Option<Self::Bytes>, scale: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.terrain.edit`
    fn og_terrain_edit(&self, world: u32, data: f64, brush: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.terrain.stamp`
    fn og_terrain_stamp(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.terrain.unstamp`
    fn og_terrain_unstamp(&self, world: u32, data: f64, stamp: u32) -> Self::Bytes;
    /// `og.terrain.layer`
    fn og_terrain_layer(&self, world: u32, data: f64, index: u32) -> Self::Bytes;
    /// `og.terrain.setLayer`
    fn og_terrain_set_layer(&self, world: u32, data: f64, index: u32, layer: Option<Self::Bytes>) -> Self::Bytes;
}

/// `stream`: packages/knowledge/wiki/stream.md.
pub trait StreamApi: Wire {
    /// `og.stream.status`
    fn og_stream_status(&self, world: u32, group: String) -> Self::Bytes;
    /// `og.stream.request`
    fn og_stream_request(&self, world: u32, group: String) -> Self::Bytes;
    /// `og.stream.release`
    fn og_stream_release(&self, world: u32, group: String) -> Self::Bytes;
    /// `og.stream.budget`
    fn og_stream_budget(&self, world: u32) -> Self::Bytes;
    /// `og.stream.setBudget`
    fn og_stream_set_budget(&self, world: u32, bytes: f64) -> Self::Bytes;
}

/// `video`: packages/knowledge/wiki/video.md.
pub trait VideoApi: Wire {
    /// `og.video.capabilities`
    fn og_video_capabilities(&self, world: u32) -> Self::Bytes;
    /// `og.video.setQuality`
    fn og_video_set_quality(&self, world: u32, quality: String) -> Self::Bytes;
    /// `og.video.buffering`
    fn og_video_buffering(&self, world: u32) -> Self::Bytes;
}

/// `debug`: packages/knowledge/wiki/debug.md.
pub trait DebugApi: Wire {
    /// `og.debug.line`
    fn og_debug_line(&self, world: u32, from: Self::Bytes, to: Self::Bytes, desc: Option<Self::Bytes>);
    /// `og.debug.box`
    fn og_debug_box(&self, world: u32, center: Self::Bytes, size: Self::Bytes, desc: Option<Self::Bytes>);
    /// `og.debug.sphere`
    fn og_debug_sphere(&self, world: u32, center: Self::Bytes, radius: f64, desc: Option<Self::Bytes>);
    /// `og.debug.arrow`
    fn og_debug_arrow(&self, world: u32, from: Self::Bytes, to: Self::Bytes, desc: Option<Self::Bytes>);
    /// `og.debug.axes`
    fn og_debug_axes(&self, world: u32, position: Self::Bytes, size: f64, desc: Option<Self::Bytes>);
    /// `og.debug.text`
    fn og_debug_text(&self, world: u32, position: Self::Bytes, text: String, desc: Option<Self::Bytes>);
    /// `og.debug.clear`
    fn og_debug_clear(&self, world: u32);
    /// `og.debug.setView`
    fn og_debug_set_view(&self, world: u32, view: String);
    /// `og.debug.view`
    fn og_debug_view(&self, world: u32) -> String;
    /// `og.debug.setEnabled`
    fn og_debug_set_enabled(&self, world: u32, enabled: bool);
    /// `og.debug.enabled`
    fn og_debug_enabled(&self, world: u32) -> bool;
}

/// `assert`: packages/knowledge/wiki/assert.md.
pub trait AssertApi: Wire {
    /// `og.assert.record`
    fn og_assert_record(&self, world: u32, record: Self::Bytes) -> u32;
}

/// `path`: packages/knowledge/wiki/path.md.
pub trait PathApi: Wire {
    /// `og.path.create`
    fn og_path_create(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.path.find`
    fn og_path_find(&self, world: u32, name: String) -> Self::Bytes;
    /// `og.path.sample`
    fn og_path_sample(&self, world: u32, path: f64, t: f64) -> Self::Bytes;
    /// `og.path.length`
    fn og_path_length(&self, world: u32, path: f64) -> Self::Bytes;
    /// `og.path.nearest`
    fn og_path_nearest(&self, world: u32, path: f64, point: Self::Bytes) -> Self::Bytes;
}

/// `timeline`: packages/knowledge/wiki/timeline.md.
pub trait TimelineApi: Wire {
    /// `og.timeline.captions`
    fn og_timeline_captions(&self, world: u32) -> Self::Bytes;
    /// `og.timeline.info`
    fn og_timeline_info(&self, world: u32, asset: f64) -> Self::Bytes;
    /// `og.timeline.play`
    fn og_timeline_play(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.timeline.pause`
    fn og_timeline_pause(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.timeline.seek`
    fn og_timeline_seek(&self, world: u32, entity: f64, time: f64) -> Self::Bytes;
    /// `og.timeline.stop`
    fn og_timeline_stop(&self, world: u32, entity: f64) -> Self::Bytes;
}

/// `net`: packages/knowledge/wiki/net.md.
pub trait NetApi: Wire {
    /// `og.net.submit`
    fn og_net_submit(&self, world: u32, input: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.net.shape`
    fn og_net_shape(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.net.submitInput`
    fn og_net_submit_input(&self, world: u32, component: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.net.command`
    fn og_net_command(&self, world: u32, component: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.net.commands`
    fn og_net_commands(&self, world: u32, component: String) -> Self::Bytes;
    /// `og.net.status`
    fn og_net_status(&self, world: u32) -> Self::Bytes;
    /// `og.net.resimulating`
    fn og_net_resimulating(&self, world: u32) -> bool;
    /// `og.net.finalHash`
    fn og_net_final_hash(&self, world: u32, tick: f64) -> Self::Bytes;
    /// `og.net.hash`
    fn og_net_hash(&self, world: u32) -> String;
}

/// `shared`: packages/knowledge/wiki/shared.md.
pub trait SharedApi: Wire {
    /// `og.shared.shape`
    fn og_shared_shape(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.shared.join`
    fn og_shared_join(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.shared.leave`
    fn og_shared_leave(&self, world: u32) -> Self::Bytes;
    /// `og.shared.teleport`
    fn og_shared_teleport(&self, world: u32, position: Self::Bytes) -> Self::Bytes;
    /// `og.shared.send`
    fn og_shared_send(&self, world: u32, component: String, value: Self::Bytes) -> Self::Bytes;
    /// `og.shared.events`
    fn og_shared_events(&self, world: u32, component: String) -> Self::Bytes;
    /// `og.shared.put`
    fn og_shared_put(&self, world: u32, key: String, component: String, value: Self::Bytes, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.shared.remove`
    fn og_shared_remove(&self, world: u32, key: String, expect: Self::Bytes) -> Self::Bytes;
    /// `og.shared.object`
    fn og_shared_object(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.shared.remote`
    fn og_shared_remote(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.shared.status`
    fn og_shared_status(&self, world: u32) -> Self::Bytes;
}

/// `motion`: packages/knowledge/wiki/motion.md.
pub trait MotionApi: Wire {
    /// `og.motion.pose`
    fn og_motion_pose(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.place`
    fn og_motion_place(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.face`
    fn og_motion_face(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.walkTo`
    fn og_motion_walk_to(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.jump`
    fn og_motion_jump(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.clear`
    fn og_motion_clear(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.motion.lookAt`
    fn og_motion_look_at(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.react`
    fn og_motion_react(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.motion.status`
    fn og_motion_status(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.motion.capabilities`
    fn og_motion_capabilities(&self, world: u32) -> Self::Bytes;
    /// `og.motion.setBackend`
    fn og_motion_set_backend(&self, world: u32, backend: String) -> Self::Bytes;
    /// `og.motion.presentation`
    fn og_motion_presentation(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.motion.poses`
    fn og_motion_poses(&self) -> Self::Bytes;
}

/// `destruction`: packages/knowledge/wiki/destruction.md.
pub trait DestructionApi: Wire {
    /// `og.destruction.damage`
    fn og_destruction_damage(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.destruction.explode`
    fn og_destruction_explode(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.destruction.fracture`
    fn og_destruction_fracture(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.destruction.info`
    fn og_destruction_info(&self, world: u32, entity: f64) -> Self::Bytes;
    /// `og.destruction.material`
    fn og_destruction_material(&self, world: u32, kind: u32) -> Self::Bytes;
    /// `og.destruction.capabilities`
    fn og_destruction_capabilities(&self, world: u32) -> Self::Bytes;
    /// `og.destruction.carve2d`
    fn og_destruction_carve2d(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.destruction.fill2d`
    fn og_destruction_fill2d(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.destruction.explode2d`
    fn og_destruction_explode2d(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.destruction.fracture2d`
    fn og_destruction_fracture2d(&self, world: u32, entity: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.destruction.cell2d`
    fn og_destruction_cell2d(&self, world: u32, entity: f64, point: Self::Bytes) -> Self::Bytes;
}

/// `vfx`: packages/knowledge/wiki/vfx.md.
pub trait VfxApi: Wire {
    /// `og.vfx.spawn`
    fn og_vfx_spawn(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.vfx.info`
    fn og_vfx_info(&self, world: u32, asset: f64) -> Self::Bytes;
}

/// `sight`: packages/knowledge/wiki/sight.md.
pub trait SightApi: Wire {
    /// `og.sight.visible`
    fn og_sight_visible(&self, world: u32, team: u32, point: Self::Bytes) -> Self::Bytes;
    /// `og.sight.explored`
    fn og_sight_explored(&self, world: u32, team: u32, point: Self::Bytes) -> Self::Bytes;
    /// `og.sight.reveal`
    fn og_sight_reveal(&self, world: u32, team: u32, point: Self::Bytes, radius: f64) -> Self::Bytes;
    /// `og.sight.forget`
    fn og_sight_forget(&self, world: u32, team: u32) -> Self::Bytes;
}

/// `flow`: packages/knowledge/wiki/flow.md.
pub trait FlowApi: Wire {
    /// `og.flow.load`
    fn og_flow_load(&self, world: u32, dialogue: String) -> Self::Bytes;
    /// `og.flow.start`
    fn og_flow_start(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.flow.current`
    fn og_flow_current(&self, world: u32) -> Self::Bytes;
    /// `og.flow.view`
    fn og_flow_view(&self, world: u32, flow: f64) -> Self::Bytes;
    /// `og.flow.choose`
    fn og_flow_choose(&self, world: u32, flow: f64, index: u32) -> Self::Bytes;
    /// `og.flow.advance`
    fn og_flow_advance(&self, world: u32, flow: f64, outcome: Option<String>) -> Self::Bytes;
    /// `og.flow.play`
    fn og_flow_play(&self, world: u32, flow: f64) -> Self::Bytes;
    /// `og.flow.pause`
    fn og_flow_pause(&self, world: u32, flow: f64) -> Self::Bytes;
    /// `og.flow.setSpeed`
    fn og_flow_set_speed(&self, world: u32, flow: f64, speed: f64) -> Self::Bytes;
    /// `og.flow.setFit`
    fn og_flow_set_fit(&self, world: u32, flow: f64, fit: String) -> Self::Bytes;
    /// `og.flow.seek`
    fn og_flow_seek(&self, world: u32, flow: f64, time: f64) -> Self::Bytes;
    /// `og.flow.inspect`
    fn og_flow_inspect(&self, world: u32, flow: f64, hotspot: String) -> Self::Bytes;
    /// `og.flow.gesture`
    fn og_flow_gesture(&self, world: u32, flow: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.flow.setMusic`
    fn og_flow_set_music(&self, world: u32, flow: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.flow.history`
    fn og_flow_history(&self, world: u32, flow: f64) -> Self::Bytes;
    /// `og.flow.checkpoint`
    fn og_flow_checkpoint(&self, world: u32, flow: f64) -> Self::Bytes;
    /// `og.flow.jump`
    fn og_flow_jump(&self, world: u32, flow: f64, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.flow.skip`
    fn og_flow_skip(&self, world: u32, flow: f64) -> Self::Bytes;
    /// `og.flow.chart`
    fn og_flow_chart(&self, world: u32, dialogue: String) -> Self::Bytes;
    /// `og.flow.stop`
    fn og_flow_stop(&self, world: u32, flow: f64) -> Self::Bytes;
}

/// `scene`: packages/knowledge/wiki/scene.md.
pub trait SceneApi: Wire {
    /// `og.scene.preload`
    fn og_scene_preload(&self, world: u32, scene: String) -> Self::Bytes;
    /// `og.scene.progress`
    fn og_scene_progress(&self, world: u32, scene: String) -> Self::Bytes;
    /// `og.scene.release`
    fn og_scene_release(&self, world: u32, scene: String) -> Self::Bytes;
    /// `og.scene.change`
    fn og_scene_change(&self, world: u32, scene: String) -> Self::Bytes;
    /// `og.scene.current`
    fn og_scene_current(&self, world: u32) -> Self::Bytes;
}

/// `loading`: packages/knowledge/wiki/loading.md.
pub trait LoadingApi: Wire {
    /// `og.loading.stage`
    fn og_loading_stage(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
    /// `og.loading.done`
    fn og_loading_done(&self, world: u32) -> Self::Bytes;
    /// `og.loading.idle`
    fn og_loading_idle(&self, world: u32) -> bool;
    /// `og.loading.status`
    fn og_loading_status(&self, world: u32) -> Self::Bytes;
}

/// `play`: packages/knowledge/wiki/play.md.
pub trait PlayApi: Wire {
    /// `og.play.candidates`
    fn og_play_candidates(&self, world: u32, desc: Option<Self::Bytes>) -> Self::Bytes;
}

/// `table`: packages/knowledge/wiki/table.md.
pub trait TableApi: Wire {
    /// `og.table.load`
    fn og_table_load(&self, world: u32, path: String, schema: String) -> Self::Bytes;
    /// `og.table.replace`
    fn og_table_replace(&self, world: u32, path: String, data: Self::Bytes, schema: String) -> Self::Bytes;
    /// `og.table.row`
    fn og_table_row(&self, world: u32, table: String, id: String) -> Self::Bytes;
    /// `og.table.rows`
    fn og_table_rows(&self, world: u32, table: String) -> Self::Bytes;
    /// `og.table.get`
    fn og_table_get(&self, world: u32, row: f64, schema: String) -> Self::Bytes;
    /// `og.table.name`
    fn og_table_name(&self, world: u32, row: f64) -> Self::Bytes;
    /// `og.table.missing`
    fn og_table_missing(&self, world: u32) -> Self::Bytes;
}

/// Every trait: a host is a type that implements all of them.
pub trait Host: Lifecycle + Present + ReflectApi + WorldApi + SystemApi + GameApi + TransformApi + TimeApi + RngApi + ProcgenApi + InputApi + CameraApi + RenderApi + LoadApi + PhysicsApi + AtmosphereApi + AnimApi + TweenApi + TilemapApi + AudioApi + NavApi + AiApi + StoryApi + PlatformApi + I18nApi + UiApi + CommandsApi + ProbeApi + TerrainApi + StreamApi + VideoApi + DebugApi + AssertApi + PathApi + TimelineApi + NetApi + SharedApi + MotionApi + DestructionApi + VfxApi + SightApi + FlowApi + SceneApi + LoadingApi + PlayApi + TableApi {}

impl<T: Lifecycle + Present + ReflectApi + WorldApi + SystemApi + GameApi + TransformApi + TimeApi + RngApi + ProcgenApi + InputApi + CameraApi + RenderApi + LoadApi + PhysicsApi + AtmosphereApi + AnimApi + TweenApi + TilemapApi + AudioApi + NavApi + AiApi + StoryApi + PlatformApi + I18nApi + UiApi + CommandsApi + ProbeApi + TerrainApi + StreamApi + VideoApi + DebugApi + AssertApi + PathApi + TimelineApi + NetApi + SharedApi + MotionApi + DestructionApi + VfxApi + SightApi + FlowApi + SceneApi + LoadingApi + PlayApi + TableApi> Host for T {}

/// Every binding symbol, in binding-table order (`bindings.json` ids).
pub const SYMBOLS: &[&str] = &[
    "og_reflect_define_component",
    "og_reflect_define_resource",
    "og_reflect_define_event",
    "og_save_edit_get_version",
    "og_save_edit_types",
    "og_save_edit_records",
    "og_save_edit_set_records",
    "og_save_edit_rename_type",
    "og_save_edit_rename_field",
    "og_save_edit_drop_type",
    "og_save_edit_spawn",
    "og_save_edit_text",
    "og_save_edit_close",
    "og_spatial_index_get_count",
    "og_spatial_index_within",
    "og_spatial_index_nearest",
    "og_world_get_tick",
    "og_world_spawn",
    "og_world_despawn",
    "og_world_alive",
    "og_world_has",
    "og_world_insert",
    "og_world_remove",
    "og_world_get",
    "og_world_set",
    "og_world_resource",
    "og_world_children",
    "og_world_removed",
    "og_world_spatial",
    "og_world_state",
    "og_world_set_state",
    "og_world_find",
    "og_world_prefab_of",
    "og_world_name_of",
    "og_world_set_name",
    "og_world_query",
    "og_world_events",
    "og_world_emit",
    "og_world_instantiate",
    "og_world_snapshot",
    "og_world_open_save",
    "og_world_restore",
    "og_query_count",
    "og_archetype_view_get_count",
    "og_archetype_view_get_tick",
    "og_archetype_view_get_entities",
    "og_archetype_view_get_rows",
    "og_archetype_view_entity",
    "og_hook_get_name",
    "og_system_define_hook",
    "og_system_get_name",
    "og_system_get_reads",
    "og_system_get_writes",
    "og_system_define_system",
    "og_game_get_tick",
    "og_game_get_systems",
    "og_game_game",
    "og_transform_compose",
    "og_transform_decompose",
    "og_transform_matrix_world",
    "og_transform_look_at",
    "og_transform_face",
    "og_transform_forward",
    "og_transform_right",
    "og_transform_up",
    "og_transform_camera_forward",
    "og_transform_camera_right",
    "og_transform_heading",
    "og_transform_from_heading",
    "og_transform_face2d",
    "og_transform_forward2d",
    "og_transform_heading2d",
    "og_transform_from_heading2d",
    "og_transform_from_axis_angle",
    "og_time_set_scale",
    "og_time_hit_stop",
    "og_time_set_group_scale",
    "og_time_group_dt",
    "og_rng_stream_get_seed",
    "og_rng_stream_next",
    "og_rng_stream_range",
    "og_rng_stream_integer",
    "og_rng_stream_chance",
    "og_rng_stream_weighted",
    "og_rng_stream_permutation",
    "og_rng_stream_fork",
    "og_rng_next",
    "og_rng_range",
    "og_rng_integer",
    "og_rng_chance",
    "og_rng_weighted",
    "og_rng_permutation",
    "og_rng_fork",
    "og_rng_reset",
    "og_procgen_noise",
    "og_procgen_noise_grad",
    "og_procgen_curl_noise",
    "og_procgen_worley",
    "og_procgen_noise_grid",
    "og_procgen_poisson_disk",
    "og_procgen_place",
    "og_procgen_bsp",
    "og_procgen_wfc",
    "og_procgen_caves",
    "og_procgen_room_graph",
    "og_procgen_wfc_overlap",
    "og_procgen_heightmap",
    "og_procgen_terrain_tile",
    "og_procgen_terrain_volume",
    "og_procgen_spline_conform",
    "og_procgen_spline_along",
    "og_procgen_spline_ribbon",
    "og_procgen_building",
    "og_procgen_modular",
    "og_procgen_plant",
    "og_procgen_fracture",
    "og_input_intent",
    "og_input_take_intents",
    "og_input_replay_intent",
    "og_input_define_action",
    "og_input_actions",
    "og_input_action",
    "og_input_consume",
    "og_input_is_action_down",
    "og_input_is_action_just_pressed",
    "og_input_is_action_just_released",
    "og_input_is_action_long_pressed",
    "og_input_action_value",
    "og_input_action_vector",
    "og_input_move_relative",
    "og_input_set_action_maps",
    "og_input_action_maps",
    "og_input_rebind",
    "og_input_conflicts",
    "og_input_reset_bindings",
    "og_input_set_toggle",
    "og_input_save_bindings",
    "og_input_load_bindings",
    "og_input_start_capture",
    "og_input_capture",
    "og_input_cancel_capture",
    "og_input_apply_capture",
    "og_input_glyph",
    "og_input_glyphs",
    "og_input_control_glyph",
    "og_input_device",
    "og_input_pad_device",
    "og_input_set_deadzones",
    "og_input_set_sensitivity",
    "og_input_sensitivity",
    "og_input_set_keyboard_layout",
    "og_input_keyboard_layout",
    "og_input_set_mouse",
    "og_input_mouse",
    "og_input_rumble",
    "og_input_down",
    "og_input_just_pressed",
    "og_input_just_released",
    "og_input_axis",
    "og_input_axis2",
    "og_input_button_down",
    "og_input_button_just_pressed",
    "og_input_button_just_released",
    "og_pointers_down",
    "og_pointers_just_pressed",
    "og_pointers_just_released",
    "og_pointers_position",
    "og_pointers_start",
    "og_pointers_count",
    "og_gamepad_connected",
    "og_gamepad_down",
    "og_gamepad_just_pressed",
    "og_gamepad_just_released",
    "og_gamepad_axis",
    "og_camera_look_at",
    "og_camera_world_to_screen",
    "og_camera_screen_to_ray",
    "og_camera_shake",
    "og_camera_punch",
    "og_camera_kick",
    "og_render_snap",
    "og_render_snap_camera",
    "og_render_compile",
    "og_render_reveal",
    "og_render_ribbon",
    "og_render_sprite",
    "og_render_floating_text",
    "og_render_measure_text",
    "og_render_box_geometry",
    "og_render_plane_geometry",
    "og_render_sphere_geometry",
    "og_render_standard_material",
    "og_render_update_material",
    "og_render_shader_material",
    "og_render_set_material_shader",
    "og_render_set_shader_param",
    "og_render_apply_look",
    "og_render_apply_quality",
    "og_render_set_display",
    "og_render_reset_display",
    "og_render_display",
    "og_render_look",
    "og_render_capabilities",
    "og_render_text",
    "og_render_buffer_geometry",
    "og_render_update_geometry",
    "og_render_geometry_info",
    "og_render_cylinder_geometry",
    "og_render_cone_geometry",
    "og_render_capsule_geometry",
    "og_render_torus_geometry",
    "og_render_ring_geometry",
    "og_render_circle_geometry",
    "og_render_tube_geometry",
    "og_render_shape_geometry",
    "og_render_extrude_geometry",
    "og_render_lathe_geometry",
    "og_render_polyhedron_geometry",
    "og_render_icosahedron_geometry",
    "og_render_dodecahedron_geometry",
    "og_render_octahedron_geometry",
    "og_render_tetrahedron_geometry",
    "og_render_rock_geometry",
    "og_render_sweep_geometry",
    "og_render_csg_geometry",
    "og_render_merge_geometries",
    "og_render_lines",
    "og_render_points",
    "og_render_raycast",
    "og_render_light2d_at",
    "og_render_render_target",
    "og_render_set_post_param",
    "og_render_post_errors",
    "og_render_baked_lighting",
    "og_load_field",
    "og_load_bundle",
    "og_load_bundle_info",
    "og_load_progress",
    "og_load_default_bundle",
    "og_load_gltf",
    "og_load_scene",
    "og_load_prefab",
    "og_load_font",
    "og_load_font_info",
    "og_load_sound",
    "og_load_lut",
    "og_load_environment",
    "og_load_environment_sun",
    "og_load_emitter",
    "og_load_effect",
    "og_load_shader",
    "og_load_post",
    "og_load_vector",
    "og_load_ui_material",
    "og_load_texture",
    "og_load_texture_array",
    "og_load_style",
    "og_load_look",
    "og_load_look_info",
    "og_load_palette",
    "og_load_sound_info",
    "og_load_status",
    "og_load_error",
    "og_load_gltf_info",
    "og_load_animation",
    "og_load_animgraph",
    "og_load_rig",
    "og_load_flipbook",
    "og_load_tilemap",
    "og_load_video",
    "og_load_video_info",
    "og_load_timeline",
    "og_load_vfx",
    "og_load_rig2d",
    "og_load_image_data",
    "og_load_gltf_data",
    "og_load_environment_data",
    "og_load_data",
    "og_load_data_json",
    "og_load_data_bytes",
    "og_load_pack",
    "og_load_environment_info",
    "og_load_release",
    "og_load_image_info",
    "og_load_completions",
    "og_load_replay_completions",
    "og_physics_resize_character",
    "og_physics_water",
    "og_physics_water_height",
    "og_physics_cast_ray",
    "og_physics_cast_ray_all",
    "og_physics_project_point",
    "og_physics_cast_shape",
    "og_physics_cast_shape_all",
    "og_physics_overlap",
    "og_physics_overlap_point",
    "og_physics_mass_properties",
    "og_physics_velocity_at_point",
    "og_physics_sensor_contents",
    "og_physics_apply_force",
    "og_physics_apply_impulse",
    "og_physics_apply_torque",
    "og_physics_apply_torque_impulse",
    "og_physics_set_mesh",
    "og_physics_rope_points",
    "og_physics_garment_points",
    "og_physics_cloth_points",
    "og_physics_soft_body_points",
    "og_physics_fluid_particles",
    "og_physics_fluid3d_particles",
    "og_physics_vehicle_wheels",
    "og_physics_ragdoll_rig_from_skeleton",
    "og_physics_set_ragdoll_rig",
    "og_physics_ragdoll_pose",
    "og_physics_apply_ragdoll_impulse",
    "og_physics_stats",
    "og_atmosphere_time_of_day",
    "og_atmosphere_season",
    "og_anim_get_node_matrix",
    "og_anim_graph",
    "og_anim_humanoid",
    "og_anim_retarget",
    "og_anim_mirror",
    "og_anim_rig2d_info",
    "og_anim_skeleton2d_boxes",
    "og_tween_timeline_get_tween",
    "og_tween_timeline_get_error",
    "og_tween_timeline_to",
    "og_tween_timeline_from",
    "og_tween_timeline_from_to",
    "og_tween_timeline_set",
    "og_tween_timeline_call",
    "og_tween_timeline_add_label",
    "og_tween_timeline_add",
    "og_tween_timeline_play",
    "og_tween_timeline_pause",
    "og_tween_timeline_resume",
    "og_tween_timeline_reverse",
    "og_tween_timeline_restart",
    "og_tween_timeline_seek",
    "og_tween_timeline_progress",
    "og_tween_timeline_time",
    "og_tween_timeline_duration",
    "og_tween_timeline_time_scale",
    "og_tween_timeline_is_active",
    "og_tween_timeline_kill",
    "og_tween_to",
    "og_tween_from",
    "og_tween_from_to",
    "og_tween_sequence",
    "og_tween_parallel",
    "og_tween_timeline",
    "og_tween_cancel",
    "og_tween_cancel_entity",
    "og_tween_active",
    "og_tween_squash",
    "og_tween_flash",
    "og_tilemap_set_tile",
    "og_tilemap_fill",
    "og_tilemap_create",
    "og_tilemap_resize",
    "og_tilemap_neighbours",
    "og_tilemap_get_tile",
    "og_tilemap_cell_at",
    "og_tilemap_cell_center",
    "og_audio_play_feedback",
    "og_audio_create_sound",
    "og_audio_synth",
    "og_audio_create_synth_sound",
    "og_audio_output_latency",
    "og_nav_grid",
    "og_nav_grid_from_tilemap",
    "og_nav_set_cost",
    "og_nav_cell_at",
    "og_nav_find_path",
    "og_nav_flow_field",
    "og_nav_set_flow_targets",
    "og_nav_flow_at",
    "og_nav_load",
    "og_nav_build",
    "og_nav_set_obstacle",
    "og_nav_carve",
    "og_nav_set_area",
    "og_nav_set_link",
    "og_nav_set_link_open",
    "og_nav_finish_link",
    "og_nav_nearest",
    "og_nav_path_of",
    "og_ai_load",
    "og_ai_create",
    "og_ai_get",
    "og_ai_set",
    "og_ai_restart",
    "og_ai_finish",
    "og_ai_noise",
    "og_ai_describe",
    "og_story_set_saliency",
    "og_story_load",
    "og_story_start",
    "og_story_view",
    "og_story_graph",
    "og_story_history",
    "og_story_conversations",
    "og_story_advance",
    "og_story_choose",
    "og_story_stop",
    "og_story_bark",
    "og_story_ambient",
    "og_story_barks",
    "og_story_get",
    "og_story_set",
    "og_story_reset",
    "og_story_start_quest",
    "og_story_progress",
    "og_story_set_stage",
    "og_story_complete_quest",
    "og_story_fail_quest",
    "og_story_quest",
    "og_story_quests",
    "og_story_track",
    "og_story_mark_seen",
    "og_story_mark",
    "og_platform_store_get",
    "og_platform_store_set",
    "og_platform_catalog_head",
    "og_platform_store_list",
    "og_platform_leaderboard_submit",
    "og_platform_leaderboard_top",
    "og_platform_leaderboard_around",
    "og_platform_telemetry",
    "og_platform_point",
    "og_platform_ai_mark",
    "og_platform_load_settings",
    "og_platform_save_settings",
    "og_platform_save_slot",
    "og_platform_load_slot",
    "og_platform_products",
    "og_platform_purchase",
    "og_platform_entitlements",
    "og_platform_consume",
    "og_platform_grant",
    "og_platform_granted",
    "og_platform_ad_ready",
    "og_platform_show_ad",
    "og_platform_achievement_unlock",
    "og_platform_achievement_progress",
    "og_platform_achievements",
    "og_platform_player",
    "og_platform_friends",
    "og_platform_invite_send",
    "og_platform_invites",
    "og_platform_share",
    "og_platform_supports",
    "og_platform_notice",
    "og_platform_result",
    "og_platform_info",
    "og_platform_journal",
    "og_platform_now",
    "og_platform_room_create",
    "og_platform_room_join",
    "og_platform_quick_play",
    "og_platform_room_leave",
    "og_platform_room_send",
    "og_platform_room_peers",
    "og_platform_room_info",
    "og_platform_room_message",
    "og_i18n_load",
    "og_i18n_set_locale",
    "og_i18n_locale",
    "og_i18n_t",
    "og_i18n_has",
    "og_i18n_format_number",
    "og_i18n_format_compact",
    "og_i18n_format_currency",
    "og_i18n_format_date",
    "og_i18n_format_time",
    "og_i18n_format_duration",
    "og_ui_configure",
    "og_ui_viewport",
    "og_ui_theme",
    "og_ui_frame_pointer",
    "og_ui_frame_cursor",
    "og_ui_frame_viewport",
    "og_ui_node_rect",
    "og_ui_has_icon",
    "og_ui_seconds",
    "og_ui_frame_direction",
    "og_ui_frame_theme",
    "og_ui_set_virtual_cursor",
    "og_ui_virtual_cursor",
    "og_ui_feedback",
    "og_ui_set_haptics",
    "og_ui_tick",
    "og_ui_preview_viewport",
    "og_commands_register",
    "og_commands_parse",
    "og_commands_help",
    "og_commands_schedule",
    "og_runtime_probe_get_engine_build",
    "og_runtime_probe_tick",
    "og_runtime_probe_state",
    "og_runtime_probe_advance",
    "og_runtime_probe_pause",
    "og_runtime_probe_resume",
    "og_runtime_probe_input",
    "og_runtime_probe_accepted",
    "og_runtime_probe_pick",
    "og_runtime_probe_entity",
    "og_runtime_probe_bounds",
    "og_runtime_probe_patch",
    "og_runtime_probe_run",
    "og_engine_probe_hello",
    "og_engine_probe_capture",
    "og_engine_probe_capture_views",
    "og_engine_probe_visible",
    "og_engine_probe_marks",
    "og_engine_probe_timeline",
    "og_engine_probe_sweep",
    "og_engine_probe_reload",
    "og_engine_probe_snapshot",
    "og_engine_probe_restore",
    "og_engine_probe_dump",
    "og_engine_probe_commands",
    "og_engine_probe_listen",
    "og_engine_probe_memory",
    "og_engine_probe_describe",
    "og_engine_probe_expect",
    "og_engine_probe_expectations",
    "og_engine_probe_assertions",
    "og_engine_probe_assertion_events",
    "og_engine_probe_observe",
    "og_engine_probe_pick_ui",
    "og_engine_probe_ui",
    "og_engine_probe_ui_act",
    "og_engine_probe_logs",
    "og_engine_probe_set",
    "og_engine_probe_get",
    "og_terrain_load",
    "og_terrain_create",
    "og_terrain_sample",
    "og_terrain_bounds",
    "og_terrain_edit",
    "og_terrain_stamp",
    "og_terrain_unstamp",
    "og_terrain_layer",
    "og_terrain_set_layer",
    "og_stream_status",
    "og_stream_request",
    "og_stream_release",
    "og_stream_budget",
    "og_stream_set_budget",
    "og_video_capabilities",
    "og_video_set_quality",
    "og_video_buffering",
    "og_debug_line",
    "og_debug_box",
    "og_debug_sphere",
    "og_debug_arrow",
    "og_debug_axes",
    "og_debug_text",
    "og_debug_clear",
    "og_debug_set_view",
    "og_debug_view",
    "og_debug_set_enabled",
    "og_debug_enabled",
    "og_assert_record",
    "og_path_create",
    "og_path_find",
    "og_path_sample",
    "og_path_length",
    "og_path_nearest",
    "og_timeline_captions",
    "og_timeline_info",
    "og_timeline_play",
    "og_timeline_pause",
    "og_timeline_seek",
    "og_timeline_stop",
    "og_net_submit",
    "og_net_shape",
    "og_net_submit_input",
    "og_net_command",
    "og_net_commands",
    "og_net_status",
    "og_net_resimulating",
    "og_net_final_hash",
    "og_net_hash",
    "og_shared_shape",
    "og_shared_join",
    "og_shared_leave",
    "og_shared_teleport",
    "og_shared_send",
    "og_shared_events",
    "og_shared_put",
    "og_shared_remove",
    "og_shared_object",
    "og_shared_remote",
    "og_shared_status",
    "og_motion_pose",
    "og_motion_place",
    "og_motion_face",
    "og_motion_walk_to",
    "og_motion_jump",
    "og_motion_clear",
    "og_motion_look_at",
    "og_motion_react",
    "og_motion_status",
    "og_motion_capabilities",
    "og_motion_set_backend",
    "og_motion_presentation",
    "og_motion_poses",
    "og_destruction_damage",
    "og_destruction_explode",
    "og_destruction_fracture",
    "og_destruction_info",
    "og_destruction_material",
    "og_destruction_capabilities",
    "og_destruction_carve2d",
    "og_destruction_fill2d",
    "og_destruction_explode2d",
    "og_destruction_fracture2d",
    "og_destruction_cell2d",
    "og_vfx_spawn",
    "og_vfx_info",
    "og_sight_visible",
    "og_sight_explored",
    "og_sight_reveal",
    "og_sight_forget",
    "og_flow_load",
    "og_flow_start",
    "og_flow_current",
    "og_flow_view",
    "og_flow_choose",
    "og_flow_advance",
    "og_flow_play",
    "og_flow_pause",
    "og_flow_set_speed",
    "og_flow_set_fit",
    "og_flow_seek",
    "og_flow_inspect",
    "og_flow_gesture",
    "og_flow_set_music",
    "og_flow_history",
    "og_flow_checkpoint",
    "og_flow_jump",
    "og_flow_skip",
    "og_flow_chart",
    "og_flow_stop",
    "og_scene_preload",
    "og_scene_progress",
    "og_scene_release",
    "og_scene_change",
    "og_scene_current",
    "og_loading_stage",
    "og_loading_done",
    "og_loading_idle",
    "og_loading_status",
    "og_play_candidates",
    "og_table_load",
    "og_table_replace",
    "og_table_row",
    "og_table_rows",
    "og_table_get",
    "og_table_name",
    "og_table_missing",
];

pub use og_records::{COLUMNS, ColumnDecl, FieldDecl, RECORDS, RecordDecl};

/// The host ABI's constants: the dispatcher's kinds and the shared buffer's layout, one table (og-idl's gen/host.rs) both hosts read.
/// A system call (`Dispatch.kind`): the shared buffer opens with the time scale's four doubles, then the system's archetypes from word `FRAME_QUERY_WORD`.
pub const DISPATCH_SYSTEM: u32 = 0;
/// A command handler's call (`Dispatch.kind`): the command's arguments are the payload's JSON list.
pub const DISPATCH_COMMAND: u32 = 1;
/// The facts function's call (`Dispatch.kind`): its answer is `=` then the facts' JSON.
pub const DISPATCH_FACTS: u32 = 2;
/// A system's run condition (`Dispatch.kind`): the answer is `=true` or `=false`.
pub const DISPATCH_CONDITION: u32 = 3;
/// A hook's call (`Dispatch.kind`): the payload is the hooked entity.
pub const DISPATCH_HOOK: u32 = 4;
/// The platform pump's call (`Dispatch.kind`): the host drains what it handed the engine.
pub const DISPATCH_PLATFORM: u32 = 5;
/// A named UI registration pass (`Dispatch.kind`): the world is read only, and a changed world hash refuses it.
pub const DISPATCH_UI: u32 = 6;
/// The shared buffer's size in bytes: what a host installs, and what both sides view.
pub const SHARED_BYTES: usize = 65536;
/// Where a system call's archetypes start in the shared buffer, in words: after the time scale's four doubles.
pub const FRAME_QUERY_WORD: usize = 8;
