import type * as Api from "@origingame/engine";
import { type Custom, SaveEdit, SpatialIndex, World } from "../generated/calls.ts";
import { spawnSite } from "../spawn-site.ts";
import { UiReactor } from "../ui/reactive.ts";
import { componentRecord, decodeComponent, encodeComponent, forgetComponents } from "./components.ts";
import { BUILTINS, type Token, engineGames, engineRoots, gameMigrations } from "./declare.ts";
import { message } from "./engine.ts";
import { abi } from "./host.ts";
import { plain } from "./record-bytes.ts";
import { jsonResource, recordHandle, recordOf, refresh } from "./resources.ts";
import { OgError, classifyRefusal, type Result } from "./result.ts";
import { rt } from "./state.ts";
import { QueryImpl, checkAccess } from "./views.ts";
import { decodeWire, encodeWire, encodeWireOpt } from "./wire.ts";

// Only successful creations in an explicit run scope are owned. Handles alone
// cannot identify their session or distinguish a loaded asset from a made one.
type Owner = { readonly id: number };
type Destroy = (world: Owner, handle: number) => unknown;
const collecting = new WeakSet<Owner>();
const owned = new WeakMap<Owner, { destroy: Destroy; handle: number }[]>();

export function runAssets(world: World, setup: (world: World) => void): void {
  if (worlds.get(world.id) !== world) throw new Error("og.runAssets needs a live world");
  if (collecting.has(world)) return setup(world);
  collecting.add(world);
  try {
    setup(world);
  } finally {
    collecting.delete(world);
  }
}

export function runAsset(create: (world: Owner, desc?: unknown) => unknown, destroy: Destroy) {
  return {
    create(world: Owner, desc?: unknown) {
      const result = create(world, desc) as Result<number | { map: number }>;
      if (result.ok && collecting.has(world)) {
        let assets = owned.get(world);
        if (!assets) owned.set(world, assets = []);
        assets.push({ destroy, handle: typeof result.value === "number" ? result.value : result.value.map });
      }
      return result;
    },
    destroy(world: Owner, handle: number) {
      const result = destroy(world, handle) as Result<void>;
      const assets = owned.get(world);
      if (result.ok && assets) {
        const i = assets.findIndex(a => a.destroy === destroy && a.handle === handle);
        if (i >= 0) assets.splice(i, 1);
      }
      return result;
    },
  };
}

export function saveRecords(world: Api.World, text: string, name: string): Result<readonly Api.SaveRecord[]> {
  const edit = world.openSave(text);
  if (!edit.ok) return edit;
  try {
    return edit.value.records(name);
  } finally {
    edit.value.close();
  }
}

/** og.resetWorld (IDL `game`). Only between ticks: systems defer despawns. */
export function resetWorld(world: Api.World, resources: readonly Api.AnyResource[]): Result<void> {
  if (rt.running) return { ok: false, reason: "og.resetWorld runs between ticks, not in a system or hook" };
  const owner = world as unknown as World;
  if (worlds.get(owner.id) !== owner) return { ok: false, reason: "og.resetWorld needs a live world" };
  // Resolve live handles before removing anything, so an unknown resource leaves the world intact.
  const resets: { fields: Api.Fields; value: Record<string, unknown> }[] = [];
  for (const resource of resources) {
    if (resource.name.startsWith("og.") && resource !== BUILTINS.PlatformGrants) {
      return { ok: false, reason: `og.resetWorld takes game resources and og.PlatformGrants, not ${resource.name}` };
    }
    const result = world.resource(resource);
    if (!result.ok) return result;
    resets.push({ fields: resource.fields, value: result.value });
  }
  const rng = world.resource(BUILTINS.Rng as typeof Api.og.Rng);
  if (!rng.ok) return rng;
  const wind = world.resource(BUILTINS.WindState as typeof Api.og.WindState);
  if (!wind.ok) return wind;
  const query = world.query();
  if (!query.ok) return query;
  // The first despawn invalidates every query view and may also remove descendants.
  const entities = [];
  for (const a of query.value.archetypes()) for (let i = 0; i < a.count; i++) entities.push(a.entity(i));
  for (const entity of entities) {
    if (!world.alive(entity)) continue;
    const result = world.despawn(entity);
    if (!result.ok) return result;
  }
  for (const { fields, value } of resets) for (const [name, spec] of Object.entries(fields)) value[name] = spec.default;
  rng.value.reset();
  // Unwritten in a world no wind has blown in: a write would register it.
  if (wind.value.x !== 0) wind.value.x = 0;
  if (wind.value.z !== 0) wind.value.z = 0;
  // Checkpoints may name the assets we are about to destroy. Release in
  // reverse creation order, retaining anything not yet freed for a retry.
  checkpoints.delete(owner);
  const assets = owned.get(owner);
  while (assets?.length) {
    const { destroy, handle } = assets[assets.length - 1]!;
    const result = destroy(owner, handle) as Result<void>;
    if (!result.ok) return result;
    assets.pop();
  }
  return { ok: true, value: undefined };
}

