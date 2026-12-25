// The TSX path's contracts end to end:
// nsh-jsx compiles a component to the renderer's calls, the
// renderer writes IDL OGWire ops, a changed signal sends only what changed,
// and a generated event reply calls the node's handler with the world.

import { expect, test } from "bun:test";
import { og, type World } from "@origingame/engine";
import type { UiOp, UiEventKind } from "../types/internal.d.ts";
import { decodeUiPatch, encodeUiPatchReply } from "../src/generated/ui-wire.ts";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { compileJsx } from "../src/node/build.ts";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";
import { type PartLook, mount, renderers, setSkin, usePart } from "../src/ui/index.ts";
import { Renderer, bindProp, component, insert, merge, prop, spread } from "../src/ui/rt.ts";
import { createRoot, createSignal } from "../src/ui/signals.ts";
import { UiReactor } from "../src/ui/reactive.ts";
import { hot } from "../src/ui/hot.ts";

const SOURCE = `import { View, Text, Effect, Show, Switch, Match } from "@origingame/engine/ui";
export function Hud(props: { hp: number; on: boolean; press: (e: unknown) => void; root?: { description: string } }) {
  return (
    <View {...props.root} class="p-4 bg-surface" onPress={props.press} onLayout={props.press}>
      <Text class="text-fg">HP {props.hp}</Text>
      <Effect params={[1, 0, 0.5, props.hp]} />
      <Show when={props.on}><Text>on</Text></Show>
      <Switch fallback={<Text>low</Text>}>
        <Match when={props.hp > 3}><Text class="text-ok">high</Text></Match>
      </Switch>
    </View>
  );
}`;

function reply(events: [id: number, event: UiEventKind][]): Uint8Array {
  return encodeUiPatchReply({ events: events.map(([id, event]) => ({ id, event, x: 12, y: 34, key: "", value: "", bounds: null, scroll: null })), refusal: "", checkpoint: null });
}

test("Effect snapshots named params and switch lists across bindings and spreads", () => {
  const ops: UiOp[] = [];
  const ui = new Renderer(bytes => {
    ops.push(...decodeUiPatch(bytes).ops);
    return reply([]);
  }, {} as World);
  const params = { gain: 0.5 };
  const solo = ["spark"];
  const revision = createSignal(0);
  const dispose = createRoot(stop => {
    const node = ui.element("effect");
    bindProp(node, "params", () => { revision(); return params; });
    spread(node, { get solo() { revision(); return solo; }, mute: ["dust"] }, true);
    expect(() => prop(node, "params", { gain: 1e80 })).toThrow("finite numbers");
    expect(() => prop(node, "solo", "spark")).toThrow("switch names");
    return stop;
  });
  try {
    params.gain = 1;
    solo[0] = "flash";
    ui.flush();
    const controls = () => ops.filter(op => op.op === "setProp").map(op => [op.name, op.value]);
    expect(controls()).toEqual([["params", '{"gain":0.5}'], ["solo", '["spark"]'], ["mute", '["dust"]']]);
    ops.length = 0;
    revision.set(1);
    ui.flush();
    // Independent effects can run in either order; both changed props must arrive once.
    expect(controls()).toHaveLength(2);
    expect(controls()).toContainEqual(["params", '{"gain":1}']);
    expect(controls()).toContainEqual(["solo", '["flash"]']);
    revision.set(2);
    expect(ui.pending).toBe(false);
  } finally {
    dispose();
    ui.disposeAll();
  }
});

test("a component whose spread props change is updated, not made again", () => {
  const ops: UiOp[] = [];
  const ui = new Renderer(bytes => {
    ops.push(...decodeUiPatch(bytes).ops);
    return reply([]);
  }, {} as World);
  const views = createSignal([{ label: "ready" }, { label: "3 s" }]);
  const Slot = (props: Record<string, unknown>) => {
    const node = ui.element("view");
    bindProp(node, "label", () => props.label);
    return node;
  };
  const dispose = createRoot(stop => {
    // What <View>{[0, 1].map((i) => <Slot {...views()[i]} />)}</View> compiles to.
    insert(ui.element("view"), () => [0, 1].map(i => component(Slot, merge(() => views()[i]))));
    return stop;
  });
  try {
    ui.flush();
    ops.length = 0;
    views.set([{ label: "ready" }, { label: "2 s" }]);
    ui.flush();
    expect(ops).toEqual([{ op: "setProp", id: expect.any(Number), name: "label", value: "2 s" }]);
  } finally {
    dispose();
    ui.disposeAll();
  }
});

