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
const env = { ...process.env, OG_BIN: ogBin(), OG_ENGINE_PACKAGE: pkg, OG_RENDERER: "none", OG_SESSION: "0" };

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

    // Role and name: focus a cell, then the keys and the pad move from it over the grid.
    expect(probe("ui_act", { target: "#inv > gridcell/Potion", action: "focus" }).ok).toBe(true);
    probe("advance", { steps: 2 });
    expect(focused()).toBe("Potion");
    step("0:key_down:ArrowRight;0.02:key_up:ArrowRight");
    expect(focused()).toBe("Empty bag 1");
    step("0:gamepad:up;0.05:gamepad:-");
    expect(focused()).toBe("Empty equip weapon");

    // The pointer: a press on a cell focuses it (the test reads its box; an agent never needs to).
    const bow = ui().nodes.find((n) => n.name === "Longbow")!.rect;
    step(`0:touch_move:${bow.x + bow.width / 2},${bow.y + bow.height / 2};0.02:touch_start;0.05:touch_end`);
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
    step("0:ui:act:#inv:sort");
    expect(cells()).toEqual(["Longbow", "Potion", "Empty bag 1", "Empty bag 2"]);
    step("0:ui:drag:gridcell/Longbow:gridcell/Empty bag 2");
    step("0:ui:act:#inv:sort");
    const sorted = cells();
    expect(sorted).toEqual(["Empty equip weapon", "Longbow", "Potion", "Empty bag 2"]);

    // Restore brings back the UI state of the snapshot; the same acts replay to the same state.
    expect(probe("restore", { id: snap.id })).toBe(true);
    probe("advance", { steps: 2 });
    expect(cells()).toEqual(["Empty equip weapon", "Potion", "Empty bag 1", "Longbow"]);
    probe("ui_act", { target: "gridcell/Longbow", action: "drag", to: "gridcell/Empty equip weapon" });
    probe("advance", { steps: 3 });
    step("0:ui:drag:gridcell/Longbow:gridcell/Empty bag 2");
    step("0:ui:act:#inv:sort");
    expect(cells()).toEqual(sorted);

    // One request shape everywhere: `target` required, `action` `focus` when left out, by the
    // native member, the run op, the `ui:` step, the page's probe global and the Stage wire.
    const focusOn = (name: string) => { probe("advance", { steps: 2 }); expect(focused()).toBe(name); };
    expect(probe("ui_act", { target: "gridcell/Potion" }).ok).toBe(true);
    focusOn("Potion");
    expect(probe("run", { program: [{ op: "ui_act", target: "gridcell/Longbow" }] }).results[0].ok).toBe(true);
    focusOn("Longbow");
    expect(probe("run", { program: [{ op: "ui_act", action: "focus" }] })).toMatchObject({ refused: 0, results: [{ ok: false }] });
    step("0:ui::gridcell/Potion", 2);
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

    // HUD positioning is a controlled, normalized intent with the drag grid.
    show("hud-editor");
    const hudRegion = (id = "vitals") => ui().nodes.find(n => n.id === `hud-layout-region-${id}`)!;
    expect(hudRegion()).toMatchObject({ role: "button", name: "Vitals", value: "0.2 0.3", agent: ["position"] });
    const first = hudRegion().rect, anchor = hudRegion("anchor").rect;
    const stageWidth = (anchor.x + anchor.width / 2 - first.x - first.width / 2) / 0.6;
    const stageHeight = (anchor.y + anchor.height / 2 - first.y - first.height / 2) / 0.4;
    act("#hud-layout-region-vitals", "act", "position", "0.342 0.663");
    expect(intent()).toBe("hud:position:vitals:0.3000,0.7000:1.1:0.8");
    expect(hudRegion("anchor").value).toBe("0.8 0.7");
    act("#hud-layout-region-vitals", "act", "position", "-1 2");
    expect(hudRegion().value).toBe("0 1");
    act("#catalogue", "act", "hudGrid", "0");
    act("#hud-layout-region-vitals", "act", "position", "0.342 0.663");
    expect(hudRegion().value).toBe("0.342 0.663");
    act("#catalogue", "act", "hudAccept", "false");
    act("#hud-layout-region-vitals", "act", "position", "0.9 0.1");
    expect(intent()).toBe("hud:position:vitals:0.9000,0.1000:1.1:0.8");
    expect(hudRegion().value).toBe("0.342 0.663");
    act("#catalogue", "act", "hudAccept", "true");
    act("#catalogue", "act", "hudEditable", "false");
    expect(hudRegion().agent ?? []).toEqual([]);
    expect(probe("ui_act", { target: "#hud-layout-region-vitals", action: "act", name: "position", value: "0.4 0.6" }).ok).toBe(false);
    act("#catalogue", "act", "hudEditable", "true");
    act("#catalogue", "act", "hudGrid", "40");
    act("#hud-layout-region-vitals", "act", "position", "0.443 0.637");
    const [pixelX, pixelY] = hudRegion().value.split(" ").map(Number);
    // The stage is inferred from two painted tiles; allow one layout pixel.
    expect(Math.abs(pixelX! * stageWidth - Math.round(0.443 * stageWidth / 40) * 40)).toBeLessThan(1);
    expect(Math.abs(pixelY! * stageHeight - Math.round(0.637 * stageHeight / 40) * 40)).toBeLessThan(1);
    act("#catalogue", "act", "hudGrid", "0.1");
    act("#hud-layout-region-vitals", "focus");
    step("0:key_down:ArrowRight;0.02:key_up:ArrowRight");
    expect(hudRegion().value.split(" ").map(Number)[0]).toBeCloseTo(Math.round((pixelX! + 0.1) * 1000) / 1000, 5);
    act("#hud-layout-region-vitals", "act", "position", "0.3 0.4");
    const tile = hudRegion().rect;
    const cx = tile.x + tile.width / 2, cy = tile.y + tile.height / 2;
    step(`0:touch_move:${cx},${cy};0.02:touch_start;0.04:touch_move:${cx + stageWidth * 0.2},${cy + stageHeight * 0.1};0.06:touch_end`);
    const [dragX, dragY] = hudRegion().value.split(" ").map(Number);
    expect(dragX).toBeCloseTo(0.5, 5);
    expect(dragY).toBeCloseTo(0.5, 5);

    // Reload progress is reachable within the ammunition group, not just paint.
    show("ammo");
    const reloadBar = () => ui().nodes.find(n => n.role === "progressbar" && n.name === "Reloading");
    expect(reloadBar()).toBeUndefined();
    for (const [input, now] of [[0, 0], [0.37, 0.37], [1, 1], [1.4, 1]]) {
      act("#catalogue", "act", "reload", String(input));
      const nodes = ui().nodes;
      const bar = nodes.find(n => n.role === "progressbar" && n.name === "Reloading");
      expect(bar).toMatchObject({ min: 0, max: 1, now });
      expect(bar?.actions).not.toContain("activate");
      expect(nodes.find(n => n.name === "Ammunition")?.value).toBe("0 of 6, 42 in reserve");
    }
    act("#catalogue", "act", "reload", "-1");
    expect(reloadBar()).toBeUndefined();

    // Semantic held input is sampled through the game's action map, not a click.
    show("touch");
    const sampleTouch = (name: string) => { act("#catalogue", "act", "sampleTouch", name); return intent(); };
    const touchNode = (id: string) => ui().nodes.find((n) => n.id === id)!;
    expect(touchNode("thumbs-move")).toMatchObject({ role: "group", agent: ["vector", "release"] });
    expect(touchNode("thumbs-action-fire")).toMatchObject({ role: "button", agent: ["hold", "release"] });
    expect(touchNode("thumbs-action-fire").actions).not.toContain("activate");
    act("#thumbs-move", "act", "vector", "-0.3 0.4");
    expect(sampleTouch("touch-move")).toBe("-0.225,0.300:false:false");
    for (const value of ["0.8", "0.2 0.4 0.6", "NaN 1", "Infinity 0"]) {
      act("#thumbs-move", "act", "vector", value);
      expect(sampleTouch("touch-move")).toBe("-0.225,0.300:false:false");
    }
    act("#thumbs-move", "act", "vector", "3 -4");
    expect(sampleTouch("touch-move")).toBe("0.600,-0.800:true:false");
    expect(touchNode("thumbs-move").value).toBe("0.6 -0.8");
    act("#thumbs-move", "act", "vector", "0.1 0");
    expect(sampleTouch("touch-move")).toBe("0.000,0.000:false:false");
    act("#dpad-move", "act", "vector", "0.2 0.8");
    expect(sampleTouch("touch-pad")).toBe("0.000,1.000:true:false");
    act("#dpad-look", "act", "vector", "-7 11");
    expect(sampleTouch("touch-drag")).toBe("-7.000,11.000:true:false");
    expect(sampleTouch("touch-drag")).toBe("-7.000,11.000:true:false");
    act("#dpad-look", "act", "release");
    expect(sampleTouch("touch-drag")).toBe("0.000,0.000:false:false");
    act("#thumbs-action-fire", "act", "hold");
    expect(sampleTouch("touch-fire")).toBe("1.000,0.000:true:true");
    expect(touchNode("thumbs-action-fire").states).toContain("pressed");
    act("#standalone-fire", "act", "hold");
    act("#thumbs-action-fire", "act", "release");
    expect(sampleTouch("touch-fire")).toBe("1.000,0.000:true:true");
    act("#standalone-fire", "act", "release");
    expect(sampleTouch("touch-fire")).toBe("0.000,0.000:false:false");
    expect(touchNode("standalone-fire").states).not.toContain("pressed");

    // A real finger owns its zone while held; semantic release never lifts it.
    const stick = touchNode("thumbs-move").rect;
    const radius = Math.min(stick.width, stick.height) / 2;
    const fingerX = stick.x + stick.width / 2 + radius * 0.8;
    const fingerY = stick.y + stick.height / 2 + radius * 0.6;
    step(`0:touch_move:${fingerX},${fingerY};0.02:touch_start`);
    act("#thumbs-move", "act", "vector", "-1 0");
    expect(sampleTouch("touch-move")).toBe("0.800,-0.600:true:false");
    act("#thumbs-move", "act", "release");
    expect(sampleTouch("touch-move")).toBe("0.800,-0.600:true:false");
    step("0:touch_end");
    expect(sampleTouch("touch-move")).toBe("0.000,0.000:false:false");

    // Disabling, hiding or unmounting clears sources rather than rearming later.
    for (const flag of ["touchDisabled", "touchHidden", "touchMounted"]) {
      act("#thumbs-move", "act", "vector", "1 0");
      act("#thumbs-action-fire", "act", "hold");
      act("#catalogue", "act", flag, flag === "touchMounted" ? "false" : "true");
      expect(sampleTouch("touch-move")).toBe("0.000,0.000:false:false");
      expect(sampleTouch("touch-fire")).toBe("0.000,0.000:false:false");
      if (flag === "touchDisabled") expect(touchNode("thumbs-move").agent ?? []).toEqual([]);
      act("#catalogue", "act", flag, flag === "touchMounted" ? "true" : "false");
      expect(sampleTouch("touch-move")).toBe("0.000,0.000:false:false");
      expect(sampleTouch("touch-fire")).toBe("0.000,0.000:false:false");
    }

    // Remapping and opening a modal do not transfer or resurrect a held source.
    act("#thumbs-move", "act", "vector", "1 0");
    act("#catalogue", "act", "touchRemapped", "true");
    expect(sampleTouch("touch-move")).toBe("0.000,0.000:false:false");
    expect(sampleTouch("touch-remap")).toBe("0.000,0.000:false:false");
    act("#thumbs-move", "act", "vector", "0 1");
    expect(sampleTouch("touch-remap")).toBe("0.000,1.000:true:false");
    act("#catalogue", "act", "touchRemapped", "false");
    expect(sampleTouch("touch-remap")).toBe("0.000,0.000:false:false");
    act("#thumbs-move", "act", "vector", "1 0");
    act("#thumbs-action-fire", "act", "hold");
    act("#catalogue", "act", "touchModal", "true");
    act("button/Close touch barrier", "activate");
    expect(sampleTouch("touch-move")).toBe("0.000,0.000:false:false");
    expect(sampleTouch("touch-fire")).toBe("0.000,0.000:false:false");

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

    // The map's Pick is a sibling of its readable marker subtree, not its ancestor.
    show("map");
    expect(ui().nodes.some((n) => n.name === "Stairs")).toBe(true);
    act("button/Minimap", "activate");
    expect(intent()).toBe("pick");

    // A map is a semantic scope, not a button leaf hiding its markers.
    // An asymmetric point detects swapped axes; ping must not move the camera.
    show("strategy-map");
    const minimap = () => ui().nodes.find((n) => n.id === "strategy-map")!;
    expect(minimap()).toMatchObject({ role: "group", name: "Minimap", agent: ["navigate", "ping"] });
    const mapNames = () => probe("ui", { within: "#strategy-map" }).nodes.map((n: UiNode) => n.name);
    expect(mapNames()).toContain("Your keep");
    expect(mapNames()).not.toContain("East tower");
    act("#strategy-map", "act", "navigate", "0.73 0.18");
    expect(intent()).toBe("navigate:0.73,0.18");
    expect(minimap().value).toBe("Camera 0.73, 0.18; size 0.2 × 0.1");
    act("group/Minimap", "act", "ping", "0.21 0.86");
    expect(intent()).toBe("ping:0.21,0.86");
    expect(minimap().value).toBe("Camera 0.73, 0.18; size 0.2 × 0.1");
    expect(mapNames()).toContain("East tower");
    act("button/Clear map pings", "activate");
    expect(mapNames()).not.toContain("East tower");
    expect(mapNames()).toContain("Your keep");
    const mapBox = minimap().rect;
    step(`0:touch_move:${mapBox.x + mapBox.width * 0.27},${mapBox.y + mapBox.height * 0.61};0.02:touch_start;0.05:touch_end`);
    const [kind, point] = intent()!.split(":");
    expect(kind).toBe("navigate");
    const [x, y] = point!.split(",").map(Number);
    expect(x).toBeCloseTo(0.27, 2);
    expect(y).toBeCloseTo(0.61, 2);
    act("#strategy-map", "act", "navigate", "-2 1.7");
    expect(intent()).toBe("navigate:0,1");
    for (const value of ["", "0.4", "0.4 0.2 0.6", "NaN 0.2", "0.2 Infinity"]) {
      act("#strategy-map", "act", "navigate", value);
      expect(intent()).toBe("navigate:0,1");
    }
    act("button/Cycle map input", "activate");
    expect(minimap().agent).toEqual(["ping"]);
    expect(probe("ui_act", { target: "#strategy-map", action: "act", name: "navigate", value: "0.4 0.6" }).ok).toBe(false);
    act("#strategy-map", "act", "ping", "0.4 0.6");
    expect(intent()).toBe("ping:0.4,0.6");
    act("button/Cycle map input", "activate");
    expect(minimap().agent ?? []).toEqual([]);
    expect(probe("ui_act", { target: "#strategy-map", action: "act", name: "ping", value: "0.4 0.6" }).ok).toBe(false);
    act("button/Cycle map input", "activate");
    act("#strategy-map", "act", "ping", "1.2 -0.3");
    expect(intent()).toBe("ping:1,0");

    // All viewport surfaces share absolute, game-owned pan/zoom semantics.
    // Repeating a pan must not accumulate; asymmetric offsets detect swapped axes.
    for (const page of ["graph", "world-map", "flow-chart"]) {
      show(page);
      const viewport = () => ui().nodes.find((n) => n.id === "viewport")!;
      expect(viewport()).toMatchObject({ role: "group", name: page === "graph" ? "Skill graph" : page === "world-map" ? "Map" : "Story so far", agent: ["pan", "zoom"], value: "Zoom 1; pan 0, 0" });
      const marker = page === "graph" ? "Sword" : page === "world-map" ? "Abbey" : "";
      const before = marker ? ui().nodes.find((n) => n.role === "button" && n.name === marker)!.rect : undefined;
      act("#viewport", "act", "pan", "48 -24");
      expect(intent()).toBe("viewport:48,-24,1");
      act("#viewport", "act", "pan", "48 -24");
      expect(viewport().value).toBe("Zoom 1; pan 48, -24");
      if (before) {
        const after = ui().nodes.find((n) => n.role === "button" && n.name === marker)!.rect;
        expect(after.x - before.x).toBeCloseTo(48, 1);
        expect(after.y - before.y).toBeCloseTo(-24, 1);
      }
      act("#viewport", "act", "zoom", "1.5");
      expect(intent()).toBe("viewport:72,-36,1.5");
      act("#viewport", "act", "zoom", "20");
      expect(viewport().value).toBe("Zoom 2.5; pan 120, -60");
      act("#viewport", "act", "zoom", "-1");
      expect(viewport().value).toBe("Zoom 0.5; pan 24, -12");
      for (const [name, value] of [["pan", "2"], ["pan", "1 NaN"], ["zoom", "Infinity"]]) {
        act("#viewport", "act", name, value);
        expect(viewport().value).toBe("Zoom 0.5; pan 24, -12");
      }
      act("#viewport", "act", "zoom", "1");
      act("#viewport", "act", "pan", "0 0");
      act("#viewport", "focus");
      step("0:key_down:ArrowRight;0.02:key_up:ArrowRight;0.04:key_down:ArrowDown;0.06:key_up:ArrowDown");
      expect(viewport().value).toBe("Zoom 1; pan -32, -32");
      step("0:key_down:Equal;0.02:key_up:Equal");
      expect(viewport().value).toBe("Zoom 1.25; pan -40, -40");
      const box = viewport().rect;
      step(`0:touch_move:${box.x + 5},${box.y + 5};0.02:touch_start;0.04:touch_move:${box.x + 29},${box.y + 17};0.06:touch_end`);
      expect(viewport().value).toBe("Zoom 1.25; pan -16, -28");
      act("#viewport", "act", "zoom", "1");
      act("#viewport", "act", "pan", "0 0");
      step(`0:touch_move:${box.x + 60},${box.y + 50};0.02:touch_start;0.04:touch:1:down:${box.x + 140},${box.y + 50};0.06:touch_move:${box.x + 40},${box.y + 50};0.06:touch:1:move:${box.x + 160},${box.y + 50};0.08:touch_end;0.08:touch:1:up:${box.x + 160},${box.y + 50}`);
      const pinched = (intent() ?? "").slice("viewport:".length).split(",").map(Number);
      expect(pinched[2]).toBeCloseTo(1.5, 3);
      expect(pinched[0]).toBeCloseTo(page === "world-map" ? -50 : box.width / 4 - 50, 1);
      expect(pinched[1]).toBeCloseTo(page === "world-map" ? -25 : box.height / 4 - 25, 1);
      act("#viewport", "act", "zoom", "1.25");
      act("#viewport", "act", "pan", "-16 -28");
      act("button/Toggle viewport", "activate");
      expect(viewport().agent ?? []).toEqual([]);
      expect(viewport().states).toContain("readonly");
      expect(viewport().states).not.toContain("disabled");
      expect(probe("ui_act", { target: "#viewport", action: "act", name: "pan", value: "0 0" }).ok).toBe(false);
      act("#viewport", "focus");
      step("0:key_down:ArrowLeft;0.02:key_up:ArrowLeft");
      expect(viewport().value).toBe("Zoom 1.25; pan -16, -28");
      if (marker) {
        act(`button/${marker}`, "activate");
        expect(intent()).toBe(`pick:${page === "graph" ? "sword" : "abbey"}`);
      }
      act("button/Toggle viewport", "activate");
      act("#viewport", "act", "pan", "0 0");
      expect(viewport().value).toBe("Zoom 1.25; pan 0, 0");
    }

    // One game-owned ratio for agent, keys and drag, in either orientation.
    show("split");
    const split = () => ui().nodes.find((n) => n.id === "inventory-split")!;
    const pane = (name: string) => ui().nodes.find((n) => n.name === name)!.rect;
    expect(split()).toMatchObject({ role: "separator", name: "Inventory split", min: 0, max: 1, now: 0.35, agent: ["set", "increment", "decrement"] });
    act("#inventory-split", "act", "set", "0.73");
    expect(intent()).toBe("resize:0.73");
    expect(split().value).toBe("Start pane 73%; side by side");
    expect(pane("Start pane").width / (pane("Start pane").width + pane("End pane").width)).toBeCloseTo(0.73, 2);
    act("#inventory-split", "act", "decrement");
    expect(intent()).toBe("resize:0.72");
    act("#inventory-split", "focus");
    step("0:key_down:ArrowLeft;0.02:key_up:ArrowLeft");
    expect(intent()).toBe("resize:0.71");
    let divider = split().rect;
    let startPane = pane("Start pane"), endPane = pane("End pane");
    step(`0:touch_move:${divider.x + divider.width / 2},${divider.y + divider.height / 2};0.02:touch_start;0.04:touch_move:${startPane.x + (startPane.width + endPane.width) * 0.27 + divider.width / 2},${divider.y + divider.height / 2};0.06:touch_end`);
    expect(intent()).toBe("resize:0.27");
    act("button/Rotate split", "activate");
    act("#inventory-split", "act", "set", "0.61");
    expect(split().value).toBe("Start pane 61%; stacked");
    expect(pane("Start pane").height / (pane("Start pane").height + pane("End pane").height)).toBeCloseTo(0.61, 2);
    act("#inventory-split", "focus");
    step("0:key_down:ArrowDown;0.02:key_up:ArrowDown");
    expect(intent()).toBe("resize:0.62");
    divider = split().rect;
    startPane = pane("Start pane"); endPane = pane("End pane");
    step(`0:touch_move:${divider.x + divider.width / 2},${divider.y + divider.height / 2};0.02:touch_start;0.04:touch_move:${divider.x + divider.width / 2},${startPane.y + (startPane.height + endPane.height) * 0.19 + divider.height / 2};0.06:touch_end`);
    expect(intent()).toBe("resize:0.19");
    // Probe rectangles are CSS pixels, while pointer handlers and nodeRect
    // share UI input units. A non-default scale catches a mixed-unit query.
    act("#catalogue", "act", "scale", "1.25");
    divider = split().rect;
    startPane = pane("Start pane"); endPane = pane("End pane");
    step(`0:touch_move:${divider.x + divider.width / 2},${divider.y + divider.height / 2};0.02:touch_start;0.04:touch_move:${divider.x + divider.width / 2},${startPane.y + (startPane.height + endPane.height) * 0.37 + divider.height / 2};0.06:touch_end`);
    expect(intent()).toBe("resize:0.37");
    act("#catalogue", "act", "scale", "1");
    act("#inventory-split", "act", "set", "2");
    expect(intent()).toBe("resize:1");
    act("#inventory-split", "act", "set", "-1");
    expect(intent()).toBe("resize:0");
    act("#inventory-split", "act", "set", "NaN");
    expect(intent()).toBe("resize:0");
    act("button/Toggle resize", "activate");
    expect(split().agent ?? []).toEqual([]);
    expect(split().states).toContain("disabled");
    expect(probe("ui_act", { target: "#inventory-split", action: "act", name: "set", value: "0.4" }).ok).toBe(false);
    act("button/Toggle resize", "activate");
    act("#inventory-split", "act", "set", "0.44");
    expect(intent()).toBe("resize:0.44");

    // Semantic activation must not skip a hold-to-confirm duration.
    show("holds");
    expect(ui().nodes.find((n) => n.role === "progressbar" && n.name === "Time remaining")).toMatchObject({ min: 0, max: 100, now: 60 });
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
    for (const [name, result] of [["Hold checkpoint", "button:2"], ["Brace gate", "qte:3"]]) {
      act(`button/${name}`, "activate");
      expect(intent()).not.toBe(result);
      probe("advance", { steps: 45 });
      expect(intent()).toBe(result);
    }
    act("button/Delete save", "activate");
    act("button/Hold checkpoint", "focus");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("qte:3");
    act("button/Delete save", "activate");
    act("#catalogue", "act", "disableHold");
    probe("advance", { steps: 45 });
    expect(intent()).toBe("qte:3");
    expect(probe("ui_act", { target: "button/Delete save", action: "activate" }).ok).toBe(false);
    // A semantic release must not cancel a real key's hold.
    act("button/Hold checkpoint", "focus");
    step("0:key_down:Enter", 12);
    act("button/Hold checkpoint", "release");
    expect(hold("Hold checkpoint").active).toBe(true);
    step("0:key_up:Enter", 2);
    expect(hold("Hold checkpoint").active).toBe(false);
    expect(intent()).toBe("qte:3");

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
    step("0:key_down:Enter;0.02:key_up:Enter");
    expect(intent()).toBe("submit:pilot");
    expect(probe("ui_act", { target: "#notes", action: "act", name: "submit" }).ok).toBe(false);
    act("button/Edit account", "activate");
    expect(field("Account").states).not.toContain("readonly");
    expect(field("Account").actions).toContain("set");
    act("#readonly-field", "set", "", "0042");
    expect([field("Account").value, intent()]).toEqual(["0042", "agent:0042"]);

    // A secondary operation must not silently activate the primary operation.
    show("equipment");
    act("button/Blade", "activate");
    expect(intent()).toBe("choose:weapon");
    act("button/Blade", "act", "unequip");
    expect(intent()).toBe("unequip:weapon");
    act("button/Ring", "act", "unequip");
    expect(intent()).toBe("unequip:ring");

    show("quests");
    act("option/The Bell", "act", "track");
    expect(intent()).toBe("track:bell");
    expect(ui().nodes.find((n) => n.name === "The Bell")?.states).toContain("current");
    expect(ui().nodes.find((n) => n.name === "The Crown")?.states).not.toContain("current");

    show("levels");
    const levels = ui().nodes.filter((n) => n.role === "option");
    const current = levels.find((n) => n.states.includes("current"))!;
    act(`@${current.ref}`, "act", "details");
    expect(intent()).toBe("details:l1");
    const locked = levels.find((n) => n.states.includes("disabled"))!;
    expect(probe("ui_act", { target: `@${locked.ref}`, action: "act", name: "details" }).ok).toBe(false);

    show("cards");
    act("gridcell/Fire", "act", "inspect");
    expect(intent()).toBe("inspect:fire");
    act("gridcell/Fire", "activate");
    expect(intent()).toBe("add:fire");

    show("shop");
    expect(ui().nodes.find((n) => n.name === "Buy ten")?.states).toContain("checked");
    act("radio/Buy one", "activate");
    expect(ui().nodes.find((n) => n.name === "Buy one")?.states).toContain("checked");
    expect(ui().nodes.find((n) => n.name === "Buy ten")?.states).not.toContain("checked");

    show("grid");
    expect(ui().nodes.map(({ role, name }) => ({ role, name }))).toContainEqual({ role: "gridcell", name: "37" });
    act("row/Nyx, 37", "activate");
    expect(intent()).toBe("row:nyx");
    show("table");
    expect(ui().nodes.some((n) => n.role === "columnheader" && n.name === "Team")).toBe(true);
    act("gridcell/Ravens", "activate");
    expect(intent()).toBe("cell:ravens.team");

    expect(probe("commands", { script: "0:quit" }).warnings).toEqual([]);
    expect(await child.exited).toBe(0);
  } finally {
    child.kill();
    await child.exited;
  }
}, 120_000);