// ── the world: its `custom` members over the generated class ──────────────

/** A structural change outside systems: every view handed out so far goes stale. */
function structural<T>(answer: T): T {
  if (!rt.running) rt.epoch++;
  return answer;
}

declare const __OG_PUBLISH__: boolean | undefined;

/** The game's line that called `world` (spawn-site.ts), outside a publish build. */
function siteOf(world: World): string | null {
  return (typeof __OG_PUBLISH__ !== "undefined" && __OG_PUBLISH__) || rt.publishBuild === true ? null : spawnSite(engineRoots.get(world.id) ?? rt.creatingRoot);
}

/**
 * The engine's refusal of a component the running system did not declare:
 * outside a publish build it throws with the system and the component, as an
 * undeclared resource or event does (checkAccess), and fails the tick. No
 * caller then reads the refusal as an entity without the component. A
 * publish build answers the refusal.
 */
function declared<T>(component: { readonly name: string }, answer: Result<T>): Result<T> {
  const running = rt.running;
  if (answer.ok || !running || rt.publishBuild === true) return answer;
  const access = /did not declare (read|write) access/.exec(answer.reason)?.[1];
  if (!access) return answer;
  throw new OgError({
    code: "ACCESS_DENIED",
    // `reads` and `writes` are also what the system's query asks of every entity.
    message: `${answer.reason} (${access} refused): add it to the system's access.${access}, or to its ${access}s if every entity its query matches has it`,
    component: component.name,
    system: running.system.name,
    hint: `Add ${component.name} to the system's access.${access}; in its ${access}s, its query matches only entities that have ${component.name}.`,
  });
}

/** A borrow conflict's refusal with the game's line that made the call. */
function sited<T>(world: World, answer: Result<T>): Result<T> {
  if (answer.ok || classifyRefusal(answer.reason).code !== "VIEW_BORROW_CONFLICT") return answer;
  const site = siteOf(world);
  return site === null
    ? { ...answer, code: "VIEW_BORROW_CONFLICT" }
    : { ok: false, reason: `${answer.reason} (at ${site})`, code: "VIEW_BORROW_CONFLICT" };
}

// worldFor interns a World until engine disposal. Never key saves by a reusable numeric id.
const checkpoints = new WeakMap<World, Map<string, string>>();

