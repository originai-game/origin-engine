import { componentId, forgetComponents } from "./components.ts";
import { iteratedSystems, type SystemEntry, type Token } from "./declare.ts";
import { OgError } from "./error.ts";
import { COLUMNS, type ColumnArray, type ColumnSpec, abi } from "./host.ts";
import { type Result, refused } from "./result.ts";
import { rt } from "./state.ts";
import { decodeWire } from "./wire.ts";
import { readMqpPage } from "./positional-wire.ts";

// ── views ─────────────────────────────────────────────────────────────────


export interface Running {
  readonly system: SystemEntry;
  readonly tick: number;
}



/** The engine, its world and the tick game code is running in now: og.assert records into it. */
export function currentCall(): { readonly engine: number; readonly tick: number; readonly world: object } | null {
  return rt.calling;
}

/** A component token's field names and column kinds, worked out once. */
const layouts = new WeakMap<Token, { names: string[]; kinds: ColumnSpec[] }>();

function layoutOf(component: Token): { names: string[]; kinds: ColumnSpec[] } {
  let l = layouts.get(component);
  if (!l) {
    const names = Object.keys(component.fields ?? {});
    const kinds = names.map((n) => {
      const field = component.fields![n]!;
      const kind = COLUMNS.get(field.kind);
      if (!kind) throw new Error(`'${component.name}.${n}' is not a column field`);
      // A str column's stride is the field's capacity: one byte lane per byte.
      if (kind.capacity) return { ...kind, stride: field.capacity ?? 0 };
      // A list's is its element's, once for the count and once per element.
      return field.list === undefined ? kind : { ...kind, stride: kind.stride * (field.list + 1) };
    });
    layouts.set(component, (l = { names, kinds }));
  }
  return l;
}

/**
 * The view object of a component's arrays. Hosts hand out the same arrays
 * while a column stays put, so the same object is handed back with them:
 * a system's views cost no allocation from one tick to the next. The object
 * is plain data; the ArchetypeView is what refuses stale use.
 *
 * A column that moved leaves its old arrays detached, of length 0. Kept here
 * they would grow old, and only a full collection, the longest pause there
 * is, could free them: each new view drops them.
 */
const views = new WeakMap<Token, Array<{ arrays: ColumnArray[]; view: Record<string, ColumnArray> }>>();

function viewOf(component: Token, names: string[], arrays: ColumnArray[]): Record<string, ColumnArray> {
  let list = views.get(component);
  if (!list) views.set(component, (list = []));
  for (const entry of list) {
    if (entry.arrays.length === arrays.length && entry.arrays.every((a, i) => a === arrays[i])) return entry.view;
  }
  const view: Record<string, ColumnArray> = {};
  for (let i = 0; i < names.length; i++) view[names[i]!] = arrays[i]!;
  for (let i = list.length; i-- > 0; ) if (list[i]!.arrays.some((a) => a.length === 0)) list.splice(i, 1);
  if (list.length >= 64) list.shift();
  list.push({ arrays, view });
  return view;
}

/** The entity list as a column: a u32 pair a row, index then generation. */
const ENTITY_COLUMN: readonly ColumnSpec[] = [{ name: "entity", array: "Uint32Array", stride: 2 }];

class ArchetypeViewImpl {
  /** The view's handle. */
  readonly #view: number;
  readonly #tick: number;
  /** The archetype's components, as their numbers in its engine (componentId). */
  readonly #types: readonly number[];
  readonly #engine: number;
  readonly #epoch: number;
  readonly #system: SystemEntry | null;
  #entities: Uint32Array | null = null;
  #columns: Map<string, object> | null = null;

  constructor(view: number, count: number, tick: number, types: readonly number[], engine: number, system: SystemEntry | null) {
    this.count = count;
    this.#view = view;
    this.#tick = tick;
    this.#types = types;
    this.#engine = engine;
    this.#epoch = rt.epoch;
    this.#system = system;
  }

