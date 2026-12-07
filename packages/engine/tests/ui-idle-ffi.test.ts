// Wave 2.2 Track 2D TypeScript contract tests:
// - 120 idle ticks with mounted HUD + stores = 0 UI FFI calls
// - On-demand UiStoreCheckpoint + incremental UiStoreDelta (0 per-tick full serialization)
// - CMD_UI_PATCH_SLICE (0x000B) zero-FFI binary patch fast path
// - Native <Scroll> single-op emission (1 create op, no 6-node TS macro)
// - O(1) depth-bucket signals.ts scheduler (10,000 readers) + bindProp equality guard

import { afterEach, describe, expect, it } from "bun:test";
import type { World } from "@origingame/engine";
import { decodeUiPatch, encodeUiPatchReply } from "../src/generated/ui-wire.ts";
import { CMD_UI_PATCH_SLICE } from "../src/runtime/command-buffer.ts";
import {
  CMD_BUF_OFFSET,
  FH_CMD_COUNT,
  FH_CMD_WRITE_POS,
  FH_FLAGS,
  FH_LAYOUT_REV,
  FH_LOCALE_REV,
  FH_MAGIC_VERSION,
  FH_STORE_RESTORED_REV,
  FH_UI_EVENTS_PENDING,
  FH_VIEWPORT_REV,
  FRAME_FLAG_COMMANDS_ENABLED,
  FRAME_FLAG_IN_SYSTEM,
  FRAME_HEADER_MAGIC_VERSION,
  SHARED_TOTAL_BYTES,
} from "../src/runtime/frame-header.ts";
import { abi, bindHost, boundHost, registeringUi, type HostBinding } from "../src/runtime/host.ts";
import { rt } from "../src/runtime/state.ts";
import { encodeWire } from "../src/runtime/wire.ts";
import { disposeRenderer, ErrorBoundary, mount, readUiState, rendererFor, renderers, Show, useTexture } from "../src/ui/index.ts";
import { UiReactor } from "../src/ui/reactive.ts";
import { bindProp, element, insert, Renderer } from "../src/ui/rt.ts";
import { batch, createMemo, createRenderEffect, createRoot, createSignal } from "../src/ui/signals.ts";

const EMPTY_REPLY = encodeUiPatchReply({ events: [], refusal: "", checkpoint: null });

interface MockCounters {
  uiPatch: number;
  viewport: number;
  layout: number;
  locale: number;
}

function installMockHost(worldId: number): {
  counters: MockCounters;
  words: Uint32Array;
  bytes: Uint8Array;
  view: DataView;
  world: World;
  restore: () => void;
} {
  const prevHost = boundHost();
  const buffer = new ArrayBuffer(SHARED_TOTAL_BYTES);
  const words = new Uint32Array(buffer);
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);
  words[FH_MAGIC_VERSION] = FRAME_HEADER_MAGIC_VERSION;
  words[FH_LOCALE_REV] = 1;
  words[FH_VIEWPORT_REV] = 1;
  words[FH_LAYOUT_REV] = 1;
  words[FH_UI_EVENTS_PENDING] = 0;
  words[FH_STORE_RESTORED_REV] = 0;

  const counters: MockCounters = { uiPatch: 0, viewport: 0, layout: 0, locale: 0 };
  const viewportWire = encodeWire({
    width: 1280,
    height: 720,
    dpr: 1,
    safeArea: { top: 0, right: 0, bottom: 0, left: 0 },
    breakpoint: "desktop",
    hudBand: { x: 0, y: 0, width: 1280, height: 720 },
  });
  const layoutWire = encodeWire({
    id: "default",
    breakpoint: "desktop",
    ultrawide: false,
    hud: { gap: 8, slots: {} },
    screens: {},
  });
  const localeWire = encodeWire({
    requested: "en",
    active: "en",
    direction: "ltr",
    locales: ["en"],
    fonts: [],
    generation: 1,
  });

  const abiImpl: Record<string, (...args: unknown[]) => unknown> = {
    og_engine_ui_patch: () => {
      counters.uiPatch++;
      return EMPTY_REPLY;
    },
    og_ui_viewport: () => {
      counters.viewport++;
      return viewportWire;
    },
    og_ui_layout: () => {
      counters.layout++;
      return layoutWire;
    },
    og_i18n_locale: () => {
      counters.locale++;
      return localeWire;
    },
  };
  const abiProxy = new Proxy(abiImpl, {
    get(target, prop) {
      if (typeof prop === "string" && prop in target) return target[prop];
      return () => undefined;
    },
  });

  const host: HostBinding = {
    name: "test-mock",
    shared: () => ({ buffer, offset: 0 }),
    columns: () => null,
    abi: abiProxy as unknown as HostBinding["abi"],
  };

  rt.sharedWords = new Uint32Array(0);
  bindHost(host);
  const world = { id: worldId } as unknown as World;

  return {
    counters,
    words,
    bytes,
    view,
    world,
    restore: () => {
      disposeRenderer(worldId);
      rt.sharedWords = new Uint32Array(0);
      if (prevHost) bindHost(prevHost);
      else rt.host = null;
    },
  };
}