/** World's `custom` members (IDL `world`): the shared-buffer fast paths, access checks, views going stale, save migrations. */
export const worldCustom: Custom["World"] = {
  spawn(world, desc) {
    // SpawnDesc.source: the game's line that called spawn, outside a publish build.
    if (desc == null || (typeof desc === "object" && !(desc as { source?: unknown }).source)) {
      const source = siteOf(world);
      if (source !== null) desc = { ...(desc as object | undefined), source };
    }
    return structural(decodeWire(abi().og_world_spawn(world.id, encodeWireOpt(desc))));
  },
  despawn: (world, entity) => structural(decodeWire(abi().og_world_despawn(world.id, entity))),
  insert: (world, entity, component, value) =>
    structural(declared(component, decodeWire<Result<void>>(abi().og_world_insert(world.id, entity, component.name, encodeWireOpt(value))))),
  remove: (world, entity, component) => structural(declared(component, decodeWire<Result<void>>(abi().og_world_remove(world.id, entity, component.name)))),
  get(world, entity, component) {
    const c = typeof entity === "number" ? componentRecord(world.id, component.name) : null;
    if (c) {
      const engine = abi();
      // The answer overwrites what a system's query found in the shared buffer.
      rt.sharedStamp++;
      const epoch = engine.og_engine_read_component(world.id, entity, c.id);
      if (epoch === c.epoch) {
        const value = decodeComponent(c);
        if (value !== undefined) return { ok: true, value };
      } else if (epoch !== 0) {
        forgetComponents();
      }
    }
    // Refused, or a value only the host codec reads: the engine says which, as it always has.
    return declared(component, sited(world, decodeWire(abi().og_world_get(world.id, entity, component.name))));
  },
  set(world, entity, component, value) {
    // GameDesc.ui's refusal of a write names og_world_set.
    const c = typeof entity === "number" && !rt.uiRegistrationErrors && plain(value) ? componentRecord(world.id, component.name) : null;
    if (c) {
      const engine = abi();
      rt.sharedStamp++;
      if (encodeComponent(c, value as Record<string, unknown>)) {
        const epoch = engine.og_engine_write_component(world.id, entity, c.id, c.epoch);
        if (epoch === c.epoch) return structural({ ok: true, value: undefined });
        if (epoch !== 0) forgetComponents();
      }
    }
    return structural(declared(component, sited<void>(world, decodeWire(abi().og_world_set(world.id, entity, component.name, encodeWire(value ?? {}))))));
  },
  resource(world, resource) {
    if (resource.name !== "og.Time") checkAccess("read", resource.name);
    // A resource with a byte layout: its handle, made once per world. The
    // read here is what refuses an unregistered or undeclared resource.
    const r = rt.host ? recordOf(world.id, resource.name) : null;
    if (r && (r.dirty || r.at === rt.engineCalls || refresh(r))) return { ok: true, value: recordHandle(world, r) };
    const answer = decodeWire<Result<Record<string, unknown>>>(abi().og_world_resource(world.id, resource.name));
    if (!answer.ok) return answer;
    return { ok: true, value: r ? recordHandle(world, r) : jsonResource(world, resource as Token, answer.value) };
  },
  snapshot(world, desc) {
    uiReactors.get(world.id)?.syncCheckpoint();
    const d = desc as { with?: readonly Token[]; resources?: readonly Token[] } | undefined;
    const wire = d && { with: d.with ?? [], resources: d.resources ?? [] };
    return decodeWire(abi().og_world_snapshot(world.id, encodeWireOpt(wire)));
  },
  saveCheckpoint(world, name, desc) {
    if (!name) return { ok: false, reason: "world.saveCheckpoint needs a non-empty name" };
    const save = world.snapshot(desc) as Result<string>;
    if (!save.ok) return save;
    let slots = checkpoints.get(world);
    if (!slots) checkpoints.set(world, slots = new Map());
    slots.set(name, save.value);
    return { ok: true, value: undefined };
  },
  restoreCheckpoint(world, name) {
    const save = checkpoints.get(world)?.get(name);
    if (save === undefined) return { ok: false, reason: `no checkpoint '${name}' in this session; call world.saveCheckpoint first` };
    return world.restore(save);
  },
  openSave(world, save) {
    const answer = decodeWire<Result<number>>(abi().og_world_open_save(world.id, save));
    if (!answer.ok) return answer;
    return { ok: true, value: new SaveEdit(answer.value) };
  },
  restore(world, save, desc) {
    const game = engineGames.get(world.id);
    const steps = (game && gameMigrations.get(game)) ?? [];
    if (steps.length > 0) {
      // The game's steps from the save's version on, in order (the host
      // refused a game whose steps reach past saveVersion or repeat one).
      const opened = worldCustom.openSave(world, save) as Result<SaveEdit>;
      if (!opened.ok) return opened;
      const edit = opened.value;
      try {
        for (const step of [...steps].sort((a, b) => a.from - b.from)) {
          if (step.from < edit.version) continue;
          let r: Result<void> | void;
          try {
            r = step.migrate(edit);
          } catch (e) {
            return { ok: false, reason: `the save migration from version ${step.from} threw: ${message(e)}` };
          }
          if (r && r.ok === false) return { ok: false, reason: `the save migration from version ${step.from} refused: ${r.reason}` };
        }
        const text = edit.text() as Result<string>;
        if (!text.ok) return text;
        save = text.value;
      } finally {
        edit.close();
      }
    }
    const restored = structural(decodeWire<Result<void>>(abi().og_world_restore(world.id, save, encodeWireOpt(desc))));
    // A restore applied at once: the stores' restored values reach their
    // subscribers before this call returns. One that waits for the tick's
    // start (asked inside a system or a command) reaches them as the tick
    // starts, before its systems run (DISPATCH_UI_CHECKPOINT_CAPTURE).
    if (restored.ok) uiReactors.get(world.id)?.pull();
    return restored;
  },
  removed(world, component) {
    checkAccess("read", component.name);
    return decodeWire(abi().og_world_removed(world.id, component.name));
  },
  spatial(world, desc) {
    const d = desc as { with?: readonly Token[]; without?: readonly Token[]; cell?: number } | undefined;
    const wire = d && { with: d.with ?? [], without: d.without ?? [], cell: d.cell ?? 0 };
    const answer = decodeWire<Result<number>>(abi().og_world_spatial(world.id, encodeWireOpt(wire)));
    if (!answer.ok) return answer;
    return { ok: true, value: new SpatialIndex(answer.value) };
  },
  query(world, desc) {
    const d = desc as { with?: readonly Token[]; without?: readonly Token[]; changed?: readonly Token[]; added?: readonly Token[]; removed?: readonly Token[] } | undefined;
    const answer = decodeWire<Result<number>>(abi().og_world_query(world.id, encodeWireOpt(d)));
    if (!answer.ok) return answer;
    return { ok: true, value: new QueryImpl(answer.value, null, world.id, -1) };
  },
  events(world, event) {
    checkAccess("read", event.name);
    return decodeWire(abi().og_world_events(world.id, event.name));
  },
  emit(world, event, payload) {
    checkAccess("write", event.name);
    return decodeWire(abi().og_world_emit(world.id, event.name, encodeWire(payload ?? {})));
  },
  instantiate: (world, asset, desc) => structural(decodeWire(abi().og_world_instantiate(world.id, asset, encodeWireOpt(desc)))),
};