  #check(): void {
    if (this.#epoch !== rt.epoch) {
      const owner = this.#system ? `system '${this.#system.name}'` : "a call outside systems";
      throw new OgError({
        code: "DEAD_HANDLE",
        message: `stale ArchetypeView: it belonged to tick ${this.#tick}, ${owner}; views last for the system call they were handed to (outside systems, until the next structural change), so take them again from q.archetypes()`,
        hint: "Take a fresh view from q.archetypes() inside the current tick.",
        ...(this.#system ? { system: this.#system.name } : {}),
      });
    }
  }

  /** The entity count: plain data (a hot loop's bound), so reading it never throws. */
  readonly count: number;

  get tick(): number {
    this.#check();
    return this.#tick;
  }

  /**
   * The archetype's own entity list in place, as a column is handed out
   * (`og_engine_view_entities`): made again when a grown wasm memory
   * detached it.
   */
  get entities(): Uint32Array {
    this.#check();
    const host = rt.host!;
    if (this.#entities && !(host.fresh && !host.fresh(this.#entities))) return this.#entities;
    const arrays = host.columns(abi().og_engine_view_entities(this.#view), ENTITY_COLUMN, this.count);
    if (!arrays || arrays.length !== 1) throw new Error(`the ${host.name} host refused the entities of a view (tick ${this.#tick})`);
    return (this.#entities = arrays[0] as Uint32Array);
  }

  #rows: Uint32Array | null = null;

  /** The rows the query's change filters pass (every row without filters). */
  get rows(): Uint32Array {
    this.#check();
    return (this.#rows ??= decodeWire<Uint32Array>(abi().og_archetype_view_get_rows(this.#view)));
  }

  /** The entity handle at `index`, indexed directly from the cached `entities` column. */
  entity(index: number): number {
    const e = this.entities;
    return e[index * 2]! + e[index * 2 + 1]! * 4294967296;
  }

  /** Bounds-checked entity handle at `index`; throws `OgError("OUT_OF_BOUNDS")` when out of bounds. */
  entityAt(index: number): number {
    this.#check();
    if (!Number.isInteger(index) || index < 0 || index >= this.count) {
      throw new OgError({
        code: "OUT_OF_BOUNDS",
        message: `ArchetypeView.entityAt(${index}) out of bounds for archetype of count ${this.count}`,
        hint: `Index must be an integer in [0, ${this.count - 1}].`,
      });
    }
    return this.entity(index);
  }

  /** Row-safe iteration over passing rows (`rows`), invoking `run(row, entity)` without allocations. */
  forEachRow(run: (row: number, entity: number) => void): void {
    this.#check();
    const rows = this.rows;
    const entities = this.entities;
    for (let i = 0; i < rows.length; i++) {
      const row = rows[i]!;
      const entity = entities[row * 2]! + entities[row * 2 + 1]! * 4294967296;
      run(row, entity);
    }
  }

  /** Explicitly drop all column borrows held by this view so subsequent `world.get`/`set` calls succeed. */
  release(): void {
    this.#check();
    this.#columns = null;
    this.#entities = null;
    abi().og_engine_view_release(this.#view);
  }

  handle(component: Token, field: string, index: number): number {
    const { names, kinds } = layoutOf(component);
    const kind = kinds[names.indexOf(field)];
    if (!kind || kind.array !== "Uint32Array" || kind.stride !== 2) {
      throw new Error(`'${component.name}.${field}' holds no single handle: ArchetypeView.handle reads an Entity, a TableRow or an asset field`);
    }
    // Two u32 words a row, low first, as entity(i) reads its pair.
    const w = (this.column(component) as Record<string, Uint32Array>)[field]!;
    return w[index * 2]! + w[index * 2 + 1]! * 4294967296;
  }

  has(component: Token): boolean {
    this.#check();
    return this.#types.includes(componentId(this.#engine, component.name));
  }

  column(component: Token): object {
    this.#check();
    const cached = this.#columns?.get(component.name) as Record<string, ColumnArray> | undefined;
    // A grown wasm memory detached the arrays: make them again.
    if (cached && !(rt.host!.fresh && Object.values(cached).some((a) => !rt.host!.fresh!(a)))) return cached;
    const id = this.#columnsOf(component);
    if (typeof id === "string") {
      throw new OgError({
        code: "ACCESS_DENIED",
        message: id,
        component: component.name,
        ...(this.#system ? { system: this.#system.name } : {}),
      });
    }
    const { names, kinds } = layoutOf(component);
    const b = rt.host!;
    const arrays = b.columns(abi().og_engine_view_column(this.#view, id), kinds, this.count);
    if (!arrays || arrays.length !== names.length) {
      throw new Error(`the ${b.name} host refused the columns of '${component.name}' (tick ${this.#tick})`);
    }
    const view = viewOf(component, names, arrays);
    (this.#columns ??= new Map()).set(component.name, view);
    return view;
  }

  /** A component's number in its engine, or why its columns are not this view's to hand out. */
  #columnsOf(component: Token): number | string {
    const s = this.#system;
    if (s && !s.reads.has(component.name) && !s.writes.has(component.name)) {
      return `system '${s.name}' did not declare '${component.name}' in its reads or writes; declare it to get its columns`;
    }
    const id = componentId(this.#engine, component.name);
    if (!this.#types.includes(id)) return `this archetype has no '${component.name}'; check a.has(${component.name}) first`;
    return id;
  }

  addScaled(target: Token, targetField: string, source: Token, sourceField: string, scale: number): Result<void> {
    this.#check();
    const field = (component: Token, name: string): { id: number; index: number; stride: number } | string => {
      const id = this.#columnsOf(component);
      if (typeof id === "string") return id;
      const { names, kinds } = layoutOf(component);
      const index = names.indexOf(name);
      if (index < 0) return `'${component.name}' has no field '${name}'`;
      const kind = kinds[index]!;
      if (kind.array !== "Float32Array" || kind.list) return `'${component.name}.${name}' is not an f32 field or vector`;
      return { id, index, stride: kind.stride };
    };
    const t = field(target, targetField);
    if (typeof t === "string") return refused(t);
    const s = field(source, sourceField);
    if (typeof s === "string") return refused(s);
    if (t.stride !== s.stride) return refused(`'${target.name}.${targetField}' and '${source.name}.${sourceField}' are of different widths (${t.stride} and ${s.stride})`);
    if (this.#system && !this.#system.writes.has(target.name)) {
      return refused(`system '${this.#system.name}' did not declare '${target.name}' in its writes`);
    }
    const answer = decodeWire<Result<void>>(abi().og_engine_view_add_scaled(this.#view, t.id, t.index, s.id, s.index, scale));
    // A host that copies views refreshes the target's copy when it is asked for again.
    if (answer.ok) this.#columns?.delete(target.name);
    return answer;
  }
}

export class QueryImpl {
  readonly #handle: number;
  readonly #system: SystemEntry | null;
  readonly #engine: number;
  /** `sharedStamp` while the shared buffer holds this query's archetypes as its system call wrote them; -1 for a world query. */
  readonly #described: number;
  #cached: ArchetypeViewImpl[] | null = null;
  #cachedEpoch = -1;

  constructor(handle: number, system: SystemEntry | null, engine: number, described: number) {
    this.#handle = handle;
    this.#system = system;
    this.#engine = engine;
    this.#described = described;
  }

  /**
   * The archetypes as the engine describes them in the shared buffer
   * (`og_engine_query_archetypes`): a system's are there when it is called,
   * so reading them crosses to the engine only when something wrote the
   * buffer since, or when they did not all fit.
   */
  archetypes(): readonly ArchetypeViewImpl[] {
    if (this.#cached && this.#cachedEpoch === rt.epoch) return this.#cached;
    if (this.#system) iteratedSystems.add(this.#system.name);
    const list: ArchetypeViewImpl[] = [];
    if (this.#described !== rt.sharedStamp) {
      rt.sharedStamp++;
      abi().og_engine_query_archetypes(this.#handle, 0);
    }
    for (;;) {
      // Shared memory holds a fixed binary MQP2 page at SCRATCH_OFFSET (zero TextDecoder).
      const page = readMqpPage();
      const { total, tick, epoch, archetypes } = page;
      if (epoch !== rt.componentIdsEpoch) {
        // Layouts were declared again (a new engine, a reload): the numbers may have moved.
        forgetComponents();
        rt.componentIdsEpoch = epoch;
      }
      for (const { view, count, types } of archetypes) {
        list.push(new ArchetypeViewImpl(view, count, tick, types, this.#engine, this.#system));
      }
      if (archetypes.length === 0 || list.length >= total) break;
      // The rest did not fit: asked for from where this stopped.
      rt.sharedStamp++;
      abi().og_engine_query_archetypes(this.#handle, list.length);
    }
    this.#cached = list;
    this.#cachedEpoch = rt.epoch;
    return list;
  }

  count(): number {
    return abi().og_query_count(this.#handle);
  }
}

// ── declared access ───────────────────────────────────────────────────────


/** Whether the bound host is a publish build, once an engine was made (null before). */
export function isPublishBuild(): boolean | null {
  return rt.publishBuild;
}

export function learnBuild(engine: number): void {
  rt.publishBuild ??= (decodeWire<{ build?: string } | null>(abi().og_engine_probe_hello(engine))?.build ?? "dev") === "publish";
}

/**
 * Inside a system, a resource or event it did not declare (`read`: among its
 * reads or writes; `write`: among its writes). Outside a publish build that
 * throws with the system's name and the record, failing the tick; a publish
 * build lets the engine refuse it, which logs it once per system.
 */
export function checkAccess(access: "read" | "write", name: string): boolean {
  if (access === "write" && rt.uiRegistrationErrors) {
    rt.uiRegistrationErrors.push(`GameDesc.ui cannot write '${name}'; gameplay setup belongs in start`);
    return false;
  }
  const r = rt.running;
  if (!r) return true;
  const s = r.system;
  if (access === "write" ? s.writes.has(name) : s.reads.has(name) || s.writes.has(name)) return true;
  if (rt.publishBuild === true) return false;
  const list = access === "write" ? "writes" : "reads or writes";
  throw new OgError({
    code: "ACCESS_DENIED",
    message: `system '${s.name}' did not declare '${name}' among its ${list} (${access} refused): add it to the system's ${list}`,
    component: name,
    system: s.name,
    hint: `Add ${name} to the system's ${list} or access declaration.`,
  });
}

/**
 * A call of an og function that lists reads or writes (the IDL's `reads` and
 * `writes`, CALL_ACCESS) from a system that lacks some of them. The whole
 * lists are asked for at the call, whichever of them this call would touch,
 * so a missing declaration fails the first call and not the first hit a
 * guard happens to block, and never answers as if the record were absent. A
 * publish build leaves it to the engine, which refuses the access itself.
 */
export function checkCallAccess(call: string, reads: readonly string[], writes: readonly string[]): void {
  const s = rt.running?.system;
  if (!s || rt.publishBuild === true) return;
  for (const [list, names, missing] of [
    ["reads", reads, reads.filter((name) => !s.reads.has(name) && !s.writes.has(name))],
    ["writes", writes, writes.filter((name) => !s.writes.has(name))],
  ] as const) {
    if (missing.length === 0) continue;
    throw new OgError({
      code: "ACCESS_DENIED",
      message: `system '${s.name}' calls ${call} without ${missing.join(", ")} among its ${list}: a system that calls it lists ${names.join(", ")}`,
      component: missing[0]!,
      system: s.name,
      hint: `Add ${missing.join(", ")} to the system's ${list}.`,
    });
  }
}
