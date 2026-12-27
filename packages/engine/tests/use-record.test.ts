// Track 3D contract tests for useRecord / useResource v2 (RFC-06 §3.4.2):
// - Entity-name lookup (`useRecord("player", Health)`) + numeric Entity + reactive accessor
// - Deferred spawn pickup (returns undefined cleanly before entity spawns, picks up on spawn)
// - Zero system permission pollution (skips initial read while inside a system execution frame)
// - O(1) FrameHeader.world_change_rev@0xA8 guard (0 FFI reads on idle ticks)

import { afterEach, describe, expect, it } from "bun:test";
import type { AnyComponent, AnyResource, Entity, World } from "@origingame/engine";
import { encodeUiPatchReply } from "../src/generated/ui-wire.ts";
import {
  FH_FLAGS,
  FH_LOCALE_REV,
  FH_MAGIC_VERSION,
  FH_VIEWPORT_REV,
  FH_WORLD_CHANGE_REV,
  FRAME_FLAG_IN_SYSTEM,
  FRAME_HEADER_MAGIC_VERSION,
  SHARED_TOTAL_BYTES,
} from "../src/runtime/frame-header.ts";
import { bindHost, boundHost, type HostBinding } from "../src/runtime/host.ts";
import { rt } from "../src/runtime/state.ts";
import { encodeWire } from "../src/runtime/wire.ts";
import { disposeRenderer, mount, rendererFor, useClock, useRecord, useResource } from "../src/ui/index.ts";
import { bindProp, cond, each, element, insert, type UiNode } from "../src/ui/rt.ts";
import { createEffect, createRenderEffect, createSignal } from "../src/ui/signals.ts";

const EMPTY_REPLY = encodeUiPatchReply({ events: [], refusal: "", checkpoint: null });

interface HealthData {
  readonly value: number;
  readonly max: number;
}

interface Row { readonly id: string }
type Rows = readonly Row[];

interface ScoreData {
  readonly points: number;
  readonly combo: number;
}

const Health = { name: "test.Health" } as unknown as AnyComponent;
const Score = { name: "test.Score" } as unknown as AnyResource;

interface MockEnv {
  words: Uint32Array;
  world: World;
  entitiesByName: Map<string, Entity>;
  components: Map<string, unknown>;
  resources: Map<string, Record<string, unknown>>;
  reads: { find: number; get: number; resource: number };
  /** A tick boundary; `undrawn` when another tick of the same frame follows. */
  tickTo: (tick: number, undrawn?: boolean) => void;
  restore: () => void;
}