type Records = readonly { entity: number | null; value: Record<string, unknown> }[];

/** SaveEdit's members the runtime implements over its others (IDL `host false`). */
export const saveEditCustom: Custom["SaveEdit"] = {
  has(edit, name) {
    const r = edit.types() as Result<readonly { name: string }[]>;
    return r.ok && r.value.some((t) => t.name === name);
  },
  transform(edit, name, map, desc) {
    const old = edit.records(name) as Result<Records>;
    if (!old.ok) return old;
    const f = map as (value: Record<string, unknown>, entity: number | null) => unknown;
    let records;
    try {
      records = old.value.map((r) => ({ entity: r.entity, value: f(r.value, r.entity) ?? {} }));
    } catch (e) {
      return { ok: false, reason: `SaveEdit.transform of ${name}: ${message(e)}` };
    }
    return edit.setRecords(name, { into: (desc as { into?: string } | undefined)?.into ?? "", records });
  },
  split(edit, name, map) {
    const old = edit.records(name) as Result<Records>;
    if (!old.ok) return old;
    const f = map as (value: Record<string, unknown>, entity: number | null) => Record<string, unknown> | null;
    const parts = new Map<string, { entity: number | null; value: unknown }[]>();
    try {
      for (const r of old.value) {
        for (const [type, value] of Object.entries(f(r.value, r.entity) ?? {})) {
          if (value === null || value === undefined) continue;
          let list = parts.get(type);
          if (!list) parts.set(type, (list = []));
          list.push({ entity: r.entity, value });
        }
      }
    } catch (e) {
      return { ok: false, reason: `SaveEdit.split of ${name}: ${message(e)}` };
    }
    // The old type goes, written as the first new one; the others are
    // added. An edit refused part way leaves the earlier ones in the open
    // save, which the restore then never takes.
    const names = [...parts.keys()];
    if (names.length === 0) return edit.dropType(name);
    const [first, ...rest] = names;
    for (const type of rest) {
      if (saveEditCustom.has(edit, type)) return { ok: false, reason: `SaveEdit.split of ${name}: the save already holds ${type}` };
    }
    const r = edit.setRecords(name, { into: first, records: parts.get(first!)! }) as Result<void>;
    if (!r.ok) return r;
    // A type the save does not hold: setRecords adds it.
    for (const type of rest) {
      const added = edit.setRecords(type, { records: parts.get(type)! }) as Result<void>;
      if (!added.ok) return added;
    }
    return { ok: true, value: undefined };
  },
};

export const worlds = new Map<number, World>();
export const uiReactors = new Map<number, UiReactor>();

export function uiReactor(world: { readonly id: number }): UiReactor {
  let reactor = uiReactors.get(world.id);
  if (!reactor) {
    reactor = new UiReactor(bytes => abi().og_engine_ui_patch(world.id, bytes));
    uiReactors.set(world.id, reactor);
  }
  // Its flushes exchange nothing while it has no scope, so the checkpoint a
  // restore left with the host is taken as the game reaches for its stores.
  if (reactor.empty) reactor.pull();
  return reactor;
}

export function worldFor(id: number): World {
  let w = worlds.get(id);
  if (!w) worlds.set(id, (w = new World(id)));
  return w;
}

export const rates = new Map<number, number>();

/** An engine's tick rate, og.Time's `rate` (GameDesc.tick, else project.ts's, else 60), read once: the one source every time here counts from. */
export function rateOf(engine: number): number {
  let rate = rates.get(engine);
  if (rate === undefined) {
    const time = decodeWire<Result<{ rate: number }>>(abi().og_world_resource(engine, "og.Time"));
    if (!time.ok) throw new Error(`engine ${engine} has no clock: ${time.reason}`);
    rates.set(engine, (rate = time.value.rate));
  }
  return rate;
}
