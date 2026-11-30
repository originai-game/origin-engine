// Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate.
// Every host member as a game reaches it: og's namespaces, the interfaces'
// classes over their handles, and the resources' methods. Each is its
// binding symbol's call (src/generated/abi.ts) with the wire's conversions;
// a member the IDL marks `custom` calls src/runtime/custom.ts instead.

import { abi } from "../runtime/host.ts";
import { custom } from "../runtime/custom.ts";
import { decodeWire, encodeWire, encodeWireOpt } from "../runtime/wire.ts";

export class SaveEdit {
  readonly #handle: number;
  constructor(handle: number) {
    this.#handle = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static handleOf(o: SaveEdit): number {
    return o.#handle;
  }
  get version(): number {
    return abi().og_save_edit_get_version(this.#handle);
  }
  types(): unknown {
    return decodeWire(abi().og_save_edit_types(this.#handle));
  }
  has(name: string): unknown {
    return custom.SaveEdit.has(this, name);
  }
  records(name: string): unknown {
    return decodeWire(abi().og_save_edit_records(this.#handle, name));
  }
  setRecords(name: string, desc?: unknown): unknown {
    return decodeWire(abi().og_save_edit_set_records(this.#handle, name, encodeWireOpt(desc)));
  }
  transform(name: string, map: Function, desc?: unknown): unknown {
    return custom.SaveEdit.transform(this, name, map, desc);
  }
  split(name: string, map: Function): unknown {
    return custom.SaveEdit.split(this, name, map);
  }
  renameType(from: string, to: string): unknown {
    return decodeWire(abi().og_save_edit_rename_type(this.#handle, from, to));
  }
  renameField(name: string, from: string, to: string): unknown {
    return decodeWire(abi().og_save_edit_rename_field(this.#handle, name, from, to));
  }
  dropType(name: string): unknown {
    return decodeWire(abi().og_save_edit_drop_type(this.#handle, name));
  }
  spawn(desc?: unknown): unknown {
    return decodeWire(abi().og_save_edit_spawn(this.#handle, encodeWireOpt(desc)));
  }
  text(): unknown {
    return decodeWire(abi().og_save_edit_text(this.#handle));
  }
  close(): void {
    return abi().og_save_edit_close(this.#handle);
  }
}

export class SpatialIndex {
  readonly #handle: number;
  constructor(handle: number) {
    this.#handle = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static handleOf(o: SpatialIndex): number {
    return o.#handle;
  }
  get count(): number {
    return abi().og_spatial_index_get_count(this.#handle);
  }
  within(center: unknown, radius: number): unknown {
    return decodeWire(abi().og_spatial_index_within(this.#handle, encodeWire(center), radius));
  }
  nearest(center: unknown, count: number): unknown {
    return decodeWire(abi().og_spatial_index_nearest(this.#handle, encodeWire(center), count));
  }
}

export class World {
  /** Its handle, which the host functions taking one read. */
  readonly id: number;
  constructor(handle: number) {
    this.id = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static handleOf(o: World): number {
    return o.id;
  }
  get tick(): number {
    return abi().og_world_get_tick(this.id);
  }
  spawn(desc?: unknown): unknown {
    return custom.World.spawn(this, desc);
  }
  despawn(entity: number): unknown {
    return custom.World.despawn(this, entity);
  }
  alive(entity: number): boolean {
    return abi().og_world_alive(this.id, entity);
  }
  has(entity: number, component: { readonly name: string }): boolean {
    return abi().og_world_has(this.id, entity, component.name);
  }
  insert(entity: number, component: { readonly name: string }, value?: unknown): unknown {
    return custom.World.insert(this, entity, component, value);
  }
  remove(entity: number, component: { readonly name: string }): unknown {
    return custom.World.remove(this, entity, component);
  }
  get(entity: number, component: { readonly name: string }): unknown {
    return custom.World.get(this, entity, component);
  }
  set(entity: number, component: { readonly name: string }, value: unknown): unknown {
    return custom.World.set(this, entity, component, value);
  }
  resource(resource: { readonly name: string }): unknown {
    return custom.World.resource(this, resource);
  }
  children(entity: number): unknown {
    return decodeWire(abi().og_world_children(this.id, entity));
  }
  removed(component: { readonly name: string }): unknown {
    return custom.World.removed(this, component);
  }
  spatial(desc?: unknown): unknown {
    return custom.World.spatial(this, desc);
  }
  state(name: string): unknown {
    return decodeWire(abi().og_world_state(this.id, name));
  }
  setState(name: string, value: string): unknown {
    return decodeWire(abi().og_world_set_state(this.id, name, value));
  }
  find(name: string): unknown {
    return decodeWire(abi().og_world_find(this.id, name));
  }
  prefabOf(entity: number): unknown {
    return decodeWire(abi().og_world_prefab_of(this.id, entity));
  }
  nameOf(entity: number): unknown {
    return decodeWire(abi().og_world_name_of(this.id, entity));
  }
  setName(entity: number, name: string): unknown {
    return decodeWire(abi().og_world_set_name(this.id, entity, name));
  }
  query(desc?: unknown): unknown {
    return custom.World.query(this, desc);
  }
  events(event: { readonly name: string }): unknown {
    return custom.World.events(this, event);
  }
  emit(event: { readonly name: string }, payload: unknown): unknown {
    return custom.World.emit(this, event, payload);
  }
  instantiate(asset: number, desc?: unknown): unknown {
    return custom.World.instantiate(this, asset, desc);
  }
  snapshot(desc?: unknown): unknown {
    return custom.World.snapshot(this, desc);
  }
  openSave(save: string): unknown {
    return custom.World.openSave(this, save);
  }
  restore(save: string, desc?: unknown): unknown {
    return custom.World.restore(this, save, desc);
  }
}

export class RngStream {
  readonly #handle: number;
  constructor(handle: number) {
    this.#handle = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static handleOf(o: RngStream): number {
    return o.#handle;
  }
  get seed(): number {
    return abi().og_rng_stream_get_seed(this.#handle);
  }
  next(): number {
    return abi().og_rng_stream_next(this.#handle);
  }
  range(low: number, high: number): number {
    return abi().og_rng_stream_range(this.#handle, low, high);
  }
  integer(low: number, high: number): number {
    return abi().og_rng_stream_integer(this.#handle, low, high);
  }
  chance(p: number): boolean {
    return abi().og_rng_stream_chance(this.#handle, p);
  }
  weighted(weights: unknown): number {
    return abi().og_rng_stream_weighted(this.#handle, encodeWire(weights ?? []));
  }
  permutation(n: number): unknown {
    return decodeWire(abi().og_rng_stream_permutation(this.#handle, n));
  }
  fork(label: string): RngStream {
    const r = abi().og_rng_stream_fork(this.#handle, label);
    return r === this.#handle ? this : new RngStream(r);
  }
}

export class TweenTimeline {
  readonly #handle: number;
  constructor(handle: number) {
    this.#handle = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static handleOf(o: TweenTimeline): number {
    return o.#handle;
  }
  get tween(): number {
    return abi().og_tween_timeline_get_tween(this.#handle);
  }
  get error(): unknown {
    return decodeWire(abi().og_tween_timeline_get_error(this.#handle));
  }
  to(targets: unknown, vars?: unknown, position?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_to(this.#handle, encodeWire(targets), encodeWireOpt(vars), encodeWireOpt(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  from(targets: unknown, vars?: unknown, position?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_from(this.#handle, encodeWire(targets), encodeWireOpt(vars), encodeWireOpt(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  fromTo(targets: unknown, vars?: unknown, position?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_from_to(this.#handle, encodeWire(targets), encodeWireOpt(vars), encodeWireOpt(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  set(targets: unknown, vars?: unknown, position?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_set(this.#handle, encodeWire(targets), encodeWireOpt(vars), encodeWireOpt(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  call(name: string, position?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_call(this.#handle, name, encodeWireOpt(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  addLabel(label: string, position?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_add_label(this.#handle, label, encodeWireOpt(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  add(child: unknown, position?: unknown): unknown {
    return custom.TweenTimeline.add(this, child, position);
  }
  play(from?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_play(this.#handle, encodeWireOpt(from));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  pause(at?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_pause(this.#handle, encodeWireOpt(at));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  resume(): TweenTimeline {
    const r = abi().og_tween_timeline_resume(this.#handle);
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  reverse(from?: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_reverse(this.#handle, encodeWireOpt(from));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  restart(): TweenTimeline {
    const r = abi().og_tween_timeline_restart(this.#handle);
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  seek(position: unknown): TweenTimeline {
    const r = abi().og_tween_timeline_seek(this.#handle, encodeWire(position));
    return r === this.#handle ? this : new TweenTimeline(r);
  }
  progress(value?: number): number {
    return abi().og_tween_timeline_progress(this.#handle, value);
  }
  time(): number {
    return abi().og_tween_timeline_time(this.#handle);
  }
  duration(): number {
    return abi().og_tween_timeline_duration(this.#handle);
  }
  timeScale(value?: number): number {
    return abi().og_tween_timeline_time_scale(this.#handle, value);
  }
  isActive(): boolean {
    return abi().og_tween_timeline_is_active(this.#handle);
  }
  kill(): boolean {
    return abi().og_tween_timeline_kill(this.#handle);
  }
}

export class RuntimeProbe {
  readonly #handle: number;
  constructor(handle: number) {
    this.#handle = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static handleOf(o: RuntimeProbe): number {
    return o.#handle;
  }
  get engineBuild(): string {
    return abi().og_runtime_probe_get_engine_build(this.#handle);
  }
  tick(): number {
    return abi().og_runtime_probe_tick(this.#handle);
  }
  state(): unknown {
    return decodeWire(abi().og_runtime_probe_state(this.#handle));
  }
  advance(steps: number): unknown {
    return custom.RuntimeProbe.advance(this, steps);
  }
  pause(): boolean {
    return abi().og_runtime_probe_pause(this.#handle);
  }
  resume(): boolean {
    return abi().og_runtime_probe_resume(this.#handle);
  }
  input(event: unknown): boolean {
    return abi().og_runtime_probe_input(this.#handle, encodeWire(event));
  }
  accepted(): number {
    return abi().og_runtime_probe_accepted(this.#handle);
  }
  pick(x: number, y: number): unknown {
    return decodeWire(abi().og_runtime_probe_pick(this.#handle, x, y));
  }
  entity(id: string): unknown {
    return decodeWire(abi().og_runtime_probe_entity(this.#handle, id));
  }
  bounds(id: string): unknown {
    return decodeWire(abi().og_runtime_probe_bounds(this.#handle, id));
  }
  patch(id: string, parameter: string, value: unknown): boolean {
    return abi().og_runtime_probe_patch(this.#handle, id, parameter, encodeWire(value ?? null));
  }
  run(program: unknown): unknown {
    return custom.RuntimeProbe.run(this, program);
  }
}

export class EngineProbe extends RuntimeProbe {
  readonly #handle: number;
  constructor(handle: number) {
    super(handle);
    this.#handle = handle;
  }
  /** The handle the host knows it by, for the members src/runtime/custom.ts implements. */
  static override handleOf(o: EngineProbe): number {
    return o.#handle;
  }
  hello(): unknown {
    return decodeWire(abi().og_engine_probe_hello(this.#handle));
  }
  capture(width?: number, height?: number, fit?: number, region?: unknown): unknown {
    return decodeWire(abi().og_engine_probe_capture(this.#handle, width, height, fit, encodeWireOpt(region)));
  }
  captureViews(views: unknown, width?: number, height?: number, fit?: number): unknown {
    return decodeWire(abi().og_engine_probe_capture_views(this.#handle, encodeWire(views ?? []), width, height, fit));
  }
  visible(id: string): unknown {
    return decodeWire(abi().og_engine_probe_visible(this.#handle, id));
  }
  marks(desc?: unknown): unknown {
    return decodeWire(abi().og_engine_probe_marks(this.#handle, encodeWireOpt(desc)));
  }
  timeline(): unknown {
    return decodeWire(abi().og_engine_probe_timeline(this.#handle));
  }
  sweep(desc?: unknown): unknown {
    return decodeWire(abi().og_engine_probe_sweep(this.#handle, encodeWireOpt(desc)));
  }
  reload(): unknown {
    return decodeWire(abi().og_engine_probe_reload(this.#handle));
  }
  snapshot(): unknown {
    return custom.EngineProbe.snapshot(this);
  }
  restore(id: string): unknown {
    return custom.EngineProbe.restore(this, id);
  }
  dump(desc?: unknown): unknown {
    return decodeWire(abi().og_engine_probe_dump(this.#handle, encodeWireOpt(desc)));
  }
  commands(script: string): unknown {
    return decodeWire(abi().og_engine_probe_commands(this.#handle, script));
  }
  listen(seconds?: number): unknown {
    return decodeWire(abi().og_engine_probe_listen(this.#handle, seconds));
  }
  memory(): unknown {
    return decodeWire(abi().og_engine_probe_memory(this.#handle));
  }
  describe(joints?: string): unknown {
    return decodeWire(abi().og_engine_probe_describe(this.#handle, joints));
  }
  expect(what: string): unknown {
    return decodeWire(abi().og_engine_probe_expect(this.#handle, what));
  }
  expectations(): unknown {
    return decodeWire(abi().og_engine_probe_expectations(this.#handle));
  }
  assertions(take?: boolean): unknown {
    return decodeWire(abi().og_engine_probe_assertions(this.#handle, take));
  }
  assertionEvents(): unknown {
    return decodeWire(abi().og_engine_probe_assertion_events(this.#handle));
  }
  observe(records?: unknown, types?: boolean): unknown {
    return decodeWire(abi().og_engine_probe_observe(this.#handle, encodeWireOpt(records), types));
  }
  pickUi(x: number, y: number): unknown {
    return decodeWire(abi().og_engine_probe_pick_ui(this.#handle, x, y));
  }
  ui(within?: unknown): unknown {
    return decodeWire(abi().og_engine_probe_ui(this.#handle, encodeWireOpt(within)));
  }
  uiAct(request: unknown): unknown {
    return decodeWire(abi().og_engine_probe_ui_act(this.#handle, encodeWire(request)));
  }
  logs(take?: boolean): unknown {
    return decodeWire(abi().og_engine_probe_logs(this.#handle, take));
  }
  set(target: string, value: unknown): unknown {
    return decodeWire(abi().og_engine_probe_set(this.#handle, target, encodeWire(value ?? null)));
  }
  get(target: string): unknown {
    return decodeWire(abi().og_engine_probe_get(this.#handle, target));
  }
}

/** The methods each engine resource's object carries beside its fields, made for one world. */
export const resourceMethods: Readonly<Record<string, (world: number) => object>> = Object.freeze({
  "og.Rng": (world: number) => ({
    next: (): unknown => custom.Rng.next(world),
    range: (low: number, high: number): unknown => custom.Rng.range(world, low, high),
    integer: (low: number, high: number): unknown => custom.Rng.integer(world, low, high),
    chance: (p: number): unknown => custom.Rng.chance(world, p),
    weighted: (weights: unknown): unknown => custom.Rng.weighted(world, weights),
    permutation: (n: number): unknown => custom.Rng.permutation(world, n),
    fork: (label: string): unknown => custom.Rng.fork(world, label),
    reset: (): unknown => custom.Rng.reset(world),
  }),
  "og.Input": (world: number) => ({
    down: (key: string): boolean => abi().og_input_down(world, key),
    justPressed: (key: string): boolean => abi().og_input_just_pressed(world, key),
    justReleased: (key: string): boolean => abi().og_input_just_released(world, key),
    axis: (negative: string, positive: string): number => abi().og_input_axis(world, negative, positive),
    axis2: (left: string, right: string, down: string, up: string): unknown => decodeWire(abi().og_input_axis2(world, left, right, down, up)),
    buttonDown: (button: string): boolean => abi().og_input_button_down(world, button),
    buttonJustPressed: (button: string): boolean => abi().og_input_button_just_pressed(world, button),
    buttonJustReleased: (button: string): boolean => abi().og_input_button_just_released(world, button),
  }),
  "og.Pointers": (world: number) => ({
    down: (id: number): boolean => abi().og_pointers_down(world, id),
    justPressed: (id: number): boolean => abi().og_pointers_just_pressed(world, id),
    justReleased: (id: number): boolean => abi().og_pointers_just_released(world, id),
    position: (id: number): unknown => decodeWire(abi().og_pointers_position(world, id)),
    start: (id: number): unknown => decodeWire(abi().og_pointers_start(world, id)),
    count: (): number => abi().og_pointers_count(world),
  }),
  "og.Gamepad": (world: number) => ({
    connected: (pad?: number): boolean => abi().og_gamepad_connected(world, pad),
    down: (button: string, pad?: number): boolean => abi().og_gamepad_down(world, button, pad),
    justPressed: (button: string, pad?: number): boolean => abi().og_gamepad_just_pressed(world, button, pad),
    justReleased: (button: string, pad?: number): boolean => abi().og_gamepad_just_released(world, button, pad),
    axis: (axis: string, pad?: number): number => abi().og_gamepad_axis(world, axis, pad),
  }),
  "og.Camera": (world: number) => ({
    lookAt: (target: unknown): void => abi().og_camera_look_at(world, encodeWire(target)),
    worldToScreen: (point: unknown): unknown => decodeWire(abi().og_camera_world_to_screen(world, encodeWire(point))),
    screenToRay: (x: number, y: number): unknown => decodeWire(abi().og_camera_screen_to_ray(world, x, y)),
  }),
});

/** The package's own functions (`defineComponent`). */
export const top = Object.freeze({
  defineComponent: (name: string, fields: unknown): unknown => custom.reflect.defineComponent(name, fields),
  defineResource: (name: string, fields: unknown): unknown => custom.reflect.defineResource(name, fields),
  defineEvent: (name: string, fields: unknown): unknown => custom.reflect.defineEvent(name, fields),
  defineHook: (name: string, component: { readonly name: string }, desc: unknown, run: Function): unknown => custom.system.defineHook(name, component, desc, run),
  defineSystem: (name: string, desc: unknown, run: Function): unknown => custom.system.defineSystem(name, desc, run),
});

/** og's functions and namespaces. */
export const og = Object.freeze({
  game: (desc?: unknown): unknown => custom.game.game(desc),
  transform: Object.freeze({
    compose: (position: unknown, quaternion: unknown, scale: unknown): unknown => decodeWire(abi().og_transform_compose(encodeWire(position), encodeWire(quaternion), encodeWire(scale))),
    decompose: (matrix: unknown): unknown => decodeWire(abi().og_transform_decompose(encodeWire(matrix))),
    matrixWorld: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_transform_matrix_world(world.id, entity)),
    lookAt: (eye: unknown, target: unknown, up?: unknown): unknown => decodeWire(abi().og_transform_look_at(encodeWire(eye), encodeWire(target), encodeWireOpt(up))),
    face: (position: unknown, target: unknown, up?: unknown): unknown => decodeWire(abi().og_transform_face(encodeWire(position), encodeWire(target), encodeWireOpt(up))),
    forward: (quaternion: unknown): unknown => decodeWire(abi().og_transform_forward(encodeWire(quaternion))),
    right: (quaternion: unknown): unknown => decodeWire(abi().og_transform_right(encodeWire(quaternion))),
    up: (quaternion: unknown): unknown => decodeWire(abi().og_transform_up(encodeWire(quaternion))),
    cameraForward: (quaternion: unknown): unknown => decodeWire(abi().og_transform_camera_forward(encodeWire(quaternion))),
    cameraRight: (quaternion: unknown): unknown => decodeWire(abi().og_transform_camera_right(encodeWire(quaternion))),
    heading: (quaternion: unknown): number => abi().og_transform_heading(encodeWire(quaternion)),
    fromHeading: (heading: number): unknown => decodeWire(abi().og_transform_from_heading(heading)),
    face2d: (position: unknown, target: unknown): unknown => decodeWire(abi().og_transform_face2d(encodeWire(position), encodeWire(target))),
    forward2d: (quaternion: unknown): unknown => decodeWire(abi().og_transform_forward2d(encodeWire(quaternion))),
    heading2d: (quaternion: unknown): number => abi().og_transform_heading2d(encodeWire(quaternion)),
    fromHeading2d: (heading: number): unknown => decodeWire(abi().og_transform_from_heading2d(heading)),
    fromAxisAngle: (axis: unknown, angle: number): unknown => decodeWire(abi().og_transform_from_axis_angle(encodeWire(axis), angle)),
  }),
  time: Object.freeze({
    setScale: (world: { readonly id: number }, scale: number): unknown => decodeWire(abi().og_time_set_scale(world.id, scale)),
    hitStop: (world: { readonly id: number }, ticks: number): unknown => decodeWire(abi().og_time_hit_stop(world.id, ticks)),
    setGroupScale: (world: { readonly id: number }, group: number, scale: number): unknown => decodeWire(abi().og_time_set_group_scale(world.id, group, scale)),
    groupDt: (world: { readonly id: number }, entity: number): number => abi().og_time_group_dt(world.id, entity),
  }),
  procgen: Object.freeze({
    noise: (desc: unknown, x: number, y: number, z: number): unknown => decodeWire(abi().og_procgen_noise(encodeWire(desc ?? {}), x, y, z)),
    noiseGrad: (desc: unknown, x: number, y: number, z: number): unknown => decodeWire(abi().og_procgen_noise_grad(encodeWire(desc ?? {}), x, y, z)),
    curlNoise: (desc: unknown, x: number, y: number, z: number): unknown => decodeWire(abi().og_procgen_curl_noise(encodeWire(desc ?? {}), x, y, z)),
    worley: (seed: number, x: number, y: number, z: number, threeD: boolean, sites?: unknown): unknown => decodeWire(abi().og_procgen_worley(seed, x, y, z, threeD, encodeWireOpt(sites))),
    noiseGrid: (desc?: unknown): unknown => decodeWire(abi().og_procgen_noise_grid(encodeWireOpt(desc))),
    poissonDisk: (desc?: unknown): unknown => decodeWire(abi().og_procgen_poisson_disk(encodeWireOpt(desc))),
    place: (desc?: unknown): unknown => decodeWire(abi().og_procgen_place(encodeWireOpt(desc))),
    bsp: (desc?: unknown): unknown => decodeWire(abi().og_procgen_bsp(encodeWireOpt(desc))),
    wfc: (desc?: unknown): unknown => decodeWire(abi().og_procgen_wfc(encodeWireOpt(desc))),
    caves: (desc?: unknown): unknown => decodeWire(abi().og_procgen_caves(encodeWireOpt(desc))),
    roomGraph: (desc?: unknown): unknown => decodeWire(abi().og_procgen_room_graph(encodeWireOpt(desc))),
    wfcOverlap: (desc?: unknown): unknown => decodeWire(abi().og_procgen_wfc_overlap(encodeWireOpt(desc))),
    heightmap: (desc?: unknown, heights?: unknown, preserve?: unknown): unknown => decodeWire(abi().og_procgen_heightmap(encodeWireOpt(desc), encodeWireOpt(heights), encodeWireOpt(preserve))),
    terrainTile: (desc: unknown, x: number, z: number, heights?: unknown, preserve?: unknown): unknown => decodeWire(abi().og_procgen_terrain_tile(encodeWire(desc ?? {}), x, z, encodeWireOpt(heights), encodeWireOpt(preserve))),
    terrainVolume: (desc?: unknown): unknown => decodeWire(abi().og_procgen_terrain_volume(encodeWireOpt(desc))),
    splineConform: (desc?: unknown, section?: unknown): unknown => decodeWire(abi().og_procgen_spline_conform(encodeWireOpt(desc), encodeWireOpt(section))),
    splineAlong: (desc?: unknown, along?: unknown): unknown => decodeWire(abi().og_procgen_spline_along(encodeWireOpt(desc), encodeWireOpt(along))),
    splineRibbon: (desc?: unknown, ribbon?: unknown): unknown => decodeWire(abi().og_procgen_spline_ribbon(encodeWireOpt(desc), encodeWireOpt(ribbon))),
    building: (desc?: unknown): unknown => decodeWire(abi().og_procgen_building(encodeWireOpt(desc))),
    modular: (desc?: unknown): unknown => decodeWire(abi().og_procgen_modular(encodeWireOpt(desc))),
    plant: (desc?: unknown): unknown => decodeWire(abi().og_procgen_plant(encodeWireOpt(desc))),
    fracture: (desc?: unknown): unknown => decodeWire(abi().og_procgen_fracture(encodeWireOpt(desc))),
  }),
  input: Object.freeze({
    intent: (world: { readonly id: number }, event: { readonly name: string }, payload: unknown): unknown => decodeWire(abi().og_input_intent(world.id, event.name, encodeWire(payload))),
    takeIntents: (world: { readonly id: number }): unknown => decodeWire(abi().og_input_take_intents(world.id)),
    replayIntent: (world: { readonly id: number }, intent: unknown): unknown => decodeWire(abi().og_input_replay_intent(world.id, encodeWire(intent))),
    defineAction: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_define_action(world.id, encodeWireOpt(desc))),
    actions: (world: { readonly id: number }): unknown => decodeWire(abi().og_input_actions(world.id)),
    action: (world: { readonly id: number }, name: string): unknown => decodeWire(abi().og_input_action(world.id, name)),
    consume: (world: { readonly id: number }, name: string): boolean => abi().og_input_consume(world.id, name),
    isActionDown: (world: { readonly id: number }, name: string): boolean => abi().og_input_is_action_down(world.id, name),
    isActionJustPressed: (world: { readonly id: number }, name: string): boolean => abi().og_input_is_action_just_pressed(world.id, name),
    isActionJustReleased: (world: { readonly id: number }, name: string): boolean => abi().og_input_is_action_just_released(world.id, name),
    isActionLongPressed: (world: { readonly id: number }, name: string): boolean => abi().og_input_is_action_long_pressed(world.id, name),
    actionValue: (world: { readonly id: number }, name: string): number => abi().og_input_action_value(world.id, name),
    actionVector: (world: { readonly id: number }, name: string): unknown => decodeWire(abi().og_input_action_vector(world.id, name)),
    moveRelative: (world: { readonly id: number }, name: string, camera: unknown): unknown => decodeWire(abi().og_input_move_relative(world.id, name, encodeWire(camera))),
    setActionMaps: (world: { readonly id: number }, actionMaps: unknown): void => abi().og_input_set_action_maps(world.id, encodeWire(actionMaps ?? [])),
    actionMaps: (world: { readonly id: number }): unknown => decodeWire(abi().og_input_action_maps(world.id)),
    rebind: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_rebind(world.id, encodeWireOpt(desc))),
    conflicts: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_conflicts(world.id, encodeWireOpt(desc))),
    resetBindings: (world: { readonly id: number }, action?: string): unknown => decodeWire(abi().og_input_reset_bindings(world.id, action)),
    setToggle: (world: { readonly id: number }, action: string, on: boolean): unknown => decodeWire(abi().og_input_set_toggle(world.id, action, on)),
    saveBindings: (world: { readonly id: number }): unknown => decodeWire(abi().og_input_save_bindings(world.id)),
    loadBindings: (world: { readonly id: number }, bindings: unknown): unknown => decodeWire(abi().og_input_load_bindings(world.id, encodeWire(bindings))),
    startCapture: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_start_capture(world.id, encodeWireOpt(desc))),
    capture: (world: { readonly id: number }): unknown => decodeWire(abi().og_input_capture(world.id)),
    cancelCapture: (world: { readonly id: number }): void => abi().og_input_cancel_capture(world.id),
    applyCapture: (world: { readonly id: number }, policy?: string): unknown => decodeWire(abi().og_input_apply_capture(world.id, policy)),
    glyph: (world: { readonly id: number }, action: string, device?: string): unknown => decodeWire(abi().og_input_glyph(world.id, action, device)),
    glyphs: (world: { readonly id: number }, action: string, device?: string): unknown => decodeWire(abi().og_input_glyphs(world.id, action, device)),
    controlGlyph: (control: string, device?: string): unknown => decodeWire(abi().og_input_control_glyph(control, device)),
    device: (world: { readonly id: number }): string => abi().og_input_device(world.id),
    padDevice: (world: { readonly id: number }, pad: number): unknown => decodeWire(abi().og_input_pad_device(world.id, pad)),
    setDeadzones: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_set_deadzones(world.id, encodeWireOpt(desc))),
    setSensitivity: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_set_sensitivity(world.id, encodeWireOpt(desc))),
    sensitivity: (world: { readonly id: number }, action: string, device?: string): unknown => decodeWire(abi().og_input_sensitivity(world.id, action, device)),
    setKeyboardLayout: (labels: unknown): void => abi().og_input_set_keyboard_layout(encodeWire(labels ?? [])),
    keyboardLayout: (): unknown => decodeWire(abi().og_input_keyboard_layout()),
    setMouse: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_set_mouse(world.id, encodeWireOpt(desc))),
    mouse: (world: { readonly id: number }): unknown => decodeWire(abi().og_input_mouse(world.id)),
    rumble: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_input_rumble(world.id, encodeWireOpt(desc))),
  }),
  camera: Object.freeze({
    shake: (world: { readonly id: number }, trauma: number): unknown => decodeWire(abi().og_camera_shake(world.id, trauma)),
    punch: (world: { readonly id: number }, amount: number): unknown => decodeWire(abi().og_camera_punch(world.id, amount)),
    kick: (world: { readonly id: number }, direction: unknown, distance: number): unknown => decodeWire(abi().og_camera_kick(world.id, encodeWire(direction), distance)),
  }),
  render: Object.freeze({
    snap: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_render_snap(world.id, entity)),
    snapCamera: (world: { readonly id: number }): void => abi().og_render_snap_camera(world.id),
    compile: (world: { readonly id: number }): void => abi().og_render_compile(world.id),
    reveal: (world: { readonly id: number }, entity: number, seconds: number): unknown => decodeWire(abi().og_render_reveal(world.id, entity, seconds)),
    ribbon: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_ribbon(world.id, encodeWireOpt(desc))),
    sprite: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_sprite(world.id, encodeWireOpt(desc))),
    floatingText: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_floating_text(world.id, encodeWireOpt(desc))),
    measureText: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_measure_text(world.id, encodeWireOpt(desc))),
    boxGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_box_geometry(world.id, encodeWireOpt(desc))),
    planeGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_plane_geometry(world.id, encodeWireOpt(desc))),
    sphereGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_sphere_geometry(world.id, encodeWireOpt(desc))),
    standardMaterial: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_standard_material(world.id, encodeWireOpt(desc))),
    updateMaterial: (world: { readonly id: number }, material: number, desc?: unknown): unknown => decodeWire(abi().og_render_update_material(world.id, material, encodeWireOpt(desc))),
    shaderMaterial: (world: { readonly id: number }, shader: number, desc?: unknown): unknown => decodeWire(abi().og_render_shader_material(world.id, shader, encodeWireOpt(desc))),
    setMaterialShader: (world: { readonly id: number }, material: number, shader: unknown): unknown => decodeWire(abi().og_render_set_material_shader(world.id, material, encodeWire(shader ?? null))),
    setShaderParam: (world: { readonly id: number }, material: number, name: string, value: unknown): unknown => decodeWire(abi().og_render_set_shader_param(world.id, material, name, encodeWire(value ?? []))),
    applyLook: (world: { readonly id: number }, look: number): unknown => decodeWire(abi().og_render_apply_look(world.id, look)),
    applyQuality: (world: { readonly id: number }, preset: string): unknown => decodeWire(abi().og_render_apply_quality(world.id, preset)),
    setDisplay: (world: { readonly id: number }, settings?: unknown): unknown => decodeWire(abi().og_render_set_display(world.id, encodeWireOpt(settings))),
    resetDisplay: (world: { readonly id: number }): unknown => decodeWire(abi().og_render_reset_display(world.id)),
    display: (world: { readonly id: number }): unknown => decodeWire(abi().og_render_display(world.id)),
    look: (world: { readonly id: number }): unknown => decodeWire(abi().og_render_look(world.id)),
    capabilities: (world: { readonly id: number }): unknown => decodeWire(abi().og_render_capabilities(world.id)),
    text: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_text(world.id, encodeWireOpt(desc))),
    bufferGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_buffer_geometry(world.id, encodeWireOpt(desc))),
    updateGeometry: (world: { readonly id: number }, geometry: number, desc?: unknown): unknown => decodeWire(abi().og_render_update_geometry(world.id, geometry, encodeWireOpt(desc))),
    geometryInfo: (world: { readonly id: number }, geometry: number): unknown => decodeWire(abi().og_render_geometry_info(world.id, geometry)),
    cylinderGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_cylinder_geometry(world.id, encodeWireOpt(desc))),
    coneGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_cone_geometry(world.id, encodeWireOpt(desc))),
    capsuleGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_capsule_geometry(world.id, encodeWireOpt(desc))),
    torusGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_torus_geometry(world.id, encodeWireOpt(desc))),
    ringGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_ring_geometry(world.id, encodeWireOpt(desc))),
    circleGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_circle_geometry(world.id, encodeWireOpt(desc))),
    tubeGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_tube_geometry(world.id, encodeWireOpt(desc))),
    shapeGeometry: (world: { readonly id: number }, desc?: unknown): unknown => custom.render.shapeGeometry(world, desc),
    extrudeGeometry: (world: { readonly id: number }, desc?: unknown): unknown => custom.render.extrudeGeometry(world, desc),
    latheGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_lathe_geometry(world.id, encodeWireOpt(desc))),
    polyhedronGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_polyhedron_geometry(world.id, encodeWireOpt(desc))),
    icosahedronGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_icosahedron_geometry(world.id, encodeWireOpt(desc))),
    dodecahedronGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_dodecahedron_geometry(world.id, encodeWireOpt(desc))),
    octahedronGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_octahedron_geometry(world.id, encodeWireOpt(desc))),
    tetrahedronGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_tetrahedron_geometry(world.id, encodeWireOpt(desc))),
    rockGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_rock_geometry(world.id, encodeWireOpt(desc))),
    sweepGeometry: (world: { readonly id: number }, desc?: unknown): unknown => custom.render.sweepGeometry(world, desc),
    csgGeometry: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_csg_geometry(world.id, encodeWireOpt(desc))),
    mergeGeometries: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_merge_geometries(world.id, encodeWireOpt(desc))),
    lines: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_lines(world.id, encodeWireOpt(desc))),
    points: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_points(world.id, encodeWireOpt(desc))),
    raycast: (world: { readonly id: number }, ray: unknown, desc?: unknown): unknown => decodeWire(abi().og_render_raycast(world.id, encodeWire(ray), encodeWireOpt(desc))),
    light2dAt: (world: { readonly id: number }, point: unknown, layers?: number): unknown => decodeWire(abi().og_render_light2d_at(world.id, encodeWire(point), layers)),
    renderTarget: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_render_render_target(world.id, encodeWireOpt(desc))),
    setPostParam: (world: { readonly id: number }, post: number, name: string, value: unknown): unknown => decodeWire(abi().og_render_set_post_param(world.id, post, name, encodeWire(value ?? []))),
    postErrors: (world: { readonly id: number }): unknown => decodeWire(abi().og_render_post_errors(world.id)),
    bakedLighting: (world: { readonly id: number }): unknown => decodeWire(abi().og_render_baked_lighting(world.id)),
  }),
  load: Object.freeze({
    field: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_field(world.id, path)),
    bundle: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_bundle(world.id, path)),
    bundleInfo: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_bundle_info(world.id, asset)),
    progress: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_progress(world.id, asset)),
    defaultBundle: (world: { readonly id: number }): unknown => decodeWire(abi().og_load_default_bundle(world.id)),
    gltf: (world: { readonly id: number }, path: string, desc?: unknown): unknown => decodeWire(abi().og_load_gltf(world.id, path, encodeWireOpt(desc))),
    scene: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_scene(world.id, path)),
    prefab: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_prefab(world.id, path)),
    font: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_font(world.id, path)),
    fontInfo: (world: { readonly id: number }, font: number): unknown => decodeWire(abi().og_load_font_info(world.id, font)),
    sound: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_sound(world.id, path)),
    lut: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_lut(world.id, path)),
    environment: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_environment(world.id, path)),
    environmentSun: (world: { readonly id: number }, map: number, rotation?: number, intensity?: number): unknown => decodeWire(abi().og_load_environment_sun(world.id, map, rotation, intensity)),
    emitter: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_emitter(world.id, path)),
    effect: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_effect(world.id, path)),
    shader: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_shader(world.id, path)),
    post: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_post(world.id, path)),
    vector: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_vector(world.id, path)),
    uiMaterial: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_ui_material(world.id, path)),
    texture: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_texture(world.id, path)),
    textureArray: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_texture_array(world.id, path)),
    style: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_style(world.id, path)),
    layout: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_layout(world.id, path)),
    look: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_look(world.id, path)),
    lookInfo: (world: { readonly id: number }, look: number): unknown => decodeWire(abi().og_load_look_info(world.id, look)),
    palette: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_palette(world.id, path)),
    soundInfo: (world: { readonly id: number }, sound: number): unknown => decodeWire(abi().og_load_sound_info(world.id, sound)),
    status: (world: { readonly id: number }, asset: number): string => abi().og_load_status(world.id, asset),
    error: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_error(world.id, asset)),
    gltfInfo: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_gltf_info(world.id, asset)),
    animation: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_animation(world.id, path)),
    animgraph: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_animgraph(world.id, path)),
    rig: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_rig(world.id, path)),
    flipbook: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_flipbook(world.id, path)),
    tilemap: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_tilemap(world.id, path)),
    video: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_video(world.id, path)),
    videoInfo: (world: { readonly id: number }, video: number): unknown => decodeWire(abi().og_load_video_info(world.id, video)),
    timeline: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_timeline(world.id, path)),
    vfx: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_vfx(world.id, path)),
    rig2d: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_load_rig2d(world.id, path)),
    imageData: (world: { readonly id: number }, name: string, bytes: Uint8Array, desc?: unknown): unknown => decodeWire(abi().og_load_image_data(world.id, name, bytes, encodeWireOpt(desc))),
    gltfData: (world: { readonly id: number }, name: string, bytes: Uint8Array, desc?: unknown): unknown => decodeWire(abi().og_load_gltf_data(world.id, name, bytes, encodeWireOpt(desc))),
    environmentData: (world: { readonly id: number }, name: string, bytes: Uint8Array, desc?: unknown): unknown => decodeWire(abi().og_load_environment_data(world.id, name, bytes, encodeWireOpt(desc))),
    data: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_load_data(world.id, encodeWireOpt(desc))),
    dataJson: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_data_json(world.id, asset)),
    dataBytes: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_data_bytes(world.id, asset)),
    pack: (world: { readonly id: number }, entry?: unknown): unknown => decodeWire(abi().og_load_pack(world.id, encodeWireOpt(entry))),
    environmentInfo: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_environment_info(world.id, asset)),
    release: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_release(world.id, asset)),
    imageInfo: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_load_image_info(world.id, asset)),
    completions: (world: { readonly id: number }): unknown => decodeWire(abi().og_load_completions(world.id)),
    replayCompletions: (world: { readonly id: number }, completions: unknown): unknown => decodeWire(abi().og_load_replay_completions(world.id, encodeWire(completions ?? []))),
  }),
  physics: Object.freeze({
    resizeCharacter: (world: { readonly id: number }, entity: number, height: number, radius: number): unknown => decodeWire(abi().og_physics_resize_character(world.id, entity, height, radius)),
    water: (world: { readonly id: number }, point: unknown): unknown => decodeWire(abi().og_physics_water(world.id, encodeWire(point))),
    waterHeight: (world: { readonly id: number }, entity: number, x: number, z: number): unknown => decodeWire(abi().og_physics_water_height(world.id, entity, x, z)),
    castRay: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_cast_ray(world.id, encodeWireOpt(desc))),
    castRayAll: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_cast_ray_all(world.id, encodeWireOpt(desc))),
    projectPoint: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_project_point(world.id, encodeWireOpt(desc))),
    castShape: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_cast_shape(world.id, encodeWireOpt(desc))),
    castShapeAll: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_cast_shape_all(world.id, encodeWireOpt(desc))),
    overlap: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_overlap(world.id, encodeWireOpt(desc))),
    overlapPoint: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_physics_overlap_point(world.id, encodeWireOpt(desc))),
    massProperties: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_mass_properties(world.id, entity)),
    velocityAtPoint: (world: { readonly id: number }, entity: number, point: unknown): unknown => decodeWire(abi().og_physics_velocity_at_point(world.id, entity, encodeWire(point))),
    sensorContents: (world: { readonly id: number }, sensor: number): unknown => decodeWire(abi().og_physics_sensor_contents(world.id, sensor)),
    applyForce: (world: { readonly id: number }, entity: number, force: unknown, point?: unknown): unknown => decodeWire(abi().og_physics_apply_force(world.id, entity, encodeWire(force), encodeWireOpt(point))),
    applyImpulse: (world: { readonly id: number }, entity: number, impulse: unknown, point?: unknown): unknown => decodeWire(abi().og_physics_apply_impulse(world.id, entity, encodeWire(impulse), encodeWireOpt(point))),
    applyTorque: (world: { readonly id: number }, entity: number, torque: unknown): unknown => decodeWire(abi().og_physics_apply_torque(world.id, entity, encodeWire(torque))),
    applyTorqueImpulse: (world: { readonly id: number }, entity: number, torque: unknown): unknown => decodeWire(abi().og_physics_apply_torque_impulse(world.id, entity, encodeWire(torque))),
    setMesh: (world: { readonly id: number }, mesh: number, desc?: unknown): unknown => decodeWire(abi().og_physics_set_mesh(world.id, mesh, encodeWireOpt(desc))),
    ropePoints: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_rope_points(world.id, entity)),
    garmentPoints: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_garment_points(world.id, entity)),
    clothPoints: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_cloth_points(world.id, entity)),
    softBodyPoints: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_soft_body_points(world.id, entity)),
    fluidParticles: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_fluid_particles(world.id, entity)),
    fluid3dParticles: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_fluid3d_particles(world.id, entity)),
    vehicleWheels: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_vehicle_wheels(world.id, entity)),
    ragdollRigFromSkeleton: (world: { readonly id: number }, skeleton: number, bones: unknown): unknown => decodeWire(abi().og_physics_ragdoll_rig_from_skeleton(world.id, skeleton, encodeWire(bones ?? []))),
    setRagdollRig: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_physics_set_ragdoll_rig(world.id, entity, encodeWireOpt(desc))),
    ragdollPose: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_physics_ragdoll_pose(world.id, entity)),
    applyRagdollImpulse: (world: { readonly id: number }, entity: number, boneIndex: number, impulse: unknown, point: unknown): unknown => decodeWire(abi().og_physics_apply_ragdoll_impulse(world.id, entity, boneIndex, encodeWire(impulse), encodeWire(point))),
    stats: (world: { readonly id: number }): unknown => decodeWire(abi().og_physics_stats(world.id)),
  }),
  atmosphere: Object.freeze({
    timeOfDay: (world: { readonly id: number }): number => abi().og_atmosphere_time_of_day(world.id),
    season: (world: { readonly id: number }): unknown => decodeWire(abi().og_atmosphere_season(world.id)),
  }),
  anim: Object.freeze({
    getNodeMatrix: (world: { readonly id: number }, entity: number, node: number): unknown => decodeWire(abi().og_anim_get_node_matrix(world.id, entity, node)),
    graph: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_anim_graph(world.id, encodeWireOpt(desc))),
    humanoid: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_anim_humanoid(world.id, encodeWireOpt(desc))),
    retarget: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_anim_retarget(world.id, encodeWireOpt(desc))),
    mirror: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_anim_mirror(world.id, encodeWireOpt(desc))),
    rig2dInfo: (world: { readonly id: number }, rig: number): unknown => decodeWire(abi().og_anim_rig2d_info(world.id, rig)),
    skeleton2dBoxes: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_anim_skeleton2d_boxes(world.id, entity)),
  }),
  tween: Object.freeze({
    to: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tween_to(world.id, encodeWireOpt(desc))),
    from: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tween_from(world.id, encodeWireOpt(desc))),
    fromTo: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tween_from_to(world.id, encodeWireOpt(desc))),
    sequence: (world: { readonly id: number }, steps: unknown, desc?: unknown): unknown => decodeWire(abi().og_tween_sequence(world.id, encodeWire(steps ?? []), encodeWireOpt(desc))),
    parallel: (world: { readonly id: number }, tweens: unknown, desc?: unknown): unknown => decodeWire(abi().og_tween_parallel(world.id, encodeWire(tweens ?? []), encodeWireOpt(desc))),
    timeline: (world: { readonly id: number }, desc?: unknown): TweenTimeline => new TweenTimeline(abi().og_tween_timeline(world.id, encodeWireOpt(desc))),
    cancel: (world: { readonly id: number }, tween: number): boolean => abi().og_tween_cancel(world.id, tween),
    cancelEntity: (world: { readonly id: number }, entity: number): number => abi().og_tween_cancel_entity(world.id, entity),
    active: (world: { readonly id: number }, tween: number): boolean => abi().og_tween_active(world.id, tween),
    squash: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tween_squash(world.id, encodeWireOpt(desc))),
    flash: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tween_flash(world.id, encodeWireOpt(desc))),
  }),
  tilemap: Object.freeze({
    setTile: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tilemap_set_tile(world.id, encodeWireOpt(desc))),
    fill: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tilemap_fill(world.id, encodeWireOpt(desc))),
    create: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tilemap_create(world.id, encodeWireOpt(desc))),
    resize: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_tilemap_resize(world.id, encodeWireOpt(desc))),
    neighbours: (world: { readonly id: number }, map: number, x: number, y: number): unknown => decodeWire(abi().og_tilemap_neighbours(world.id, map, x, y)),
    getTile: (world: { readonly id: number }, entity: number, layer: string, x: number, y: number): number => abi().og_tilemap_get_tile(world.id, entity, layer, x, y),
    cellAt: (world: { readonly id: number }, entity: number, point: unknown): unknown => decodeWire(abi().og_tilemap_cell_at(world.id, entity, encodeWire(point))),
    cellCenter: (world: { readonly id: number }, entity: number, x: number, y: number): unknown => decodeWire(abi().og_tilemap_cell_center(world.id, entity, x, y)),
  }),
  audio: Object.freeze({
    playFeedback: (world: { readonly id: number }, sound: number, desc?: unknown): unknown => decodeWire(abi().og_audio_play_feedback(world.id, sound, encodeWireOpt(desc))),
    createSound: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_audio_create_sound(world.id, encodeWireOpt(desc))),
    synth: (desc?: unknown): unknown => decodeWire(abi().og_audio_synth(encodeWireOpt(desc))),
    createSynthSound: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_audio_create_synth_sound(world.id, encodeWireOpt(desc))),
    outputLatency: (world: { readonly id: number }): unknown => custom.audio.outputLatency(world),
  }),
  nav: Object.freeze({
    grid: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_nav_grid(world.id, encodeWireOpt(desc))),
    gridFromTilemap: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_nav_grid_from_tilemap(world.id, encodeWireOpt(desc))),
    setCost: (world: { readonly id: number }, grid: number, x: number, y: number, cost: number): unknown => decodeWire(abi().og_nav_set_cost(world.id, grid, x, y, cost)),
    cellAt: (world: { readonly id: number }, grid: number, point: unknown): unknown => decodeWire(abi().og_nav_cell_at(world.id, grid, encodeWire(point))),
    findPath: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_nav_find_path(world.id, encodeWireOpt(desc))),
    flowField: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_nav_flow_field(world.id, encodeWireOpt(desc))),
    setFlowTargets: (world: { readonly id: number }, field: number, targets: unknown): unknown => decodeWire(abi().og_nav_set_flow_targets(world.id, field, encodeWire(targets ?? []))),
    flowAt: (world: { readonly id: number }, field: number, point: unknown): unknown => decodeWire(abi().og_nav_flow_at(world.id, field, encodeWire(point))),
    load: (world: { readonly id: number }, path: string, profile?: string): unknown => decodeWire(abi().og_nav_load(world.id, path, profile)),
    build: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_nav_build(world.id, encodeWireOpt(desc))),
    setObstacle: (world: { readonly id: number }, mesh: number, id: number, obstacle?: unknown): unknown => decodeWire(abi().og_nav_set_obstacle(world.id, mesh, id, encodeWireOpt(obstacle))),
    carve: (world: { readonly id: number }, mesh: number, id: number, shape?: unknown): unknown => decodeWire(abi().og_nav_carve(world.id, mesh, id, encodeWireOpt(shape))),
    setArea: (world: { readonly id: number }, mesh: number, id: number, desc?: unknown): unknown => decodeWire(abi().og_nav_set_area(world.id, mesh, id, encodeWireOpt(desc))),
    setLink: (world: { readonly id: number }, mesh: number, id: number, desc?: unknown): unknown => decodeWire(abi().og_nav_set_link(world.id, mesh, id, encodeWireOpt(desc))),
    setLinkOpen: (world: { readonly id: number }, mesh: number, id: number, open: boolean): unknown => decodeWire(abi().og_nav_set_link_open(world.id, mesh, id, open)),
    finishLink: (world: { readonly id: number }, entity: number): boolean => abi().og_nav_finish_link(world.id, entity),
    nearest: (world: { readonly id: number }, mesh: number, point: unknown, extent?: unknown): unknown => decodeWire(abi().og_nav_nearest(world.id, mesh, encodeWire(point), encodeWireOpt(extent))),
    pathOf: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_nav_path_of(world.id, entity)),
  }),
  ai: Object.freeze({
    load: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_ai_load(world.id, path)),
    create: (world: { readonly id: number }, definition: unknown): unknown => decodeWire(abi().og_ai_create(world.id, encodeWire(definition ?? null))),
    get: (world: { readonly id: number }, entity: number, key: string): unknown => decodeWire(abi().og_ai_get(world.id, entity, key)),
    set: (world: { readonly id: number }, entity: number, key: string, value: unknown): unknown => decodeWire(abi().og_ai_set(world.id, entity, key, encodeWire(value ?? null))),
    restart: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_ai_restart(world.id, entity)),
    finish: (world: { readonly id: number }, entity: number, success: boolean, action?: string): boolean => abi().og_ai_finish(world.id, entity, success, action),
    noise: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_ai_noise(world.id, encodeWireOpt(desc))),
    describe: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_ai_describe(world.id, entity)),
  }),
  story: Object.freeze({
    setSaliency: (world: { readonly id: number }, strategy: string): unknown => decodeWire(abi().og_story_set_saliency(world.id, strategy)),
    load: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_story_load(world.id, path)),
    start: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_story_start(world.id, encodeWireOpt(desc))),
    view: (world: { readonly id: number }, conversation: number): unknown => decodeWire(abi().og_story_view(world.id, conversation)),
    graph: (world: { readonly id: number }, dialogue: string): unknown => decodeWire(abi().og_story_graph(world.id, dialogue)),
    history: (world: { readonly id: number }, conversation: number): unknown => decodeWire(abi().og_story_history(world.id, conversation)),
    conversations: (world: { readonly id: number }): unknown => decodeWire(abi().og_story_conversations(world.id)),
    advance: (world: { readonly id: number }, conversation: number): unknown => decodeWire(abi().og_story_advance(world.id, conversation)),
    choose: (world: { readonly id: number }, conversation: number, index: number): unknown => decodeWire(abi().og_story_choose(world.id, conversation, index)),
    stop: (world: { readonly id: number }, conversation: number): boolean => abi().og_story_stop(world.id, conversation),
    bark: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_story_bark(world.id, encodeWireOpt(desc))),
    ambient: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_story_ambient(world.id, encodeWireOpt(desc))),
    barks: (world: { readonly id: number }): unknown => decodeWire(abi().og_story_barks(world.id)),
    get: (world: { readonly id: number }, name: string): unknown => decodeWire(abi().og_story_get(world.id, name)),
    set: (world: { readonly id: number }, name: string, value: unknown): unknown => decodeWire(abi().og_story_set(world.id, name, encodeWire(value ?? null))),
    reset: (world: { readonly id: number }): void => abi().og_story_reset(world.id),
    startQuest: (world: { readonly id: number }, id: string): unknown => decodeWire(abi().og_story_start_quest(world.id, id)),
    progress: (world: { readonly id: number }, quest: string, objective: string, amount?: number): boolean => abi().og_story_progress(world.id, quest, objective, amount),
    setStage: (world: { readonly id: number }, quest: string, stage: string): unknown => decodeWire(abi().og_story_set_stage(world.id, quest, stage)),
    completeQuest: (world: { readonly id: number }, quest: string): unknown => decodeWire(abi().og_story_complete_quest(world.id, quest)),
    failQuest: (world: { readonly id: number }, quest: string): unknown => decodeWire(abi().og_story_fail_quest(world.id, quest)),
    quest: (world: { readonly id: number }, id: string): unknown => decodeWire(abi().og_story_quest(world.id, id)),
    quests: (world: { readonly id: number }): unknown => decodeWire(abi().og_story_quests(world.id)),
    track: (world: { readonly id: number }, id: string, on: boolean): boolean => abi().og_story_track(world.id, id, on),
    markSeen: (world: { readonly id: number }, id: string): boolean => abi().og_story_mark_seen(world.id, id),
    mark: (world: { readonly id: number }, id: string, desc?: unknown): boolean => abi().og_story_mark(world.id, id, encodeWireOpt(desc)),
  }),
  platform: Object.freeze({
    storeGet: (world: { readonly id: number }, key: string): unknown => decodeWire(abi().og_platform_store_get(world.id, key)),
    storeSet: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_store_set(world.id, encodeWireOpt(desc))),
    catalogHead: (world: { readonly id: number }, catalog: string): unknown => decodeWire(abi().og_platform_catalog_head(world.id, catalog)),
    storeList: (world: { readonly id: number }): number => abi().og_platform_store_list(world.id),
    leaderboardSubmit: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_leaderboard_submit(world.id, encodeWireOpt(desc))),
    leaderboardTop: (world: { readonly id: number }, desc?: unknown): number => abi().og_platform_leaderboard_top(world.id, encodeWireOpt(desc)),
    leaderboardAround: (world: { readonly id: number }, desc?: unknown): number => abi().og_platform_leaderboard_around(world.id, encodeWireOpt(desc)),
    telemetry: (world: { readonly id: number }, name: string, attrs?: unknown): unknown => decodeWire(abi().og_platform_telemetry(world.id, name, encodeWireOpt(attrs))),
    point: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_point(world.id, encodeWireOpt(desc))),
    aiMark: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_ai_mark(world.id, encodeWireOpt(desc))),
    loadSettings: (world: { readonly id: number }): number => abi().og_platform_load_settings(world.id),
    saveSettings: (world: { readonly id: number }, value: unknown): unknown => decodeWire(abi().og_platform_save_settings(world.id, encodeWire(value ?? null))),
    saveSlot: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_save_slot(world.id, encodeWireOpt(desc))),
    loadSlot: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_load_slot(world.id, encodeWireOpt(desc))),
    products: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_products(world.id, encodeWireOpt(desc))),
    purchase: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_purchase(world.id, encodeWireOpt(desc))),
    entitlements: (world: { readonly id: number }): number => abi().og_platform_entitlements(world.id),
    consume: (world: { readonly id: number }, purchase: string): unknown => decodeWire(abi().og_platform_consume(world.id, purchase)),
    grant: (world: { readonly id: number }, purchase: string): unknown => decodeWire(abi().og_platform_grant(world.id, purchase)),
    granted: (world: { readonly id: number }, purchase: string): boolean => abi().og_platform_granted(world.id, purchase),
    adReady: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_ad_ready(world.id, encodeWireOpt(desc))),
    showAd: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_show_ad(world.id, encodeWireOpt(desc))),
    achievementUnlock: (world: { readonly id: number }, id: string): unknown => decodeWire(abi().og_platform_achievement_unlock(world.id, id)),
    achievementProgress: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_achievement_progress(world.id, encodeWireOpt(desc))),
    achievements: (world: { readonly id: number }): number => abi().og_platform_achievements(world.id),
    player: (world: { readonly id: number }): number => abi().og_platform_player(world.id),
    friends: (world: { readonly id: number }, desc?: unknown): number => abi().og_platform_friends(world.id, encodeWireOpt(desc)),
    inviteSend: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_invite_send(world.id, encodeWireOpt(desc))),
    invites: (world: { readonly id: number }): number => abi().og_platform_invites(world.id),
    share: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_share(world.id, encodeWireOpt(desc))),
    supports: (world: { readonly id: number }, method: string): boolean => abi().og_platform_supports(world.id, method),
    notice: (world: { readonly id: number }, notice: number): unknown => decodeWire(abi().og_platform_notice(world.id, notice)),
    result: (world: { readonly id: number }, request: number): unknown => decodeWire(abi().og_platform_result(world.id, request)),
    info: (world: { readonly id: number }): unknown => decodeWire(abi().og_platform_info(world.id)),
    journal: (world: { readonly id: number }): unknown => decodeWire(abi().og_platform_journal(world.id)),
    now: (world: { readonly id: number }): number => abi().og_platform_now(world.id),
    roomCreate: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_room_create(world.id, encodeWireOpt(desc))),
    roomJoin: (world: { readonly id: number }, room: string): unknown => decodeWire(abi().og_platform_room_join(world.id, room)),
    quickPlay: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_platform_quick_play(world.id, encodeWireOpt(desc))),
    roomLeave: (world: { readonly id: number }): unknown => decodeWire(abi().og_platform_room_leave(world.id)),
    roomSend: (world: { readonly id: number }, data: unknown, to?: number): unknown => custom.platform.roomSend(world, data, to),
    roomPeers: (world: { readonly id: number }): unknown => decodeWire(abi().og_platform_room_peers(world.id)),
    roomInfo: (world: { readonly id: number }): unknown => decodeWire(abi().og_platform_room_info(world.id)),
    roomMessage: (world: { readonly id: number }, message: number): unknown => custom.platform.roomMessage(world, message),
  }),
  server: Object.freeze({
    query: (world: { readonly id: number }, method: string, args?: unknown): unknown => decodeWire(abi().og_server_query(world.id, method, encodeWireOpt(args))),
    mutate: (world: { readonly id: number }, method: string, args?: unknown): unknown => decodeWire(abi().og_server_mutate(world.id, method, encodeWireOpt(args))),
    action: (world: { readonly id: number }, method: string, args?: unknown): unknown => decodeWire(abi().og_server_action(world.id, method, encodeWireOpt(args))),
    result: (world: { readonly id: number }, request: number): unknown => decodeWire(abi().og_server_result(world.id, request)),
    notice: (world: { readonly id: number }, notice: number): unknown => decodeWire(abi().og_server_notice(world.id, notice)),
    info: (world: { readonly id: number }): unknown => decodeWire(abi().og_server_info(world.id)),
  }),
  i18n: Object.freeze({
    load: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_i18n_load(world.id, path)),
    setLocale: (world: { readonly id: number }, locale: string): unknown => decodeWire(abi().og_i18n_set_locale(world.id, locale)),
    locale: (world: { readonly id: number }): unknown => decodeWire(abi().og_i18n_locale(world.id)),
    t: (world: { readonly id: number }, key: string, args?: unknown): string => abi().og_i18n_t(world.id, key, encodeWireOpt(args)),
    has: (world: { readonly id: number }, key: string): boolean => abi().og_i18n_has(world.id, key),
    formatNumber: (world: { readonly id: number }, value: number, format?: unknown): string => abi().og_i18n_format_number(world.id, value, encodeWireOpt(format)),
    formatCompact: (world: { readonly id: number }, value: number, decimals?: number): string => abi().og_i18n_format_compact(world.id, value, decimals),
    formatCurrency: (world: { readonly id: number }, amount: number, currency: string): string => abi().og_i18n_format_currency(world.id, amount, currency),
    formatDate: (world: { readonly id: number }, timeMs: number, format?: unknown): string => abi().og_i18n_format_date(world.id, timeMs, encodeWireOpt(format)),
    formatTime: (world: { readonly id: number }, timeMs: number, format?: unknown): string => abi().og_i18n_format_time(world.id, timeMs, encodeWireOpt(format)),
    formatDuration: (world: { readonly id: number }, seconds: number, style?: string): string => abi().og_i18n_format_duration(world.id, seconds, style),
  }),
  ui: Object.freeze({
    configure: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_ui_configure(world.id, encodeWireOpt(desc))),
    viewport: (world: { readonly id: number }): unknown => decodeWire(abi().og_ui_viewport(world.id)),
    theme: (world: { readonly id: number }): unknown => decodeWire(abi().og_ui_theme(world.id)),
    layout: (world: { readonly id: number }): unknown => decodeWire(abi().og_ui_layout(world.id)),
    framePointer: (): unknown => decodeWire(abi().og_ui_frame_pointer()),
    frameCursor: (): string => abi().og_ui_frame_cursor(),
    frameViewport: (): unknown => decodeWire(abi().og_ui_frame_viewport()),
    nodeRect: (world: { readonly id: number }, node: number): unknown => decodeWire(abi().og_ui_node_rect(world.id, node)),
    hasIcon: (name: string): boolean => abi().og_ui_has_icon(name),
    seconds: (): number => abi().og_ui_seconds(),
    frameDirection: (): string => abi().og_ui_frame_direction(),
    frameTheme: (): unknown => decodeWire(abi().og_ui_frame_theme()),
    frameLayout: (): unknown => decodeWire(abi().og_ui_frame_layout()),
    setVirtualCursor: (desc: unknown): void => abi().og_ui_set_virtual_cursor(encodeWire(desc ?? null)),
    virtualCursor: (): unknown => decodeWire(abi().og_ui_virtual_cursor()),
    feedback: (event: string, rise: number): void => abi().og_ui_feedback(event, rise),
    setHaptics: (intensity: number): void => abi().og_ui_set_haptics(intensity),
    tick: (): number => abi().og_ui_tick(),
    previewViewport: (world: { readonly id: number }, viewport: unknown): void => abi().og_ui_preview_viewport(world.id, encodeWire(viewport ?? null)),
  }),
  commands: Object.freeze({
    register: (name: string, handler: Function, desc?: unknown): unknown => custom.commands.register(name, handler, desc),
    parse: (script: string): unknown => decodeWire(abi().og_commands_parse(script)),
    help: (world: { readonly id: number }): unknown => decodeWire(abi().og_commands_help(world.id)),
    schedule: (world: { readonly id: number }, script: string): unknown => decodeWire(abi().og_commands_schedule(world.id, script)),
  }),
  terrain: Object.freeze({
    load: (world: { readonly id: number }, path: string): unknown => decodeWire(abi().og_terrain_load(world.id, path)),
    create: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_terrain_create(world.id, encodeWireOpt(desc))),
    sample: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_terrain_sample(world.id, encodeWireOpt(desc))),
    bounds: (world: { readonly id: number }, data: number, origin?: unknown, quaternion?: unknown, scale?: unknown): unknown => decodeWire(abi().og_terrain_bounds(world.id, data, encodeWireOpt(origin), encodeWireOpt(quaternion), encodeWireOpt(scale))),
    edit: (world: { readonly id: number }, data: number, brush?: unknown): unknown => decodeWire(abi().og_terrain_edit(world.id, data, encodeWireOpt(brush))),
    stamp: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_terrain_stamp(world.id, encodeWireOpt(desc))),
    unstamp: (world: { readonly id: number }, data: number, stamp: number): unknown => decodeWire(abi().og_terrain_unstamp(world.id, data, stamp)),
    layer: (world: { readonly id: number }, data: number, index: number): unknown => decodeWire(abi().og_terrain_layer(world.id, data, index)),
    setLayer: (world: { readonly id: number }, data: number, index: number, layer?: unknown): unknown => decodeWire(abi().og_terrain_set_layer(world.id, data, index, encodeWireOpt(layer))),
  }),
  stream: Object.freeze({
    status: (world: { readonly id: number }, group: string): unknown => decodeWire(abi().og_stream_status(world.id, group)),
    request: (world: { readonly id: number }, group: string): unknown => decodeWire(abi().og_stream_request(world.id, group)),
    release: (world: { readonly id: number }, group: string): unknown => decodeWire(abi().og_stream_release(world.id, group)),
    budget: (world: { readonly id: number }): unknown => decodeWire(abi().og_stream_budget(world.id)),
    setBudget: (world: { readonly id: number }, bytes: number): unknown => decodeWire(abi().og_stream_set_budget(world.id, bytes)),
  }),
  video: Object.freeze({
    capabilities: (world: { readonly id: number }): unknown => decodeWire(abi().og_video_capabilities(world.id)),
    setQuality: (world: { readonly id: number }, quality: string): unknown => decodeWire(abi().og_video_set_quality(world.id, quality)),
    buffering: (world: { readonly id: number }): unknown => decodeWire(abi().og_video_buffering(world.id)),
  }),
  debug: Object.freeze({
    line: (world: { readonly id: number }, from: unknown, to: unknown, desc?: unknown): void => abi().og_debug_line(world.id, encodeWire(from), encodeWire(to), encodeWireOpt(desc)),
    box: (world: { readonly id: number }, center: unknown, size: unknown, desc?: unknown): void => abi().og_debug_box(world.id, encodeWire(center), encodeWire(size), encodeWireOpt(desc)),
    sphere: (world: { readonly id: number }, center: unknown, radius: number, desc?: unknown): void => abi().og_debug_sphere(world.id, encodeWire(center), radius, encodeWireOpt(desc)),
    arrow: (world: { readonly id: number }, from: unknown, to: unknown, desc?: unknown): void => abi().og_debug_arrow(world.id, encodeWire(from), encodeWire(to), encodeWireOpt(desc)),
    axes: (world: { readonly id: number }, position: unknown, size: number, desc?: unknown): void => abi().og_debug_axes(world.id, encodeWire(position), size, encodeWireOpt(desc)),
    text: (world: { readonly id: number }, position: unknown, text: string, desc?: unknown): void => abi().og_debug_text(world.id, encodeWire(position), text, encodeWireOpt(desc)),
    clear: (world: { readonly id: number }): void => abi().og_debug_clear(world.id),
    setView: (world: { readonly id: number }, view: string): void => abi().og_debug_set_view(world.id, view),
    view: (world: { readonly id: number }): unknown => custom.debug.view(world),
    setEnabled: (world: { readonly id: number }, enabled: boolean): void => abi().og_debug_set_enabled(world.id, enabled),
    enabled: (world: { readonly id: number }): boolean => abi().og_debug_enabled(world.id),
  }),
  assert: Object.freeze({
    record: (world: { readonly id: number }, record: unknown): number => abi().og_assert_record(world.id, encodeWire(record ?? null)),
  }),
  path: Object.freeze({
    create: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_path_create(world.id, encodeWireOpt(desc))),
    find: (world: { readonly id: number }, name: string): unknown => decodeWire(abi().og_path_find(world.id, name)),
    sample: (world: { readonly id: number }, path: number, t: number): unknown => decodeWire(abi().og_path_sample(world.id, path, t)),
    length: (world: { readonly id: number }, path: number): unknown => decodeWire(abi().og_path_length(world.id, path)),
    nearest: (world: { readonly id: number }, path: number, point: unknown): unknown => decodeWire(abi().og_path_nearest(world.id, path, encodeWire(point))),
  }),
  timeline: Object.freeze({
    captions: (world: { readonly id: number }): unknown => decodeWire(abi().og_timeline_captions(world.id)),
    info: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_timeline_info(world.id, asset)),
    play: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_timeline_play(world.id, entity)),
    pause: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_timeline_pause(world.id, entity)),
    seek: (world: { readonly id: number }, entity: number, time: number): unknown => decodeWire(abi().og_timeline_seek(world.id, entity, time)),
    stop: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_timeline_stop(world.id, entity)),
  }),
  net: Object.freeze({
    submit: (world: { readonly id: number }, input?: unknown): unknown => decodeWire(abi().og_net_submit(world.id, encodeWireOpt(input))),
    shape: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_net_shape(world.id, encodeWireOpt(desc))),
    submitInput: (world: { readonly id: number }, component: { readonly name: string }, value: unknown): unknown => decodeWire(abi().og_net_submit_input(world.id, component.name, encodeWire(value ?? {}))),
    command: (world: { readonly id: number }, component: { readonly name: string }, value: unknown): unknown => decodeWire(abi().og_net_command(world.id, component.name, encodeWire(value ?? {}))),
    commands: (world: { readonly id: number }, component: { readonly name: string }): unknown => decodeWire(abi().og_net_commands(world.id, component.name)),
    status: (world: { readonly id: number }): unknown => decodeWire(abi().og_net_status(world.id)),
    resimulating: (world: { readonly id: number }): boolean => abi().og_net_resimulating(world.id),
    finalHash: (world: { readonly id: number }, tick: number): unknown => decodeWire(abi().og_net_final_hash(world.id, tick)),
    hash: (world: { readonly id: number }): string => abi().og_net_hash(world.id),
  }),
  shared: Object.freeze({
    shape: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_shared_shape(world.id, encodeWireOpt(desc))),
    join: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_shared_join(world.id, encodeWireOpt(desc))),
    leave: (world: { readonly id: number }): unknown => decodeWire(abi().og_shared_leave(world.id)),
    teleport: (world: { readonly id: number }, position: unknown): unknown => decodeWire(abi().og_shared_teleport(world.id, encodeWire(position))),
    send: (world: { readonly id: number }, component: { readonly name: string }, value: unknown): unknown => decodeWire(abi().og_shared_send(world.id, component.name, encodeWire(value ?? {}))),
    events: (world: { readonly id: number }, component: { readonly name: string }): unknown => decodeWire(abi().og_shared_events(world.id, component.name)),
    put: (world: { readonly id: number }, key: string, component: { readonly name: string }, value: unknown, desc?: unknown): unknown => decodeWire(abi().og_shared_put(world.id, key, component.name, encodeWire(value ?? {}), encodeWireOpt(desc))),
    remove: (world: { readonly id: number }, key: string, expect: unknown): unknown => decodeWire(abi().og_shared_remove(world.id, key, encodeWire(expect ?? null))),
    object: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_shared_object(world.id, entity)),
    remote: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_shared_remote(world.id, entity)),
    status: (world: { readonly id: number }): unknown => decodeWire(abi().og_shared_status(world.id)),
  }),
  motion: Object.freeze({
    pose: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_pose(world.id, entity, encodeWireOpt(desc))),
    place: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_place(world.id, entity, encodeWireOpt(desc))),
    face: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_face(world.id, entity, encodeWireOpt(desc))),
    walkTo: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_walk_to(world.id, entity, encodeWireOpt(desc))),
    jump: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_jump(world.id, entity, encodeWireOpt(desc))),
    clear: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_motion_clear(world.id, entity)),
    lookAt: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_look_at(world.id, entity, encodeWireOpt(desc))),
    react: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_motion_react(world.id, entity, encodeWireOpt(desc))),
    status: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_motion_status(world.id, entity)),
    capabilities: (world: { readonly id: number }): unknown => decodeWire(abi().og_motion_capabilities(world.id)),
    setBackend: (world: { readonly id: number }, backend: string): unknown => decodeWire(abi().og_motion_set_backend(world.id, backend)),
    presentation: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_motion_presentation(world.id, entity)),
    poses: (): unknown => decodeWire(abi().og_motion_poses()),
  }),
  destruction: Object.freeze({
    damage: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_destruction_damage(world.id, entity, encodeWireOpt(desc))),
    explode: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_destruction_explode(world.id, encodeWireOpt(desc))),
    fracture: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_destruction_fracture(world.id, entity)),
    info: (world: { readonly id: number }, entity: number): unknown => decodeWire(abi().og_destruction_info(world.id, entity)),
    material: (world: { readonly id: number }, kind: number): unknown => decodeWire(abi().og_destruction_material(world.id, kind)),
    capabilities: (world: { readonly id: number }): unknown => decodeWire(abi().og_destruction_capabilities(world.id)),
    carve2d: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_destruction_carve2d(world.id, entity, encodeWireOpt(desc))),
    fill2d: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_destruction_fill2d(world.id, entity, encodeWireOpt(desc))),
    explode2d: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_destruction_explode2d(world.id, encodeWireOpt(desc))),
    fracture2d: (world: { readonly id: number }, entity: number, desc?: unknown): unknown => decodeWire(abi().og_destruction_fracture2d(world.id, entity, encodeWireOpt(desc))),
    cell2d: (world: { readonly id: number }, entity: number, point: unknown): unknown => decodeWire(abi().og_destruction_cell2d(world.id, entity, encodeWire(point))),
  }),
  vfx: Object.freeze({
    spawn: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_vfx_spawn(world.id, encodeWireOpt(desc))),
    info: (world: { readonly id: number }, asset: number): unknown => decodeWire(abi().og_vfx_info(world.id, asset)),
  }),
  sight: Object.freeze({
    visible: (world: { readonly id: number }, team: number, point: unknown): unknown => decodeWire(abi().og_sight_visible(world.id, team, encodeWire(point))),
    explored: (world: { readonly id: number }, team: number, point: unknown): unknown => decodeWire(abi().og_sight_explored(world.id, team, encodeWire(point))),
    reveal: (world: { readonly id: number }, team: number, point: unknown, radius: number): unknown => decodeWire(abi().og_sight_reveal(world.id, team, encodeWire(point), radius)),
    forget: (world: { readonly id: number }, team: number): unknown => decodeWire(abi().og_sight_forget(world.id, team)),
  }),
  flow: Object.freeze({
    load: (world: { readonly id: number }, dialogue: string): unknown => decodeWire(abi().og_flow_load(world.id, dialogue)),
    start: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_flow_start(world.id, encodeWireOpt(desc))),
    current: (world: { readonly id: number }): unknown => decodeWire(abi().og_flow_current(world.id)),
    view: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_view(world.id, flow)),
    choose: (world: { readonly id: number }, flow: number, index: number): unknown => decodeWire(abi().og_flow_choose(world.id, flow, index)),
    advance: (world: { readonly id: number }, flow: number, outcome?: string): unknown => decodeWire(abi().og_flow_advance(world.id, flow, outcome)),
    play: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_play(world.id, flow)),
    pause: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_pause(world.id, flow)),
    setSpeed: (world: { readonly id: number }, flow: number, speed: number): unknown => decodeWire(abi().og_flow_set_speed(world.id, flow, speed)),
    setFit: (world: { readonly id: number }, flow: number, fit: string): unknown => decodeWire(abi().og_flow_set_fit(world.id, flow, fit)),
    seek: (world: { readonly id: number }, flow: number, time: number): unknown => decodeWire(abi().og_flow_seek(world.id, flow, time)),
    inspect: (world: { readonly id: number }, flow: number, hotspot: string): unknown => decodeWire(abi().og_flow_inspect(world.id, flow, hotspot)),
    gesture: (world: { readonly id: number }, flow: number, desc?: unknown): unknown => decodeWire(abi().og_flow_gesture(world.id, flow, encodeWireOpt(desc))),
    setMusic: (world: { readonly id: number }, flow: number, desc?: unknown): unknown => decodeWire(abi().og_flow_set_music(world.id, flow, encodeWireOpt(desc))),
    history: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_history(world.id, flow)),
    checkpoint: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_checkpoint(world.id, flow)),
    jump: (world: { readonly id: number }, flow: number, desc?: unknown): unknown => decodeWire(abi().og_flow_jump(world.id, flow, encodeWireOpt(desc))),
    skip: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_skip(world.id, flow)),
    chart: (world: { readonly id: number }, dialogue: string): unknown => decodeWire(abi().og_flow_chart(world.id, dialogue)),
    stop: (world: { readonly id: number }, flow: number): unknown => decodeWire(abi().og_flow_stop(world.id, flow)),
  }),
  scene: Object.freeze({
    preload: (world: { readonly id: number }, scene: string): unknown => decodeWire(abi().og_scene_preload(world.id, scene)),
    progress: (world: { readonly id: number }, scene: string): unknown => decodeWire(abi().og_scene_progress(world.id, scene)),
    release: (world: { readonly id: number }, scene: string): unknown => decodeWire(abi().og_scene_release(world.id, scene)),
    change: (world: { readonly id: number }, scene: string): unknown => decodeWire(abi().og_scene_change(world.id, scene)),
    current: (world: { readonly id: number }): unknown => decodeWire(abi().og_scene_current(world.id)),
  }),
  loading: Object.freeze({
    stage: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_loading_stage(world.id, encodeWireOpt(desc))),
    done: (world: { readonly id: number }): unknown => decodeWire(abi().og_loading_done(world.id)),
    idle: (world: { readonly id: number }): boolean => abi().og_loading_idle(world.id),
    status: (world: { readonly id: number }): unknown => decodeWire(abi().og_loading_status(world.id)),
  }),
  play: Object.freeze({
    candidates: (world: { readonly id: number }, desc?: unknown): unknown => decodeWire(abi().og_play_candidates(world.id, encodeWireOpt(desc))),
  }),
  table: Object.freeze({
    load: (world: { readonly id: number }, path: string, schema: { readonly name: string }): unknown => decodeWire(abi().og_table_load(world.id, path, schema.name)),
    replace: (world: { readonly id: number }, path: string, data: unknown, schema: { readonly name: string }): unknown => decodeWire(abi().og_table_replace(world.id, path, encodeWire(data ?? null), schema.name)),
    row: (world: { readonly id: number }, table: string, id: string): unknown => decodeWire(abi().og_table_row(world.id, table, id)),
    rows: (world: { readonly id: number }, table: string): unknown => decodeWire(abi().og_table_rows(world.id, table)),
    get: (world: { readonly id: number }, row: number, schema: { readonly name: string }): unknown => decodeWire(abi().og_table_get(world.id, row, schema.name)),
    name: (world: { readonly id: number }, row: number): unknown => decodeWire(abi().og_table_name(world.id, row)),
    missing: (world: { readonly id: number }): unknown => decodeWire(abi().og_table_missing(world.id)),
  }),
});