test("named presentation stores settle a diamond, reload callbacks and stop shared sources", () => {
  const scope = new UiReactor(() => { throw new Error("a store operation crossed into Rust"); }).scope("hud");
  let starts = 0, stops = 0;
  const source = scope.writable("source", 2);
  const external = scope.readable("external", 3, set => { starts++; set(5); return () => { stops++; }; });
  const left = scope.derived("left", [source, external] as const, ([a, b]) => a + b);
  const right = scope.derived("right", source, value => value * 10);
  const total = scope.derived("total", [left, right] as const, ([a, b]) => a + b);
  const values: number[] = [];
  const stop = total.subscribe(value => values.push(value));
  expect(values).toEqual([27]);
  expect(source.set(4).ok).toBe(true);
  expect(values).toEqual([27, 49]);
  scope.derived("right", source, value => value * 100);
  expect(values).toEqual([27, 49, 409]);
  scope.writable("source", 99);
  expect(scope.get(source)).toBe(4);
  stop(); stop();
  expect([starts, stops]).toEqual([1, 1]);
  expect(scope.get(total)).toBe(409);
  expect([starts, stops]).toEqual([2, 2]);
  const guarded = scope.derived("guarded", source, value => { scope.get(external); return value; }, -1);
  expect(scope.get(guarded)).toBe(-1);
  expect(scope.takeErrors().join("\n")).toContain("undeclared derived input");
  const refused = scope.derived("refused", source, value => { source.set(value + 1); return 42; }, -2);
  expect(scope.get(refused)).toBe(-2);
  expect(scope.get(source)).toBe(4);
  expect(scope.takeErrors().join("\n")).toContain("reentrant store writes");
  const rows = scope.collection("rows", [{ id: "b", n: 3 }, { id: "a", n: 7 }]);
  const orders: string[][] = [];
  const unsubscribe = rows.subscribe(value => orders.push(value.map(row => `${row.id}:${row.n}`)));
  expect(rows.patchAll([{ key: "b", fields: { n: 8 } }, { key: "a", fields: { n: 9 } }]).ok).toBe(true);
  expect(orders).toEqual([["b:3", "a:7"], ["b:8", "a:9"]]);
  expect(rows.patch("a", { id: "c" }).ok).toBe(false);
  expect(rows.patchAll([{ key: "b", fields: { n: 12 } }, { key: "missing", fields: { n: 13 } }]).ok).toBe(false);
  expect(scope.get(rows).map(row => row.n)).toEqual([8, 9]);
  const active = scope.writable<{ hp: number } | null>("active", null);
  expect(active.set({ hp: 17 }).ok).toBe(true);
  expect(scope.get(active)).toEqual({ hp: 17 });
  expect(active.set(null).ok).toBe(true);
  expect(scope.get(active)).toBe(null);
  expect(rows.move("a", "b").ok).toBe(true);
  expect(rows.keys()).toEqual(["a", "b"]);
  unsubscribe();
  expect(scope.dispose().ok).toBe(true);
  expect(source.set(5).ok).toBe(false);
});

