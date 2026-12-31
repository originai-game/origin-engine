// Every member the IDL declares in types/index.d.ts exists on the runtime
// object a game reaches it through; and every member a game can reach at
// runtime is declared in types/index.d.ts (or listed in UNDECLARED with why).
import { beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { COLUMNS, COMPONENTS, EVENTS, RESOURCES } from "../src/generated/bindings.ts";
import * as generatedConsts from "../src/generated/consts.ts";
import * as engineExports from "../src/index.ts";
import { og, defineComponent, defineSystem, f32 } from "../src/index.ts";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";
import { defineComponent as schemaComponent } from "../src/schema.ts";

const PKG_ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const DTS = readFileSync(join(PKG_ROOT, "types", "index.d.ts"), "utf8");

// A schema token is the runtime token, not a separate declaration or adapter.
const Marker = schemaComponent("SurfaceMarker", { value: f32() });
// One field of every column kind, each made by its exported factory: the engine takes them all.
const factories = engineExports as unknown as Record<string, (...a: unknown[]) => unknown>;
const Every = defineComponent(
  "SurfaceEvery",
  Object.fromEntries(
    COLUMNS
      .filter((c) => typeof factories[c.name] === "function")
      .map((c) => [
        `f${c.name}`,
        c.name === "str" ? factories[c.name]!(8) : c.name === "list" ? factories[c.name]!(factories.u32!(), 4) : factories[c.name]!(),
      ]),
  ) as never,
);
// A list of handles of one of the kinds rumpus-isle #2 lacked, and one beside it.
const Fonts = defineComponent("SurfaceFonts", { fonts: engineExports.list(engineExports.Font(), 2) });
const Noop = defineSystem("SurfaceNoop", { reads: [Marker] }, () => {});

test("an uninitialised import identifies the system and declaration that needs it", () => {
  expect(() => defineSystem("Camera", { reads: [Marker, undefined as never] }, () => {})).toThrow(/Camera.*reads\[1\].*circular/);
  expect(() => defineSystem("Lens", { access: { resources: [undefined as never] } }, () => {})).toThrow(/Lens.*access.resources\[0\]/);
});
const game = og.game({ systems: [Noop] }) as unknown as GameToken;

let engine: Engine;

beforeAll(() => {
  loadNativeHost();
  const created = createEngine(game);
  if (!created.ok) throw new Error(created.reason);
  engine = created.value;
  const e = engine.world.spawn({ name: "marked" });
  if (!e.ok) throw new Error(e.reason);
  engine.world.insert(e.value, Marker as never);
  const every = engine.world.insert(e.value, Every as never);
  if (!every.ok) throw new Error(`a field of every column kind: ${every.reason}`);
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/**
 * The runtime object that carries each declared interface's members, as a game
 * reaches it.
 */
function owners(): Record<string, object> {
  const world = engine.world;
  const query = must(world.query({ with: [Marker] }));
  const view = query.archetypes()[0];
  if (!view) throw new Error("the query found no archetype");
  const rng = must(world.resource(og.Rng));
  return {
    World: world,
    Query: query,
    ArchetypeView: view,
    System: Noop,
    Game: game,
    Rng: rng,
    RngStream: rng.fork("surface"),
    TweenTimeline: og.tween.timeline(world),
    Input: must(world.resource(og.Input)),
    Pointers: must(world.resource(og.Pointers)),
    Gamepad: must(world.resource(og.Gamepad)),
    Camera: must(world.resource(og.Camera)),
    RuntimeProbe: engine.probe,
    EngineProbe: engine.probe,
    Path2: new og.Path2(),
    Shape: new og.Shape(),
    SaveEdit: must(world.openSave(must(world.snapshot()))),
    SpatialIndex: must(world.spatial()),
    Hook: engineExports.defineHook("SurfaceHook", Marker, {}, () => {}),
  };
}

interface ParsedDts {
  readonly exports: Set<string>;
  readonly ogMembers: Set<string>;
  readonly namespaces: Map<string, Set<string>>;
  readonly interfaces: Map<string, { extends?: string; members: Map<string, "fn" | "prop"> }>;
  readonly handles: Set<string>;
}

/** Parse declared exports, `og` namespaces, interfaces, and handle types directly from `types/index.d.ts`. */
function parseDts(src: string): ParsedDts {
  const exports = new Set<string>(["og"]);
  const ogMembers = new Set<string>();
  const namespaces = new Map<string, Set<string>>();
  const interfaces = new Map<string, { extends?: string; members: Map<string, "fn" | "prop"> }>();
  const handles = new Set<string>();

  // Without the comments: a doc's example declares names of its own.
  const lines = src.replace(/\/\*[\s\S]*?\*\//g, "").split("\n");
  let mode: "top" | "iface" | "og" | "og-ns" = "top";
  let curIface = "";
  let curNs = "";
  let braceDepth = 0;

  for (const raw of lines) {
    const line = raw.trim();
    if (!line || line.startsWith("//")) continue;

    if (mode === "top") {
      let m: RegExpExecArray | null;
      if ((m = /^export type (\w+)\s*=\s*number\s*&\s*\{\s*readonly \[handleType\]:\s*"(\w+)"/.exec(line))) {
        handles.add(m[1]!);
        continue;
      }
      if ((m = /^export declare (?:function|const|class)\s+(\w+)/.exec(line))) {
        exports.add(m[1]!);
        continue;
      }
      if (/^export declare namespace og\s*\{/.test(line)) {
        mode = "og";
        braceDepth = 1;
        continue;
      }
      if ((m = /^export interface (\w+)(?:<[^>]*>)?(?:\s+extends\s+(\w+))?\s*\{/.exec(line))) {
        curIface = m[1]!;
        interfaces.set(curIface, { extends: m[2], members: new Map() });
        mode = "iface";
        braceDepth = 1;
        if (line.endsWith("}")) {
          mode = "top";
          braceDepth = 0;
        }
        continue;
      }
      continue;
    }

    if (mode === "iface") {
      if (braceDepth === 1) {
        let m: RegExpExecArray | null;
        if ((m = /^(?:readonly\s+)?(\w+)\s*(?:<.*>)?\s*\(/.exec(line))) {
          interfaces.get(curIface)!.members.set(m[1]!, "fn");
        } else if ((m = /^(?:readonly\s+)?(\w+)\??\s*:/.exec(line))) {
          interfaces.get(curIface)!.members.set(m[1]!, "prop");
        }
      }
      for (const ch of line) {
        if (ch === "{") braceDepth++;
        else if (ch === "}") braceDepth--;
      }
      if (braceDepth <= 0) mode = "top";
      continue;
    }

    if (mode === "og") {
      if (braceDepth === 1) {
        let m: RegExpExecArray | null;
        if ((m = /^namespace (\w+)\s*\{/.exec(line))) {
          curNs = m[1]!;
          ogMembers.add(curNs);
          if (!namespaces.has(curNs)) namespaces.set(curNs, new Set());
          mode = "og-ns";
          braceDepth = 2;
          continue;
        }
        if ((m = /^(?:function|const|class)\s+(\w+)/.exec(line))) {
          ogMembers.add(m[1]!);
        }
      }
      for (const ch of line) {
        if (ch === "{") braceDepth++;
        else if (ch === "}") braceDepth--;
      }
      if (braceDepth <= 0) mode = "top";
      continue;
    }

    if (mode === "og-ns") {
      if (braceDepth === 2) {
        let m: RegExpExecArray | null;
        if ((m = /^(?:function|const|class)\s+(\w+)/.exec(line))) {
          namespaces.get(curNs)!.add(m[1]!);
        }
      }
      for (const ch of line) {
        if (ch === "{") braceDepth++;
        else if (ch === "}") braceDepth--;
      }
      if (braceDepth <= 1) mode = "og";
    }
  }

  return { exports, ogMembers, namespaces, interfaces, handles };
}

const parsed = parseDts(DTS);

function interfaceMembers(name: string): Map<string, "fn" | "prop"> {
  const out = new Map<string, "fn" | "prop">();
  let cur: string | undefined = name;
  while (cur) {
    const info = parsed.interfaces.get(cur);
    if (!info) break;
    for (const [k, v] of info.members) if (!out.has(k)) out.set(k, v);
    cur = info.extends;
  }
  return out;
}

test("every function, method and property declared in index.d.ts exists on the runtime", () => {
  const byType = owners();
  const missing: string[] = [];

  for (const name of parsed.exports) {
    if (!(name in engineExports)) missing.push(`exports.${name}: missing`);
  }
  const ogObj = og as unknown as Record<string, unknown>;
  for (const name of parsed.ogMembers) {
    if (!(name in ogObj)) missing.push(`og.${name}: missing`);
  }
  for (const [ns, members] of parsed.namespaces) {
    const nsObj = ogObj[ns] as Record<string, unknown> | undefined;
    if (!nsObj || typeof nsObj !== "object") {
      missing.push(`og.${ns}: not an object`);
      continue;
    }
    for (const member of members) {
      if (!(member in nsObj)) missing.push(`og.${ns}.${member}: missing`);
    }
  }
  for (const [ownerName, obj] of Object.entries(byType)) {
    const members = interfaceMembers(ownerName);
    expect(members.size).toBeGreaterThan(0);
    for (const [member, kind] of members) {
      if (!(member in obj)) missing.push(`${ownerName}.${member}: missing`);
      else if (kind === "fn" && typeof (obj as Record<string, unknown>)[member] !== "function") {
        missing.push(`${ownerName}.${member}: not a function`);
      }
    }
  }
  expect(missing).toEqual([]);
});

test("asset loading, structured behaviour creation and probe.listen reach the host", () => {
  const r = og.load.textureArray(engine.world, "missing.ogt") as { ok: boolean };
  expect(r.ok).toBe(false);
  expect(() => engine.probe.listen(0.5)).not.toThrow();
  const behaviour = must(og.ai.create(engine.world, {
    name: "surface-machine", keys: { mood: 7 },
    root: { kind: "machine", initial: "active", states: [
      { name: "idle", transitions: [{ to: "active", after: 0.25 }] },
      { name: "active", body: { kind: "action", name: "pause", action: { kind: "wait", seconds: 0.375 } } },
    ] },
  }));
  expect(behaviour).toMatchObject({ name: "surface-machine", kind: "machine", states: ["idle", "active"], nodes: ["pause"], keys: ["mood"] });
  expect(og.ai.create(engine.world, { name: "invalid", root: { kind: "tree", node: { kind: "action", action: { kind: "wait", seconds: -1 } } } }).ok).toBe(false);
  expect(og.ai.create(engine.world, { name: "missing", root: { kind: "tree", node: { kind: "subtree", source: "base/missing" } } }).ok).toBe(false);
});

const UNDECLARED: Readonly<Record<string, string>> = {
  "World.id": "the runtime's own plumbing: the engine id its free functions hand the host",
};

function declared(): Map<string, Set<string>> {
  const out = new Map<string, Set<string>>();
  const add = (owner: string, names: Iterable<string>) => {
    const set = out.get(owner) ?? new Set<string>();
    for (const n of names) set.add(n);
    out.set(owner, set);
  };
  add("exports", parsed.exports);
  add("og", parsed.ogMembers);
  for (const [ns, members] of parsed.namespaces) add(`og.${ns}`, members);
  for (const [iface] of parsed.interfaces) add(iface, interfaceMembers(iface).keys());
  add("exports", COLUMNS.map((c) => c.name));
  for (const list of [COMPONENTS, RESOURCES, EVENTS] as const) add("og", list.map((r) => r.name));
  for (const r of RESOURCES) add(r.name, r.fields.map((f) => f.name));
  return out;
}

function reachable(o: object): string[] {
  const out = new Set<string>();
  for (let p: object | null = o; p && p !== Object.prototype && p !== Function.prototype; p = Object.getPrototypeOf(p)) {
    for (const k of Reflect.ownKeys(p)) if (typeof k === "string" && k !== "constructor") out.add(k);
  }
  return [...out];
}

test("every member a game can reach is declared in the IDL, or listed in UNDECLARED with why", () => {
  const want = declared();
  const reached: Array<[string, object]> = [
    ["exports", engineExports],
    ["og", og],
    ...Object.entries(owners()).filter(([owner]) => owner !== "RuntimeProbe"),
  ];
  for (const [key, value] of Object.entries(og as unknown as Record<string, unknown>)) {
    if (/^[a-z]/.test(key) && typeof value === "object" && value !== null) reached.push([`og.${key}`, value]);
  }
  for (const r of RESOURCES) {
    const token = (og as unknown as Record<string, object>)[r.name];
    const live = engine.world.resource(token as never);
    if (!live.ok) throw new Error(`og.${r.name}: ${live.reason}`);
    if (!reached.some(([owner]) => owner === r.name)) reached.push([r.name, live.value as object]);
  }
  const undeclared: string[] = [];
  const seen = new Set<string>();
  for (const [owner, value] of reached) {
    const names = want.get(owner);
    if (!names) {
      undeclared.push(`${owner}: the IDL declares no such owner`);
      continue;
    }
    for (const member of reachable(value)) {
      if (owner === "exports" && member === "__esModule") continue;
      const path = `${owner}.${member}`;
      if (names.has(member)) continue;
      if (path in UNDECLARED) seen.add(path);
      else undeclared.push(path);
    }
  }
  expect(undeclared).toEqual([]);
  expect(Object.keys(UNDECLARED).filter((p) => !seen.has(p))).toEqual([]);
});

test("every column factory and constant the IDL declares is a named export", () => {
  const exported = engineExports as unknown as Record<string, unknown>;
  const missing: string[] = [];
  for (const c of COLUMNS) if (typeof exported[c.name] !== "function") missing.push(`${c.name} (column factory)`);
  for (const [name, value] of Object.entries(generatedConsts)) {
    if (!(name in exported)) missing.push(`${name} (const)`);
    else if (JSON.stringify(exported[name]) !== JSON.stringify(value)) missing.push(`${name} mismatch`);
  }
  expect(missing).toEqual([]);
  const marked = engine.world.find("marked");
  if (marked === null) throw new Error("no marked entity");
  const value = must(engine.world.get(marked as never, Every as never)) as Record<string, unknown>;
  const fields = (Every as unknown as { fields: Record<string, { default: unknown }> }).fields;
  for (const [name, spec] of Object.entries(fields)) expect([name, value[name]]).toEqual([name, spec.default]);
  expect(Object.keys(fields).length).toBe(COLUMNS.length);
});

test("every handle type has a field factory of its own kind, and a handle round-trips through it", () => {
  const handles = [...parsed.handles].sort();
  const columns = new Set(COLUMNS.filter((c) => c.value === c.name).map((c) => c.name));
  expect(handles.filter((h) => !columns.has(h) || typeof factories[h] !== "function")).toEqual([]);
  for (const h of ["Font", "UiMaterial", "Look", "Shader", "Rig2D"]) expect(handles).toContain(h);
  const marked = engine.world.find("marked");
  if (marked === null) throw new Error("no marked entity");
  const expected: Record<string, unknown> = {};
  for (let i = 0; i < handles.length; i++) {
    const h = handles[i]!;
    expected[`f${h}`] = h === "Entity" ? marked : 0x1_0000_0000 + i * 7 + 1;
  }
  must(engine.world.set(marked as never, Every as never, expected as never));
  const got = must(engine.world.get(marked as never, Every as never)) as Record<string, unknown>;
  for (const [k, v] of Object.entries(expected)) expect([k, got[k]]).toEqual([k, v]);
  const inserted = engine.world.insert(marked as never, Fonts as never, { fonts: [0x1_0000_0011, 0x2_0000_0022] } as never);
  if (!inserted.ok) throw new Error(`list(Font(), 2): ${inserted.reason}`);
  expect((must(engine.world.get(marked as never, Fonts as never)) as { fonts: number[] }).fonts).toEqual([0x1_0000_0011, 0x2_0000_0022]);
});
