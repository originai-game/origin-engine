// The TSX path's contracts end to end (crates/og-ui-next/CONVENTIONS.md §JSX
// compile, §Ops): nsh-jsx compiles a component to the renderer's calls, the
// renderer writes IDL OGWire ops, a changed signal sends only what changed,
// and a generated event reply calls the node's handler with the world.

import { expect, test } from "bun:test";
import { og, type UiOp, type UiEventKind, type World } from "@origingame/engine";
import { decodeUiPatch, encodeUiPatchReply } from "../src/generated/ui-wire.ts";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { compileJsx } from "../src/node/build.ts";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";
import { mount, renderers } from "../src/ui/index.ts";
import { Renderer } from "../src/ui/rt.ts";
import { createSignal } from "../src/ui/signals.ts";
import { UiReactor } from "../src/ui/reactive.ts";

const SOURCE = `import { View, Text, Show, Switch, Match, packClass } from "@origingame/engine/ui";
export function Hud(props: { hp: number; on: boolean; press: (e: unknown) => void; root?: { description: string } }) {
  return (
    <View {...props.root} class="p-4 bg-surface" onPress={props.press} onLayout={props.press}>
      <Text class="text-fg">HP {props.hp}</Text>
      <Show when={props.on}><Text>on</Text></Show>
      <Switch fallback={<Text>low</Text>}>
        <Match when={props.hp > 3}><Text class={packClass("Hud", "hp", "high")}>high</Text></Match>
      </Switch>
    </View>
  );
}`;

function reply(events: [id: number, event: UiEventKind][]): Uint8Array {
  return encodeUiPatchReply({ events: events.map(([id, event]) => ({ id, event, x: 12, y: 34, key: "", value: "", bounds: null })), refusal: "", checkpoint: null });
}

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
    expect(first.at(-1)).toEqual({ op: "insert", parent: 0, child: 1, before: 0xffffffff });
    // The mount is one grid cell over the surface: a component's root is stretched to it.
    expect(first).toContainEqual({ op: "setClass", id: 1, text: "absolute inset-0 grid grid-cols-1 grid-rows-1" });
    expect(first.some((op) => op.op === "createText" && op.text === "on")).toBe(false);
    expect(first.filter(op => op.op === "createText").map(op => op.text).filter(text => text === "low" || text === "high")).toEqual(["low"]);

    // A changed signal sends only its text; the branch shows when `on` does.
    hp.set(4);
    on.set(true);
    renderers.get(worldId)!.flush();
    const second = batches[1]!;
    expect(second).toContainEqual({ op: "setText", id: 5, text: "4" });
    // The Switch's case changes with hp: "high" is made, with its pack token, and "low" goes.
    expect(second.filter(op => op.op === "createText").map(op => op.text).sort()).toEqual(["high", "on"]);
    expect(second).toContainEqual({ op: "setClass", id: expect.any(Number), text: "@Hud.hp.high" });
    const made = (text: string) => second.filter(op => op.op === "createText").find(op => op.text === text)!;
    const holder = (text: string) => second.filter(op => op.op === "insert").find(op => op.child === made(text).id)!.parent;
    expect(second).toContainEqual({ op: "insert", parent: 2, child: holder("high"), before: 0xffffffff });
    expect(second).toContainEqual({ op: "insert", parent: 2, child: holder("on"), before: 0xffffffff });
    expect(second.filter(op => op.op === "remove" && op.parent === 2)).toHaveLength(1);
    expect(second.filter(op => op.op === "release")).toHaveLength(1);
    expect(second.some(op => op.op === "create" && op.tag === "view")).toBe(false);

    // A press on the view (id 2) calls its handler with the world.
    next = reply([[2, "press"]]);
    renderers.get(worldId)!.flush();
    expect(pressed).toEqual([expect.objectContaining({ world, type: "press", x: 12, y: 34, bounds: null })]);
    // Layout keeps its typed, asymmetric box through the generated wire.
    const bounds = { x: 11, y: 17, width: 123, height: 47 };
    next = encodeUiPatchReply({ events: [{ id: 2, event: "layout", x: 0, y: 0, key: "", value: "", bounds }], refusal: "", checkpoint: null });
    renderers.get(worldId)!.flush();
    expect(pressed.at(-1)).toEqual({ world, type: "layout", x: 0, y: 0, key: "", value: "", bounds });
  } finally {
    rmSync(dir, { recursive: true, force: true });
    renderers.delete(worldId);
    engine.destroy();
  }
});
