// The semantic UI end to end (probe `ui`, `ui_act`, the command channel's
// `ui:`): one inventory composed from og.ui behaviors (tests/fixtures/loadout)
// driven through a running game's probe by the keys, the pad, the pointer and
// by role and name, its UI state restored by a snapshot and replayed; and
// `ui`/`uiAct` as a web page serves them, as its probe global and over the
// Stage's og-probe wire, onto the same native members.
import { expect, test } from "bun:test";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { cookProject, ogBin } from "./support/og-bin.ts";
import { probeRequest } from "../shell/page.ts";
import { createWire, WireError } from "../shell/wire.ts";
import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";

declare const Bun: {
  spawn(cmd: string[], o: { cwd: string; env: Record<string, string | undefined>; stdout: "pipe"; stderr: "pipe" }): { stdout: ReadableStream<Uint8Array>; stderr: ReadableStream<Uint8Array>; kill(): void; exited: Promise<number> };
  spawnSync(cmd: string[], o: { cwd: string; env: Record<string, string | undefined> }): { exitCode: number; stdout: Uint8Array; stderr: Uint8Array };
};

const pkg = join(dirname(fileURLToPath(import.meta.url)), "..");
const repo = join(pkg, "..", "..");
const game = join(pkg, "tests/fixtures/loadout");
const env = { ...process.env, OG_BIN: ogBin(), OG_ENGINE_PACKAGE: pkg, OG_RENDERER: "none" };

interface UiNode { ref: string; role: string; name: string; value: string; states: string[]; actions: string[]; id?: string; agent?: string[]; hold?: { duration: number; progress: number; active: boolean }; rect: { x: number; y: number; width: number; height: number } }
interface UiTree { ok: boolean; focus: string; nodes: UiNode[] }

test("named source checkpoints restore atomically and hydrate a fresh world's TS stores", () => {
  loadNativeHost();
  const token = og.game({});
  const start = () => {
    const made = createEngine(token as unknown as GameToken);
    if (!made.ok) throw new Error(made.reason);
    return made.value;
  };
  const engine = start();
  const fresh = start();
  try {
    expect(og.ui.nodeRect(engine.world as unknown as World, 1)).toBeNull();
    const scope = og.ui.scope(engine.world as unknown as World, "hud");
    const a = scope.writable("a", 2), b = scope.writable("b", 7);
    const total = scope.derived("total", [a, b] as const, ([x, y]) => x * 100 + y);
    const rows = scope.collection("rows", [{ id: "b" }, { id: "a" }]);
    const seen: number[] = [];
    const stop = total.subscribe(value => seen.push(value));
    a.set(4); b.set(9);
    const saved = engine.world.snapshot();
    if (!saved.ok) throw new Error(saved.reason);
    a.set(6); b.set(1);
    const snap = engine.probe.snapshot();
    if (!snap) throw new Error("no probe snapshot");
    a.set(8); b.set(3); rows.move("a", "b");
    seen.length = 0;
    expect(engine.world.restore(saved.value).ok).toBe(true);
    expect(seen).toEqual([409]);
    expect(rows.keys()).toEqual(["b", "a"]);
    a.set(8); b.set(3);
    expect(scope.get(total)).toBe(803);
    expect(engine.probe.restore(snap.id)).toBe(true);
    expect(scope.get(total)).toBe(601);
    expect(fresh.world.restore(saved.value).ok).toBe(true);
    const hydrated = og.ui.scope(fresh.world as unknown as World, "hud");
    expect(hydrated.get(hydrated.writable("a", 0))).toBe(4);
    expect(hydrated.collection<{ id: string }>("rows", []).keys()).toEqual(["b", "a"]);
    stop();
    // A store keeps what a write leaves unchanged: an equal value tells no one, a changed one keeps its other parts.
    const view = scope.writable("view", { hp: 3, slots: [{ id: "heal", count: 1 }] });
    const views: { hp: number; slots: readonly unknown[] }[] = [];
    const stopView = view.subscribe(value => views.push(value));
    view.set({ hp: 3, slots: [{ id: "heal", count: 1 }] });
    expect(views.length).toBe(1);
    view.set({ hp: 2, slots: [{ id: "heal", count: 1 }] });
    expect(views.map(v => v.hp)).toEqual([3, 2]);
    expect(views[1]!.slots).toBe(views[0]!.slots);
    stopView();
  } finally { fresh.destroy(); engine.destroy(); }
});