function createMockEnv(worldId: number): MockEnv {
  const prevHost = boundHost();
  const prevRunning = rt.running;
  const buffer = new ArrayBuffer(SHARED_TOTAL_BYTES);
  const words = new Uint32Array(buffer);
  words[FH_MAGIC_VERSION] = FRAME_HEADER_MAGIC_VERSION;
  words[FH_LOCALE_REV] = 1;
  words[FH_VIEWPORT_REV] = 1;
  words[FH_WORLD_CHANGE_REV] = 0;

  const viewportWire = encodeWire({
    width: 1280, height: 720, dpr: 1,
    safeArea: { top: 0, right: 0, bottom: 0, left: 0 },
    breakpoint: "desktop",
    hudBand: { x: 0, y: 0, width: 1280, height: 720 },
  });
  const localeWire = encodeWire({
    requested: "en", active: "en", direction: "ltr",
    locales: ["en"], fonts: [], generation: 1,
  });

  const abiImpl: Record<string, (...args: unknown[]) => unknown> = {
    og_engine_ui_patch: () => EMPTY_REPLY,
    og_ui_viewport: () => viewportWire,
    og_i18n_locale: () => localeWire,
  };
  const abiProxy = new Proxy(abiImpl, {
    get(target, prop) {
      if (typeof prop === "string" && prop in target) return target[prop];
      return () => undefined;
    },
  });

  const host: HostBinding = {
    name: "use-record-mock",
    shared: () => ({ buffer, offset: 0 }),
    columns: () => null,
    abi: abiProxy as unknown as HostBinding["abi"],
  };
  rt.sharedWords = new Uint32Array(0);
  bindHost(host);

  const entitiesByName = new Map<string, Entity>();
  const components = new Map<string, unknown>();
  const resources = new Map<string, Record<string, unknown>>();
  const reads = { find: 0, get: 0, resource: 0 };

  const world = {
    id: worldId,
    find(name: string): Entity | null {
      reads.find++;
      return entitiesByName.get(name) ?? null;
    },
    get(entity: Entity, component: AnyComponent) {
      reads.get++;
      const key = `${String(entity)}:${component.name}`;
      if (!components.has(key)) return { ok: false, reason: "missing" };
      return { ok: true, value: components.get(key) };
    },
    resource(resource: AnyResource) {
      reads.resource++;
      const data = resources.get(resource.name);
      if (!data) return { ok: false, reason: "missing" };
      return { ok: true, value: data };
    },
  } as unknown as World;

  return {
    words,
    world,
    entitiesByName,
    components,
    resources,
    reads,
    tickTo(tick, undrawn = false) {
      rendererFor(world).boundary({ tick, dt: 1 / 60 }, undrawn);
    },
    restore() {
      disposeRenderer(worldId);
      rt.running = prevRunning;
      rt.sharedWords = new Uint32Array(0);
      if (prevHost) bindHost(prevHost);
      else rt.host = null;
    },
  };
}