test("a TSX component's ops, its updates and its events", async () => {
  const compiled = compileJsx("Hud.tsx", SOURCE);
  if (!compiled.ok) throw new Error(compiled.reason);
  loadNativeHost();
  const made = createEngine(og.game({}) as unknown as GameToken);
  if (!made.ok) throw new Error(made.reason);
  const engine = made.value;
  const worldId = (engine.world as unknown as { readonly id: number }).id;
  const dir = mkdtempSync(join(tmpdir(), "og-tsx-"));
  try {
    const rt = fileURLToPath(new URL("../src/ui/rt.ts", import.meta.url));
    const ui = fileURLToPath(new URL("../src/ui/index.ts", import.meta.url));
    const code = compiled.value.code.replace('"@origingame/engine/ui/rt"', JSON.stringify(rt)).replace('"@origingame/engine/ui"', JSON.stringify(ui));
    writeFileSync(join(dir, "Hud.js"), code);
    const { Hud } = await import(join(dir, "Hud.js"));

    const batches: (readonly UiOp[])[] = [];
    let next: Uint8Array = reply([]);
    // Mount reads the world's locale, viewport and resolved layout from its host.
    const world = engine.world as unknown as World;
    renderers.set(worldId, new Renderer((bytes) => { batches.push(decodeUiPatch(bytes).ops); const r = next; next = reply([]); return r; }, world));
    const hp = createSignal(3), on = createSignal(false);
    const pressed: unknown[] = [];
    mount(world, Hud, { get hp() { return hp(); }, get on() { return on(); }, press: (e: unknown) => pressed.push(e) }, { layer: "hud" });

    // The mount's one batch builds the whole tree and puts its root in 0. A
    // string table another test's component registered in this process goes
    // first, alone, so t() reads it as the tree builds.
    while (batches[0]?.every((op) => op.op === "strings")) batches.shift();
    expect(batches).toHaveLength(1);
    const first = batches[0]!;
    expect(first).toContainEqual({ op: "create", id: 2, tag: "view" });
    expect(first).toContainEqual({ op: "setClass", id: 2, text: "p-4 bg-surface" });
    expect(first).toContainEqual({ op: "listen", id: 2, event: "press", on: true });
    expect(first).toContainEqual({ op: "createText", id: 4, text: "HP " });
    expect(first).toContainEqual({ op: "createText", id: 5, text: "3" });
    const effect = first.find(op => op.op === "create" && op.tag === "effect");
    if (effect?.op !== "create") throw new Error("missing Effect");
    expect(first).toContainEqual({ op: "setProp", id: effect.id, name: "params", value: "1,0,0.5,3" });
    expect(first.at(-1)).toEqual({ op: "insert", parent: 0, child: 1, before: 0xffffffff });
    // The mount is one grid cell over the surface: a component's root is stretched to it.
    expect(first).toContainEqual({ op: "setClass", id: 1, text: "absolute inset-0 grid grid-cols-1 grid-rows-1" });
    expect(first.some((op) => op.op === "createText" && op.text === "on")).toBe(false);
    expect(first.filter(op => op.op === "createText").map(op => op.text).filter(text => text === "low" || text === "high")).toEqual(["low"]);

    // A changed signal updates text and effect params; the branch shows when `on` does.
    hp.set(4);
    on.set(true);
    renderers.get(worldId)!.flush();
    const second = batches[1]!;
    expect(second).toContainEqual({ op: "setText", id: 5, text: "4" });
    expect(second).toContainEqual({ op: "setProp", id: effect.id, name: "params", value: "1,0,0.5,4" });
    // The Switch's case changes with hp: "high" is made, with its class, and "low" goes.
    expect(second.filter(op => op.op === "createText").map(op => op.text).sort()).toEqual(["high", "on"]);
    expect(second).toContainEqual({ op: "setClass", id: expect.any(Number), text: "text-ok" });
    const made = (text: string) => second.filter(op => op.op === "createText").find(op => op.text === text)!;
    const holder = (text: string) => second.filter(op => op.op === "insert").find(op => op.child === made(text).id)!.parent;
    expect(second).toContainEqual({ op: "insert", parent: 2, child: holder("high"), before: 0xffffffff });
    expect(second).toContainEqual({ op: "insert", parent: 2, child: holder("on"), before: holder("high") });
    expect(second.filter(op => op.op === "remove" && op.parent === 2)).toHaveLength(1);
    expect(second.filter(op => op.op === "release")).toHaveLength(1);
    expect(second.some(op => op.op === "create" && op.tag === "view")).toBe(false);

    // A press on the view (id 2) calls its handler with the world.
    next = reply([[2, "press"]]);
    renderers.get(worldId)!.flush();
    expect(pressed).toEqual([expect.objectContaining({ world, type: "press", x: 12, y: 34, bounds: null })]);
    // Layout keeps its typed, asymmetric box through the generated wire.
    const bounds = { x: 11, y: 17, width: 123, height: 47 };
    next = encodeUiPatchReply({ events: [{ id: 2, event: "layout", x: 0, y: 0, key: "", value: "", bounds, scroll: null }], refusal: "", checkpoint: null });
    renderers.get(worldId)!.flush();
    expect(pressed.at(-1)).toEqual({ world, type: "layout", x: 0, y: 0, key: "", value: "", bounds, scroll: null });
  } finally {
    rmSync(dir, { recursive: true, force: true });
    renderers.delete(worldId);
    engine.destroy();
  }
});