describe("Track 2D UI & Text v2 contracts", () => {
  let cleanup: (() => void) | null = null;
  afterEach(() => {
    cleanup?.();
    cleanup = null;
  });

  it("executes 120 idle ticks with 0 UI FFI calls when FrameHeader is active", () => {
    const env = installMockHost(9101);
    cleanup = env.restore;

    const hp = createSignal(100);
    const unmount = mount(env.world, () => {
      const root = element("view");
      bindProp(root, "data-hp", () => hp());
      return root;
    }, {});

    const ui = rendererFor(env.world);
    const reactor = new UiReactor((bytes) => env.world ? (rt.host!.abi.og_engine_ui_patch(9101, bytes) as Uint8Array) : EMPTY_REPLY);
    const scope = reactor.scope("hud");
    scope.writable("score", 42);
    reactor.flush();

    // Reset FFI counters after initial mount & first sync.
    env.counters.uiPatch = 0;
    env.counters.viewport = 0;
    env.counters.layout = 0;
    env.counters.locale = 0;

    for (let tick = 0; tick < 120; tick++) {
      readUiState(ui, 9101);
      reactor.flush();
      ui.flush();
    }

    expect(env.counters.uiPatch).toBe(0);
    expect(env.counters.viewport).toBe(0);
    expect(env.counters.layout).toBe(0);
    expect(env.counters.locale).toBe(0);

    // Advancing viewport_rev triggers only og_ui_viewport (not locale or layout).
    env.words[FH_VIEWPORT_REV] = 2;
    readUiState(ui, 9101);
    expect(env.counters.viewport).toBe(1);
    expect(env.counters.locale).toBe(0);
    expect(env.counters.layout).toBe(0);

    // Setting ui_events_pending > 0 wakes ui.flush() immediately.
    env.words[FH_UI_EVENTS_PENDING] = 1;
    ui.flush();
    expect(env.counters.uiPatch).toBe(1);

    unmount();
  });

  it("defers UiStoreCheckpoint to on-demand capture and tracks O(dirty) UiStoreDelta", () => {
    const env = installMockHost(9102);
    cleanup = env.restore;

    let transportCalls = 0;
    const reactor = new UiReactor(() => {
      transportCalls++;
      return EMPTY_REPLY;
    });
    const scope = reactor.scope("game");
    const gold = scope.writable("gold", 10);
    const mana = scope.writable("mana", 50);
    // Clear initial declaration delta.
    expect(reactor.captureDelta()?.upserts.length).toBe(2);
    reactor.flush();
    transportCalls = 0;

    // Write 1 store and run 60 ticks: 0 full checkpoint FFI calls!
    gold.set(25);
    for (let tick = 0; tick < 60; tick++) {
      reactor.flush();
    }
    expect(transportCalls).toBe(0);
    expect(reactor.isDirty).toBe(true);

    // Incremental delta contains only the 1 modified store (`gold`), not `mana`.
    const delta = reactor.captureDelta();
    expect(delta).not.toBeNull();
    expect(delta!.upserts).toEqual([{ scope: "game", id: "gold", value: 25 }]);
    expect(delta!.removes).toEqual([]);
    expect(mana.source.id).toBe("mana");

    // On-demand checkpoint capture (DISPATCH_UI_CHECKPOINT_CAPTURE = 5) pushes full snapshot.
    reactor.pushCheckpoint();
    expect(transportCalls).toBe(1);
    expect(reactor.isDirty).toBe(false);
  });

  it("encodes UI mutations into TickCommandBuffer CMD_UI_PATCH_SLICE (0x000B) with 0 FFI calls", () => {
    const env = installMockHost(9103);
    cleanup = env.restore;

    const scale = createSignal(0.2);
    const unmount = mount(env.world, () => {
      const bar = element("view");
      bindProp(bar, "scaleX", () => scale());
      return bar;
    }, {});

    const ui = rendererFor(env.world);
    env.counters.uiPatch = 0;
    env.words[FH_FLAGS] = FRAME_FLAG_COMMANDS_ENABLED | FRAME_FLAG_IN_SYSTEM;
    env.words[FH_CMD_WRITE_POS] = 0;
    env.words[FH_CMD_COUNT] = 0;

    scale.set(0.75);
    ui.flush();

    expect(env.counters.uiPatch).toBe(0);
    expect(env.words[FH_CMD_COUNT]).toBe(1);
    expect(env.words[FH_CMD_WRITE_POS]).toBeGreaterThan(0);
    const opcode = env.view.getUint16(CMD_BUF_OFFSET, true);
    expect(opcode).toBe(CMD_UI_PATCH_SLICE);

    unmount();
  });

  it("emits native <Scroll> as a single create op without the 6-node TS macro", () => {
    const sent: ReturnType<typeof decodeUiPatch>[] = [];
    const world = { id: 9104 } as unknown as World;
    const ui = new Renderer((bytes) => {
      sent.push(decodeUiPatch(bytes));
      return EMPTY_REPLY;
    }, world);

    const sc = ui.element("scroll");
    ui.setClass(sc, "w-64 h-40");
    ui.setProp(sc, "contentClass", "flex-col gap-2");
    ui.setProp(sc, "scrollbar", "false");
    const child = ui.element("view");
    ui.insert(sc.id, child, null);
    ui.flush();

    const ops = sent[0]!.ops;
    const creates = ops.filter((o) => o.op === "create");
    expect(creates).toHaveLength(2);
    expect(creates[0]).toEqual({ op: "create", id: sc.id, tag: "scroll" });
    expect(creates[1]).toEqual({ op: "create", id: child.id, tag: "view" });
    expect(ops).toContainEqual({ op: "setProp", id: sc.id, name: "contentClass", value: "flex-col gap-2" });
    expect(ops).toContainEqual({ op: "setProp", id: sc.id, name: "scrollbar", value: "false" });
    expect(ops).toContainEqual({ op: "insert", parent: sc.id, child: child.id, before: 0xffff_ffff });
  });

  it("propagates 10,000 signals in O(1) depth buckets and guards bindProp equality", () => {
    // 1. O(1) depth-bucket propagation test
    const dispose = createRoot((d) => {
      const rootSig = createSignal(0);
      const mid = createMemo(() => rootSig() * 2);
      let leafRuns = 0;
      for (let i = 0; i < 10_000; i++) {
        createRenderEffect(() => {
          void mid();
          leafRuns++;
        });
      }
      leafRuns = 0;
      const t0 = performance.now();
      batch(() => rootSig.set(1));
      const elapsed = performance.now() - t0;
      expect(leafRuns).toBe(10_000);
      expect(elapsed).toBeLessThan(250);
      return d;
    });
    dispose();

    // 2. bindProp equality guard skips redundant style/classList/primitive writes
    const sent: ReturnType<typeof decodeUiPatch>[] = [];
    const world = { id: 9105 } as unknown as World;
    const ui = new Renderer((bytes) => {
      sent.push(decodeUiPatch(bytes));
      return EMPTY_REPLY;
    }, world);
    const trigger = createSignal(0);
    const stop = createRoot((d) => {
      const node = ui.element("view");
      bindProp(node, "style", () => {
        void trigger();
        return { opacity: 0.5, width: "100%" };
      });
      bindProp(node, "classList", () => {
        void trigger();
        return { active: true, hidden: false };
      });
      return d;
    });
    ui.flush();
    sent.length = 0;

    // Trigger re-evaluation with fresh but shallow-equal objects -> 0 ops!
    trigger.set(1);
    trigger.set(2);
    expect(ui.pending).toBe(false);
    stop();
  });

  it("ErrorBoundary fallback preserves 0-arg reactive children like Show", () => {
    const worldId = 9106;
    const { world, restore } = installMockHost(worldId);
    const patches: ReturnType<typeof decodeUiPatch>[] = [];
    renderers.set(
      worldId,
      new Renderer((bytes) => {
        patches.push(decodeUiPatch(bytes));
        return EMPTY_REPLY;
      }, world),
    );
    const fbVisible = createSignal(false);
    const unmount = mount(
      world,
      () =>
        ErrorBoundary({
          fallback: Show({
            get when() {
              return fbVisible();
            },
            children: () => {
              const t = element("text");
              insert(t, "FALLBACK READY");
              return t;
            },
          }),
          children: () => {
            throw new Error("boom");
          },
        }),
      {},
    );
    try {
      const initialTexts = patches
        .flatMap((p) => p.ops)
        .filter((op) => op.op === "createText")
        .map((op) => op.text);
      expect(initialTexts).not.toContain("FALLBACK READY");

      patches.length = 0;
      fbVisible.set(true);
      rendererFor(world).flush();
      const toggledTexts = patches
        .flatMap((p) => p.ops)
        .filter((op) => op.op === "createText")
        .map((op) => op.text);
      expect(toggledTexts).toContain("FALLBACK READY");
    } finally {
      unmount();
      disposeRenderer(worldId);
      restore();
    }
  });

  it("allows og_load_texture during GameDesc.ui registration and resolves string src on Image and View.frame", () => {
    const worldId = 9107;
    const prevHost = boundHost();
    const { world, restore } = installMockHost(worldId);
    const loaded: string[] = [];
    const current = boundHost()!;
    const mockAbi = current.abi as unknown as Record<string, (...args: unknown[]) => unknown>;
    mockAbi.og_load_texture = (_w: unknown, path: unknown) => {
      loaded.push(String(path));
      return encodeWire({ ok: true, value: loaded.length * 10 });
    };
    const patches: ReturnType<typeof decodeUiPatch>[] = [];
    renderers.set(
      worldId,
      new Renderer((bytes) => {
        patches.push(decodeUiPatch(bytes));
        return EMPTY_REPLY;
      }, world),
    );
    try {
      const regErrors: string[] = [];
      let unmount!: () => void;
      registeringUi(regErrors, () => {
        // Direct og_load_texture inside GameDesc.ui registration must be allowed.
        const raw = abi().og_load_texture(worldId, "ui/direct");
        expect(raw).toBeInstanceOf(Uint8Array);
        unmount = mount(
          world,
          () => {
            const directHandle = useTexture("ui/hook");
            expect(directHandle).toBe(20);
            const img = element("image");
            bindProp(img, "src", () => "ui/badge");
            const box = element("view");
            bindProp(box, "frame", () => ({ src: "ui/panel", slice: 16 }));
            return [img, box];
          },
          {},
        );
      });
      expect(regErrors).toEqual([]);
      expect(loaded).toEqual(["ui/direct", "ui/hook", "ui/badge", "ui/panel"]);
      const setProps = patches.flatMap((p) => p.ops).filter((op) => op.op === "setProp");
      expect(setProps).toContainEqual({ op: "setProp", id: expect.any(Number), name: "src", value: "30" });
      const frameProp = setProps.find((op) => op.name === "frame");
      expect(frameProp).toBeDefined();
      expect(JSON.parse(frameProp!.value).src).toBe(40);
      unmount();
    } finally {
      disposeRenderer(worldId);
      if (prevHost) bindHost(prevHost);
      else restore();
    }
  });
});