describe("useRecord / useResource v2", () => {
  let cleanup: (() => void) | null = null;
  afterEach(() => {
    cleanup?.();
    cleanup = null;
  });

  it("resolves entity by name, waits cleanly for deferred spawn, and skips idle ticks with 0 FFI reads", () => {
    const env = createMockEnv(9201);
    cleanup = env.restore;

    const observed: Array<HealthData | undefined> = [];
    const unmount = mount(env.world, () => {
      const hp = useRecord("player", Health);
      createRenderEffect(() => {
        observed.push(hp() as HealthData | undefined);
      });
      const root = element("view");
      bindProp(root, "data-hp", () => (hp() as HealthData | undefined)?.value ?? -1);
      return root;
    }, {});

    // Frame 0: entity "player" has not spawned yet -> undefined, no crash.
    expect(observed).toEqual([undefined]);
    expect(env.reads.find).toBe(1);
    expect(env.reads.get).toBe(0);

    // Run 60 idle ticks with unchanged world_change_rev (0): 0 FFI reads!
    env.reads.find = 0;
    env.reads.get = 0;
    for (let tick = 1; tick <= 60; tick++) {
      env.tickTo(tick);
    }
    expect(env.reads.find).toBe(0);
    expect(env.reads.get).toBe(0);

    // Tick 61: "player" spawns with Health -> world_change_rev advances to 1.
    const playerEntity = 42 as unknown as Entity;
    env.entitiesByName.set("player", playerEntity);
    env.components.set("42:test.Health", { value: 100, max: 100 });
    env.words[FH_WORLD_CHANGE_REV] = 1;
    env.tickTo(61);

    expect(env.reads.find).toBe(1);
    expect(env.reads.get).toBe(1);
    expect(observed.at(-1)).toEqual({ value: 100, max: 100 });

    // Run 120 more idle ticks with unchanged world_change_rev (1): 0 FFI reads!
    env.reads.find = 0;
    env.reads.get = 0;
    for (let tick = 62; tick <= 181; tick++) {
      env.tickTo(tick);
    }
    expect(env.reads.find).toBe(0);
    expect(env.reads.get).toBe(0);

    // Tick 182: player takes damage -> world_change_rev advances to 2.
    env.components.set("42:test.Health", { value: 75, max: 100 });
    env.words[FH_WORLD_CHANGE_REV] = 2;
    env.tickTo(182);

    expect(env.reads.find).toBe(1);
    expect(env.reads.get).toBe(1);
    expect(observed.at(-1)).toEqual({ value: 75, max: 100 });

    unmount();
  });

  it("defers initial read when mounted inside a system (zero system permission pollution)", () => {
    const env = createMockEnv(9202);
    cleanup = env.restore;

    const hero = 7 as unknown as Entity;
    env.entitiesByName.set("hero", hero);
    env.components.set("7:test.Health", { value: 80, max: 100 });
    env.resources.set("test.Score", { points: 500, combo: 3 });

    // Simulate mounting while inside a system execution frame (both rt.running and FrameHeader flag).
    rt.running = { system: { name: "spawnUi", reads: new Set(), writes: new Set() } as never, tick: 0 };
    env.words[FH_FLAGS] = FRAME_FLAG_IN_SYSTEM;

    let lastHealth: HealthData | undefined;
    let lastScore: ScoreData | undefined;
    const unmount = mount(env.world, () => {
      const hp = useRecord("hero", Health);
      const score = useResource(Score);
      createRenderEffect(() => {
        lastHealth = hp() as HealthData | undefined;
        lastScore = score() as ScoreData | undefined;
      });
      return element("view");
    }, {});

    // Zero FFI reads happened during the system mount!
    expect(env.reads.find).toBe(0);
    expect(env.reads.get).toBe(0);
    expect(env.reads.resource).toBe(0);
    expect(lastHealth).toBeUndefined();
    expect(lastScore).toBeUndefined();

    // System finishes; at the first tick boundary outside every system, both hooks populate.
    rt.running = null;
    env.words[FH_FLAGS] = 0;
    env.tickTo(1);

    expect(env.reads.find).toBe(1);
    expect(env.reads.get).toBe(1);
    expect(env.reads.resource).toBe(1);
    expect(lastHealth).toEqual({ value: 80, max: 100 });
    expect(lastScore).toEqual({ points: 500, combo: 3 });

    // Subsequent 60 idle ticks with unchanged world_change_rev perform 0 FFI reads for both hooks.
    env.reads.find = 0;
    env.reads.get = 0;
    env.reads.resource = 0;
    for (let tick = 2; tick <= 61; tick++) {
      env.tickTo(tick);
    }
    expect(env.reads.find).toBe(0);
    expect(env.reads.get).toBe(0);
    expect(env.reads.resource).toBe(0);

    unmount();
  });

  it("re-reads immediately when a reactive entity target accessor switches targets even if world_change_rev is unchanged", () => {
    const env = createMockEnv(9203);
    cleanup = env.restore;

    const e1 = 10 as unknown as Entity;
    const e2 = 20 as unknown as Entity;
    env.entitiesByName.set("player", e1);
    env.entitiesByName.set("boss", e2);
    env.components.set("10:test.Health", { value: 90, max: 100 });
    env.components.set("20:test.Health", { value: 450, max: 500 });
    env.words[FH_WORLD_CHANGE_REV] = 5;

    const target = createSignal<Entity | string | null>("player");
    let current: HealthData | undefined;
    const unmount = mount(env.world, () => {
      const hp = useRecord(target, Health);
      createRenderEffect(() => {
        current = hp() as HealthData | undefined;
      });
      return element("view");
    }, {});

    expect(current).toEqual({ value: 90, max: 100 });

    // Switch reactive target to "boss" while world_change_rev stays 5.
    target.set("boss");
    expect(current).toEqual({ value: 450, max: 500 });

    // Switch reactive target to numeric Entity handle directly.
    target.set(e1);
    expect(current).toEqual({ value: 90, max: 100 });

    // Switch to null -> returns undefined with 0 FFI reads.
    env.reads.find = 0;
    env.reads.get = 0;
    target.set(null);
    expect(current).toBeUndefined();
    expect(env.reads.find).toBe(0);
    expect(env.reads.get).toBe(0);

    unmount();
  });

  it("reads the world once for a frame of several ticks, on the boundary that draws it", () => {
    const env = createMockEnv(9205);
    cleanup = env.restore;
    env.entitiesByName.set("hero", 7 as unknown as Entity);
    const hurt = (value: number) => {
      env.components.set("7:test.Health", { value, max: 100 });
      env.words[FH_WORLD_CHANGE_REV]!++;
    };
    hurt(100);
    const drawn: unknown[] = [];
    let hp!: () => HealthData | undefined;
    const unmount = mount(env.world, () => {
      hp = useRecord("hero", Health) as typeof hp;
      createRenderEffect(() => { drawn.push(hp()?.value); });
      return element("view");
    }, {});
    drawn.length = 0;
    env.reads.get = 0;

    hurt(90); env.tickTo(1, true);
    hurt(80); env.tickTo(2, true);
    hurt(70); env.tickTo(3, false);
    expect(drawn).toEqual([70]);
    expect(env.reads.get).toBe(1);

    // The boundary after the last tick waits too; the next frame's first has
    // the same tick, and draws what waited.
    hurt(60); env.tickTo(4, true);
    expect(drawn).toEqual([70]);
    env.tickTo(4, false);
    expect(drawn).toEqual([70, 60]);

    // What a handler reads between ticks is the last boundary's.
    hurt(50); env.tickTo(5, true);
    expect(hp()?.value).toBe(50);
    unmount();
  });

  it("gives an effect every tick of such a frame", () => {
    const env = createMockEnv(9206);
    cleanup = env.restore;
    env.entitiesByName.set("hero", 7 as unknown as Entity);
    const values: (number | undefined)[] = [], ticks: number[] = [];
    const unmount = mount(env.world, () => {
      const hp = useRecord("hero", Health) as () => HealthData | undefined;
      const clock = useClock();
      createEffect(() => { values.push(hp()?.value); });
      createEffect(() => { ticks.push(clock().tick); });
      return element("view");
    }, {});
    values.length = ticks.length = 0;
    for (const [tick, value] of [90, 95, 80].entries()) {
      env.components.set("7:test.Health", { value, max: 100 });
      env.words[FH_WORLD_CHANGE_REV]!++;
      env.tickTo(tick + 1, tick < 2);
    }
    expect(values).toEqual([90, 95, 80]);
    expect(ticks).toEqual([1, 2, 3]);
    unmount();
  });

  for (const [under, branch] of [
    ["a Show", (rows: () => Rows, body: (row: () => Row) => UiNode) => cond(() => rows().length > 0, () => body(() => rows()[0]!))],
    ["a For's row", (rows: () => Rows, body: (row: () => Row) => UiNode) => each(rows, (_row, index) => body(() => rows()[index()]!))],
  ] as const) {
    it(`runs no effect under ${under} that such a frame's tick took away`, () => {
      const env = createMockEnv(9207);
      cleanup = env.restore;
      env.entitiesByName.set("hero", 7 as unknown as Entity);
      const rows = (...ids: string[]) => {
        env.components.set("7:test.Health", ids.map((id) => ({ id })));
        env.words[FH_WORLD_CHANGE_REV]!++;
      };
      rows("a");
      const seen: string[] = [];
      const unmount = mount(env.world, () => {
        const list = useRecord("hero", Health) as unknown as () => Rows;
        const clock = useClock();
        const root = element("view");
        insert(root, branch(list, (row) => {
          createEffect(() => { clock(); seen.push(row().id); });
          return element("view");
        }));
        return root;
      }, {});
      expect(seen).toEqual(["a"]);
      rows(); env.tickTo(1, true);
      rows("b"); env.tickTo(2, false);
      expect(seen).toEqual(["a", "b"]);
      unmount();
    });
  }
});