test("a composed primitive answers keys, pad, pointer and role/name through the probe, and its UI state restores", async () => {
  cookProject(game, repo);
  const port = String(41000 + (process.pid % 20000));
  const child = Bun.spawn([ogBin(), "run", game, "--headless", "--no-check", "--port", port], { cwd: repo, env, stdout: "pipe", stderr: "pipe" });
  const probe = (method: string, params: unknown = {}) => {
    const r = Bun.spawnSync([ogBin(), "probe", method, JSON.stringify(params), "--port", port], { cwd: repo, env });
    if (r.exitCode !== 0) throw new Error(`probe ${method}: ${new TextDecoder().decode(r.stderr)}`);
    return JSON.parse(new TextDecoder().decode(r.stdout));
  };
  const step = (script: string, ticks = 6) => {
    expect(probe("commands", { script }).warnings).toEqual([]);
    probe("advance", { steps: ticks });
  };
  const ui = (): UiTree => probe("ui");
  const cells = () => ui().nodes.filter((n) => n.role === "gridcell").map((n) => n.name);
  const focused = () => { const t = ui(); return t.nodes.find((n) => n.ref === t.focus)?.name; };
  try {
    const reader = child.stdout.getReader();
    let out = "";
    while (!out.includes("probe: ws://")) {
      const { value, done } = await reader.read();
      if (done) throw new Error(`og run ended before the probe was up: ${out}${await new Response(child.stderr).text()}`);
      out += new TextDecoder().decode(value);
    }
    // Only explicit advances should count toward a hold between probe calls.
    probe("pause");
    probe("advance", { steps: 3 });

    // The tree names every cell by what it holds, the grid by its id and agent actions.
    const tree = ui();
    expect(tree.ok).toBe(true);
    const grid = tree.nodes.find((n) => n.role === "grid")!;
    expect(grid).toMatchObject({ name: "Loadout", id: "inv", agent: ["sort"] });
    expect(grid.actions).toContain("act");
    expect(cells()).toEqual(["Empty equip weapon", "Potion", "Empty bag 1", "Longbow"]);
    expect(tree.nodes.find((n) => n.name === "Longbow")!.actions).toEqual(expect.arrayContaining(["focus", "drag"]));

    // A selector that names nothing, or several, is refused with what it could mean.
    const missing = probe("ui_act", { target: "gridcell/Shield", action: "focus" });
    expect(missing.ok).toBe(false);
    expect(missing.candidates.map((c: { name: string }) => c.name)).toContain("Longbow");
    const several = probe("ui_act", { target: "gridcell/Empty", action: "focus" });
    expect([several.ok, several.candidates.length]).toEqual([false, 2]);
    // The same in a script fails the run, saying what the screen has.
    probe("expectations");
    step("ui:activate:#nowhere;touch_move_to:nowhere;ui:focus:gridcell/Potion", 2);
    const { failed, results } = probe("expectations");
    expect([failed, results.map((r: { expect: string }) => r.expect)]).toEqual([2, ["ui:activate:#nowhere", "touch_move_to:nowhere"]]);
    for (const r of results) expect(r.reason).toMatch(/nowhere.*the screen has .*gridcell\/Longbow/);

    // Role and name: focus a cell, then the keys and the pad move from it over the grid.
    expect(probe("ui_act", { target: "#inv > gridcell/Potion", action: "focus" }).ok).toBe(true);
    probe("advance", { steps: 2 });
    expect(focused()).toBe("Potion");
    step("key_down:ArrowRight;wait:0.02;key_up:ArrowRight");
    expect(focused()).toBe("Empty bag 1");
    step("gamepad:up;wait:0.05;gamepad:-");
    expect(focused()).toBe("Empty equip weapon");

    // The pointer: a press on a cell focuses it (the test reads its box; an agent never needs to).
    const bow = ui().nodes.find((n) => n.name === "Longbow")!.rect;
    step(`touch_move:${bow.x + bow.width / 2},${bow.y + bow.height / 2};wait:0.02;touch_start;wait:0.03;touch_end`);
    expect(focused()).toBe("Longbow");

    // The snapshot holds the UI state the semantic drag then changes.
    const snap = probe("snapshot");
    const drag = probe("ui_act", { target: "gridcell/Longbow", action: "drag", to: "gridcell/Empty equip weapon" });
    expect(drag).toMatchObject({ ok: true, events: 2 });
    probe("advance", { steps: 3 });
    const dragged = cells();
    expect(dragged).toEqual(["Longbow", "Potion", "Empty bag 1", "Empty bag 2"]);
    // A drop the primitive's accept rule refuses changes nothing.
    expect(probe("ui_act", { target: "gridcell/Potion", action: "drag", to: "gridcell/Longbow" }).ok).toBe(true);
    probe("advance", { steps: 3 });
    expect(cells()).toEqual(dragged);
    // The command channel's step and a primitive's agent action.
    step("ui:act:#inv:sort");
    expect(cells()).toEqual(["Longbow", "Potion", "Empty bag 1", "Empty bag 2"]);
    step("ui:drag:gridcell/Longbow:gridcell/Empty bag 2");
    step("ui:act:#inv:sort");
    const sorted = cells();
    expect(sorted).toEqual(["Empty equip weapon", "Longbow", "Potion", "Empty bag 2"]);

    // Restore brings back the UI state of the snapshot; the same acts replay to the same state.
    expect(probe("restore", { id: snap.id })).toBe(true);
    probe("advance", { steps: 2 });
    expect(cells()).toEqual(["Empty equip weapon", "Potion", "Empty bag 1", "Longbow"]);
    probe("ui_act", { target: "gridcell/Longbow", action: "drag", to: "gridcell/Empty equip weapon" });
    probe("advance", { steps: 3 });
    step("ui:drag:gridcell/Longbow:gridcell/Empty bag 2");
    step("ui:act:#inv:sort");
    expect(cells()).toEqual(sorted);

    // One request shape everywhere: `target` required, `action` `focus` when left out, by the
    // native member, the run op, the `ui:` step, the page's probe global and the Stage wire.
    const focusOn = (name: string) => { probe("advance", { steps: 2 }); expect(focused()).toBe(name); };
    expect(probe("ui_act", { target: "gridcell/Potion" }).ok).toBe(true);
    focusOn("Potion");
    expect(probe("run", { program: [{ op: "ui_act", target: "gridcell/Longbow" }] }).results[0].ok).toBe(true);
    focusOn("Longbow");
    expect(probe("run", { program: [{ op: "ui_act", action: "focus" }] })).toMatchObject({ refused: 0, results: [{ ok: false }] });
    step("ui::gridcell/Potion", 2);
    expect(focused()).toBe("Potion");
    expect(() => probe("ui_act", { action: "focus" })).toThrow(/target/);

    // The page's probe global: `ui` and `uiAct` reach `ui` and `ui_act`.
    expect(probeRequest("uiAct", [{ target: "gridcell/Longbow" }])).toEqual(["ui_act", { target: "gridcell/Longbow", action: "focus" }]);
    expect(probe(...probeRequest("uiAct", [{ target: "gridcell/Longbow" }])).ok).toBe(true);
    focusOn("Longbow");
    expect(probe(...probeRequest("ui", ["#inv"])).nodes.filter((n: UiNode) => n.role === "gridcell")).toHaveLength(4);

    // The Stage's og-probe wire: the same members, a bad request refused before the engine.
    const wire = createWire({
      host: () => null,
      hostOrigin: () => null,
      probe: () => async (method, params) => probe(method, params ?? {}),
      targetSize: () => ({ width: 960, height: 540 }),
      canvas: () => null,
    });
    expect(((await wire.answer("ui", { within: "#inv" }, 0)) as UiTree).ok).toBe(true);
    expect(await wire.answer("uiAct", { target: "gridcell/Potion" }, 0)).toMatchObject({ ok: true, node: { name: "Potion" } });
    focusOn("Potion");
    expect(await wire.answer("uiAct", { target: "gridcell/Shield", action: "activate" }, 0)).toMatchObject({ ok: false });
    const refused = await wire.answer("uiAct", { action: "focus" }, 0).catch((e: unknown) => e);
    expect(refused).toBeInstanceOf(WireError);
    expect((refused as WireError).code).toBe("refused");

    const act = (target: string, action: string, name = "", value = "") => {
      expect(probe("ui_act", { target, action, name, value })).toMatchObject({ ok: true });
      probe("advance", { steps: 3 });
    };
    const show = (page: string) => act("#catalogue", "act", "show", page);
    const intent = () => ui().nodes.find((n) => n.name === "Last intent")?.value;

    // Layout handlers update the first painted frame, even under opacity 0.
    expect(probe("ui_act", { target: "#catalogue", action: "act", name: "show", value: "layout" })).toMatchObject({ ok: true });
    probe("advance", { steps: 1 });
    expect(intent()).toBe("layout:11,17,123,47");

    // Plain primitive roots have stable IDs even without a custom agent API.
    show("buttons");
    act("#plain-button", "activate");
    expect(intent()).toBe("button");
    act("#icon-button", "activate");
    expect(intent()).toBe("icon");

    // String properties stay strings, including JSON-looking text and whitespace.
    for (const label of ["0037", "false", "null", ' "quoted" ']) {
      const node = ui().nodes.find((n) => n.role === "button" && n.name === label)!;
      expect(node).toMatchObject({ name: label, value: label });
      act(`@${node.ref}`, "activate");
      expect(intent()).toBe(label);
    }

    // Semantic activation must not skip a hold-to-confirm duration.
    show("holds");
    const hold = (name: string) => ui().nodes.find((n) => n.role === "button" && n.name === name)!.hold!;
    expect(hold("Delete save")).toMatchObject({ progress: 0, active: false });
    expect(hold("Delete save").duration).toBeCloseTo(0.6);
    act("button/Delete save", "activate");
    expect(intent()).toBe("none");
    probe("advance", { steps: 12 });
    const midway = hold("Delete save");
    expect(midway.active).toBe(true);
    expect(midway.progress).toBeGreaterThan(0.25);
    expect(midway.progress).toBeLessThan(1);
    act("button/Delete save", "release");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("none");
    expect(hold("Delete save")).toMatchObject({ progress: 0, active: false });
    act("button/Delete save", "activate");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("delete:1");
    expect(hold("Delete save")).toMatchObject({ progress: 0, active: false });
    probe("advance", { steps: 45 });
    expect(intent()).toBe("delete:1");
    act("button/Hold checkpoint", "activate");
    expect(intent()).not.toBe("button:2");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("button:2");
    act("button/Delete save", "activate");
    act("button/Hold checkpoint", "focus");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("button:2");
    act("button/Delete save", "activate");
    act("#catalogue", "act", "disableHold");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("button:2");
    expect(probe("ui_act", { target: "button/Delete save", action: "activate" }).ok).toBe(false);
    // A semantic release must not cancel a real key's hold.
    act("button/Hold checkpoint", "focus");
    step("key_down:Enter", 12);
    act("button/Hold checkpoint", "release");
    expect(hold("Hold checkpoint").active).toBe(true);
    step("key_up:Enter", 2);
    expect(hold("Hold checkpoint").active).toBe(false);
    expect(intent()).toBe("button:2");

    // The field's root must not bypass the editability of its input.
    show("fields");
    const field = (name: string) => ui().nodes.find((n) => n.name === name && n.role === "textbox")!;
    expect(field("Pilot").states).toContain("required");
    expect(field("Notes").states).toEqual(expect.arrayContaining(["required", "invalid"]));
    expect(field("Server").states).toContain("disabled");
    expect(field("Account").states).toContain("readonly");
    expect(field("Account").actions).not.toContain("type");
    act("textbox/Pilot", "focus");
    for (const target of ["#locked-field", "#readonly-field", "textbox/Server", "textbox/Account"]) {
      expect(probe("ui_act", { target, action: "set", value: "changed" }).ok).toBe(false);
      expect(probe("ui_act", { target, action: "act", name: "clear" }).ok).toBe(false);
    }
    for (const target of ["textbox/Server", "textbox/Account"]) {
      expect(probe("ui_act", { target, action: "type", value: "misdirected" }).ok).toBe(false);
    }
    probe("advance", { steps: 3 });
    expect([field("Pilot").value, field("Server").value, field("Account").value, intent()]).toEqual(["Nyx", "eu-west", "0037", "none"]);
    act("#pilot", "set", "", "Solstice9");
    expect([field("Pilot").value, intent()]).toEqual(["Solstice", "agent:Solstice"]);
    act("#pilot", "act", "clear");
    expect([field("Pilot").value, intent()]).toEqual(["", "agent:"]);
    act("#pilot", "act", "submit");
    expect(intent()).toBe("submit:pilot");
    act("textbox/Pilot", "set", "", "Sol");
    step("key_down:Enter;wait:0.02;key_up:Enter");
    expect(intent()).toBe("submit:pilot");
    expect(probe("ui_act", { target: "#notes", action: "act", name: "submit" }).ok).toBe(false);
    act("button/Edit account", "activate");
    expect(field("Account").states).not.toContain("readonly");
    expect(field("Account").actions).toContain("set");
    act("#readonly-field", "set", "", "0042");
    expect([field("Account").value, intent()]).toEqual(["0042", "agent:0042"]);

    expect(probe("commands", { script: "quit" }).warnings).toEqual([]);
    expect(await child.exited).toBe(0);
  } finally {
    child.kill();
    await child.exited;
  }
}, 120_000);