/** The members the IDL marks `custom`, by module or owner: src/runtime/custom.ts implements each. */
export interface Custom {
  readonly EngineProbe: {
    snapshot(self: EngineProbe): unknown;
    restore(self: EngineProbe, id: string): unknown;
  };
  readonly Rng: {
    next(world: number): unknown;
    range(world: number, low: number, high: number): unknown;
    integer(world: number, low: number, high: number): unknown;
    chance(world: number, p: number): unknown;
    weighted(world: number, weights: unknown): unknown;
    permutation(world: number, n: number): unknown;
    fork(world: number, label: string): unknown;
    reset(world: number): unknown;
  };
  readonly RuntimeProbe: {
    advance(self: RuntimeProbe, steps: number): unknown;
    run(self: RuntimeProbe, program: unknown): unknown;
  };
  readonly SaveEdit: {
    has(self: SaveEdit, name: string): unknown;
    transform(self: SaveEdit, name: string, map: Function, desc?: unknown): unknown;
    split(self: SaveEdit, name: string, map: Function): unknown;
  };
  readonly TweenTimeline: {
    add(self: TweenTimeline, child: unknown, position?: unknown): unknown;
  };
  readonly World: {
    spawn(self: World, desc?: unknown): unknown;
    despawn(self: World, entity: number): unknown;
    insert(self: World, entity: number, component: { readonly name: string }, value?: unknown): unknown;
    remove(self: World, entity: number, component: { readonly name: string }): unknown;
    get(self: World, entity: number, component: { readonly name: string }): unknown;
    set(self: World, entity: number, component: { readonly name: string }, value: unknown): unknown;
    resource(self: World, resource: { readonly name: string }): unknown;
    removed(self: World, component: { readonly name: string }): unknown;
    spatial(self: World, desc?: unknown): unknown;
    query(self: World, desc?: unknown): unknown;
    events(self: World, event: { readonly name: string }): unknown;
    emit(self: World, event: { readonly name: string }, payload: unknown): unknown;
    instantiate(self: World, asset: number, desc?: unknown): unknown;
    snapshot(self: World, desc?: unknown): unknown;
    openSave(self: World, save: string): unknown;
    restore(self: World, save: string, desc?: unknown): unknown;
  };
  readonly audio: {
    outputLatency(world: { readonly id: number }): unknown;
  };
  readonly commands: {
    register(name: string, handler: Function, desc?: unknown): unknown;
  };
  readonly debug: {
    view(world: { readonly id: number }): unknown;
  };
  readonly game: {
    game(desc?: unknown): unknown;
  };
  readonly platform: {
    roomSend(world: { readonly id: number }, data: unknown, to?: number): unknown;
    roomMessage(world: { readonly id: number }, message: number): unknown;
  };
  readonly reflect: {
    defineComponent(name: string, fields: unknown): unknown;
    defineResource(name: string, fields: unknown): unknown;
    defineEvent(name: string, fields: unknown): unknown;
  };
  readonly render: {
    shapeGeometry(world: { readonly id: number }, desc?: unknown): unknown;
    extrudeGeometry(world: { readonly id: number }, desc?: unknown): unknown;
    sweepGeometry(world: { readonly id: number }, desc?: unknown): unknown;
  };
  readonly system: {
    defineHook(name: string, component: { readonly name: string }, desc: unknown, run: Function): unknown;
    defineSystem(name: string, desc: unknown, run: Function): unknown;
  };
}