test("an opening the skin's picture lacks has no place, and is one error", () => {
  loadNativeHost();
  const made = createEngine(og.game({}) as unknown as GameToken);
  if (!made.ok) throw new Error(made.reason);
  const engine = made.value;
  const world = engine.world as unknown as World;
  const id = (world as unknown as { id: number }).id;
  const renderer = new Renderer(() => reply([]), world);
  renderers.set(id, renderer);
  const looks: Record<string, PartLook> = {};
  try {
    setSkin(world, { parts: { sign: { art: { src: "base/sign", size: [90, 40], open: { lamp: [1, 2, 30, 38] }, face: { words: [34, 5, 86, 31, 4] } } } } });
    mount(world, () => {
      for (const part of ["sign", "sgin"]) looks[part] = usePart("panel", () => part)();
      return null;
    }, {});
    expect(renderer.errors.splice(0)).toEqual([expect.stringContaining('no part "sgin"')]);
    expect(looks.sign!.opening("lamp")).toEqual({ rect: [1, 2, 30, 38], hole: true });
    expect(looks.sign!.opening("words")).toEqual({ rect: [34, 5, 86, 31, 4], hole: false });
    expect(renderer.errors).toEqual([]);
    expect([looks.sign!.opening("word"), looks.sign!.opening("word"), looks.sgin!.opening("lamp")]).toEqual([undefined, undefined, undefined]);
    expect(renderer.errors).toEqual([expect.stringMatching(/"sign".*no opening "word"/)]);
  } finally {
    renderers.delete(id);
    engine.destroy();
  }
});

test("a new skin keeps a picture's own source, and a short screen takes a frame's own widths", () => {
  loadNativeHost();
  const made = createEngine(og.game({}) as unknown as GameToken);
  if (!made.ok) throw new Error(made.reason);
  const engine = made.value;
  const world = engine.world as unknown as World;
  const id = (world as unknown as { id: number }).id;
  const ops: UiOp[] = [];
  const renderer = new Renderer((bytes) => { ops.push(...decodeUiPatch(bytes).ops); return reply([]); }, world);
  renderers.set(id, renderer);
  const frames = () => ops.splice(0).flatMap((op) => op.op === "setProp" && op.name === "frame" ? [[op.id, op.value && JSON.parse(op.value).width]] : []);
  const plate = { src: 7, slice: 40, width: 24, short: 12 };
  const screen = (height: number) => renderer.syncViewport(Uint8Array.of(height & 255, height >> 8), () => ({ width: 900, height }) as never);
  try {
    setSkin(world, { parts: { tag: { class: "p-1" }, sign: { frame: plate } } });
    const [, sign] = createRoot(() => ["tag", "sign"].map((part) => {
      const node = renderer.element(part === "tag" ? "image" : "view");
      prop(node, "part", part);
      return node;
    }));
    renderer.flush();
    expect(frames()).toEqual([[sign!.id, 24]]);
    setSkin(world, { parts: { tag: { class: "p-2" }, sign: { frame: plate } } });
    screen(499);
    renderer.flush();
    expect(frames()).toEqual([[sign!.id, 24], [sign!.id, 12]]);
    screen(500);
    renderer.flush();
    expect(frames()).toEqual([[sign!.id, 24]]);
    // A frame the skin gave is taken back with it.
    setSkin(world, { parts: { tag: { class: "p-2" }, sign: { class: "p-1" } } });
    screen(499);
    renderer.flush();
    expect(frames()).toEqual([[sign!.id, ""]]);
  } finally {
    renderers.delete(id);
    engine.destroy();
  }
});

test("a renderer lists the parts drawn with the plain look, and says once which picture is missing", () => {
  loadNativeHost();
  const made = createEngine(og.game({}) as unknown as GameToken);
  if (!made.ok) throw new Error(made.reason);
  const engine = made.value;
  const world = engine.world as unknown as World;
  const id = (world as unknown as { id: number }).id;
  const renderer = new Renderer(() => reply([]), world);
  renderers.set(id, renderer);
  const shown = createSignal(true);
  try {
    mount(world, () => {
      const [stick, key, unread] = ["stick", "key", "tab"].map((part) => usePart(part));
      const node = renderer.element("view");
      prop(node, "part", "panel");
      bindProp(node, "class", () => (shown() ? stick!().class : "") + key!().class);
      for (let k = 0; k < 2; k++) prop(node, "src", "base/ui/no-such-picture");
      void unread;
      return node;
    }, {});
    expect(renderer.errors).toEqual([expect.stringContaining('"base/ui/no-such-picture" is not drawn')]);
    // Read by nothing on the screen, "tab" is not drawn.
    expect(renderer.plainParts()).toEqual(["key", "panel", "stick"]);
    shown.set(false);
    renderer.flush();
    expect(renderer.plainParts()).toEqual(["key", "panel"]);
    setSkin(world, { parts: { key: {} } });
    renderer.flush();
    expect(renderer.plainParts()).toEqual(["panel"]);
  } finally {
    renderers.delete(id);
    engine.destroy();
  }
});

test("development TSX replacement keeps component signals and applies new code", async () => {
  const host = loadNativeHost();
  const made = createEngine(og.game({}) as unknown as GameToken);
  if (!made.ok) throw new Error(made.reason);
  const engine = made.value;
  const dir = mkdtempSync(join(tmpdir(), "og-ui-hot-"));
  const batches: (readonly UiOp[])[] = [];
  const world = engine.world as unknown as World;
  const id = (world as unknown as { id: number }).id;
  const renderer = new Renderer(bytes => { batches.push(decodeUiPatch(bytes).ops); return host.abi.og_engine_ui_patch(id, bytes); }, world);
  renderers.set(id, renderer);
  let increment: (() => void) | undefined;
  const load = async (label: string) => {
    const result = compileJsx("HotCounter.tsx", `import {View,Text,Input,Scroll,For,createSignal} from '@origingame/engine/ui';
export function Counter(props) { const n = createSignal(7); props.ready(() => n.update(v => v + 3)); return <View><Text>${label} {n()}</Text><Input label="Draft" value="editable draft"/><Scroll><For each={[1,2,3]}>{row => <Text>{row()}</Text>}</For></Scroll></View>; }`, true);
    if (!result.ok) throw new Error(result.reason);
    const code = result.value.code.replaceAll('"@origingame/engine/ui/rt"', JSON.stringify(fileURLToPath(new URL("../src/ui/rt.ts", import.meta.url))))
      .replaceAll('"@origingame/engine/ui"', JSON.stringify(fileURLToPath(new URL("../src/ui/index.ts", import.meta.url))));
    const path = join(dir, `${label}.js`);
    writeFileSync(path, code);
    return await import(path);
  };
  try {
    const initial = await load("Before");
    mount(world, initial.Counter, { ready: (fn: () => void) => { increment = fn; } });
    increment!();
    renderer.flush();
    batches.length = 0;
    await load("After");
    expect(hot.commit()).toBeGreaterThan(0);
    renderer.flush();
    const text = batches.flat().filter(op => op.op === "createText" || op.op === "setText").map(op => op.text);
    expect(text).toContain("After ");
    expect(text).toContain("10");
    expect(text).not.toContain("7");
    batches.length = 0;
    increment!();
    renderer.flush();
    expect(batches.flat()).toContainEqual({ op: "setText", id: expect.any(Number), text: "13" });
    expect(renderer.errors).toEqual([]);
  } finally {
    hot.abort();
    renderer.disposeAll();
    renderers.delete(id);
    engine.destroy();
    rmSync(dir, { recursive: true, force: true });
  }
});
