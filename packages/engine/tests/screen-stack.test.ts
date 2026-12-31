import { expect, test } from "bun:test";
import { defineResource, og, u32 } from "@origingame/engine";
import { defineScreenStack } from "../src/ui/layout/screen-stack.ts";
import { defineSettings } from "../src/ui/layout/settings.ts";
import { loadNativeHost } from "../src/node/index.ts";
import { createEngine, type GameToken } from "../src/runtime.ts";

test("a screen hold masks slow motion, including a change of speed under pause", () => {
  loadNativeHost();
  const stack = defineScreenStack({
    id: "race", state: "session", initial: "race",
    screens: { race: { world: "run", above: "hold" }, pause: {}, results: { world: "run" } },
  });
  const game = og.game({ states: stack.states, systems: [stack.router], start: stack.start });
  const result = createEngine(game as unknown as GameToken);
  if (!result.ok) throw new Error(result.reason);
  const engine = result.value;
  const { world } = engine;
  const speed = () => {
    expect(engine.advance(1).ok).toBeTrue();
    const time = world.resource(og.Time);
    if (!time.ok) throw new Error(time.reason);
    return time.value.scale;
  };
  try {
    stack.setRunScale(world, 0.25);
    stack.push(world, "pause");
    expect(speed()).toBe(0);
    stack.back(world, "race");
    expect(speed()).toBe(0.25);
    stack.go(world, "results");
    expect(speed()).toBe(0.25);
    stack.go(world, "pause");
    stack.setRunScale(world, 1);
    expect(speed()).toBe(0);
    stack.go(world, "race");
    expect(speed()).toBe(1);
  } finally {
    engine.destroy();
  }
});

test("the HUD follows the screens: live in play and under a wheel, still under a map that holds the world, gone under a menu", () => {
  const stack = defineScreenStack({
    id: "ui", state: "session", initial: "title",
    screens: {
      title: { world: "run" }, playing: { world: "run", above: "hold", hud: true },
      wheel: { world: "run" }, map: {}, paused: { hud: false }, settings: {},
    },
  });
  expect(stack.hud(["title"])).toBe("hidden");
  expect(stack.hud(["playing"])).toBe("live");
  expect(stack.hud(["playing", "wheel"])).toBe("live");
  expect(stack.hud(["playing", "map"])).toBe("still");
  expect(stack.hud(["playing", "paused"])).toBe("hidden");
  expect(stack.hud(["playing", "paused", "settings"])).toBe("hidden");
});

test("a held wheel stays while its key is down and closes when the release was never seen", () => {
  loadNativeHost();
  const stack = defineScreenStack({
    id: "ui", state: "session", initial: "playing",
    screens: { playing: { world: "run", maps: ["play"] }, wheel: { world: "run", open: { action: "wheel", from: "playing", hold: true } } },
  });
  const game = og.game({
    states: stack.states, systems: [stack.router],
    start: (world) => {
      const defined = og.input.defineAction(world, { name: "wheel", actionMap: "play", bindings: [{ control: "KeyQ" }] });
      if (!defined.ok) throw new Error(defined.reason);
      stack.start(world);
    },
  });
  const result = createEngine(game as unknown as GameToken);
  if (!result.ok) throw new Error(result.reason);
  const engine = result.value;
  const { world } = engine;
  const after = (ticks: number) => {
    expect(engine.advance(ticks).ok).toBeTrue();
    return stack.top(world);
  };
  try {
    expect(after(2)).toBe("playing");
    engine.probe.input({ kind: "key", key: "KeyQ", action: "down" } as never);
    expect(after(2)).toBe("wheel");
    expect(after(30)).toBe("wheel");
    engine.probe.input({ kind: "key", key: "KeyQ", action: "up" } as never);
    expect(after(2)).toBe("playing");
    // As a loaded save leaves it: the wheel is up and nothing holds its key.
    stack.push(world, "wheel");
    expect(after(2)).toBe("playing");
  } finally {
    engine.destroy();
  }
});

test("the pause key closes a bag that keeps the action map it was opened from, and only opens the pause menu over play", () => {
  loadNativeHost();
  const stack = defineScreenStack({
    id: "ui", state: "session", initial: "playing", pause: { from: "playing", open: "paused" },
    screens: {
      playing: { world: "run", above: "hold", maps: ["session", "play"] },
      bag: { maps: ["session"], open: { action: "bag", from: "playing" } },
      paused: { maps: ["session"] },
    },
  });
  const game = og.game({
    states: stack.states, systems: [stack.router],
    start: (world) => {
      const defined = og.input.defineAction(world, { name: "bag", actionMap: "session", bindings: [{ control: "Tab" }] });
      if (!defined.ok) throw new Error(defined.reason);
      stack.start(world);
    },
  });
  const result = createEngine(game as unknown as GameToken);
  if (!result.ok) throw new Error(result.reason);
  const engine = result.value;
  const tap = (key: string) => {
    for (const action of ["down", "up"]) {
      engine.probe.input({ kind: "key", key, action } as never);
      expect(engine.advance(2).ok).toBeTrue();
    }
    return stack.top(engine.world);
  };
  try {
    expect(tap("Tab")).toBe("bag");
    expect(tap("Escape")).toBe("playing");
    expect(tap("Escape")).toBe("paused");
    // The pause menu says itself what its back does (`Screen.onBack`).
    expect(tap("Escape")).toBe("paused");
  } finally {
    engine.destroy();
  }
});

test("a screen's camera frames the scene while it is up, blending in a world that runs and cutting in one that is held", () => {
  loadNativeHost();
  const stack = defineScreenStack({
    id: "ui", state: "session", initial: "title",
    screens: { title: { world: "run", camera: "cam/title" }, playing: { world: "run", above: "hold" }, bench: { camera: "cam/bench" }, help: {} },
  });
  const must = <T>(r: { ok: true; value: T } | { ok: false; reason: string }): T => {
    if (!r.ok) throw new Error(r.reason);
    return r.value;
  };
  const game = og.game({
    states: stack.states, systems: [stack.router],
    start: (world) => {
      for (const name of ["cam/title", "cam/bench", "cam/finisher"]) must(world.insert(must(world.spawn({ name })), og.VirtualCamera, { enabled: false }));
      stack.start(world);
    },
  });
  const engine = must(createEngine(game as unknown as GameToken));
  const { world } = engine;
  const brain = () => must(world.resource(og.CameraBrain));
  const solo = () => {
    expect(engine.advance(2).ok).toBeTrue();
    return world.nameOf(brain().solo) ?? "";
  };
  try {
    expect(solo()).toBe("cam/title");
    expect(brain().soloBlend).toBe(-1);
    stack.go(world, "playing");
    expect(solo()).toBe("");
    // A shot the game holds itself stays its own.
    brain().solo = world.find("cam/finisher")!;
    expect(solo()).toBe("cam/finisher");
    stack.push(world, "bench");
    expect(solo()).toBe("cam/bench");
    expect(brain().soloBlend).toBe(0);
    // A screen over it that names no camera leaves it framed.
    stack.push(world, "help");
    expect(solo()).toBe("cam/bench");
    stack.go(world, "playing");
    expect(solo()).toBe("");
  } finally {
    engine.destroy();
  }
});

test("a new game puts the world back and shows play, and the player's settings outlive it", () => {
  loadNativeHost();
  const Score = defineResource("Score", { points: u32(0) });
  const stack = defineScreenStack({
    id: "ui", state: "session", initial: "title",
    screens: { title: { world: "run", maps: ["menu"] }, playing: { world: "run", above: "hold", maps: ["session"] }, paused: { maps: ["menu"] }, result: {} },
    pause: { from: "playing", open: "paused" },
  });
  const settings = defineSettings({ own: { shake: 1 } });
  const game = og.game({
    states: stack.states, resources: [Score], systems: [stack.router, settings.system],
    start: (world) => {
      stack.start(world);
      const saved = world.saveCheckpoint("start");
      if (!saved.ok) throw new Error(saved.reason);
    },
  });
  const result = createEngine(game as unknown as GameToken);
  if (!result.ok) throw new Error(result.reason);
  const engine = result.value;
  const { world } = engine;
  const points = () => {
    const score = world.resource(Score);
    if (!score.ok) throw new Error(score.reason);
    return score.value;
  };
  const heard = () => {
    const audio = world.resource(og.Audio);
    if (!audio.ok) throw new Error(audio.reason);
    return [audio.value.master, audio.value.music, audio.value.sfx, audio.value.ui, og.ui.theme(world).textScale, og.ui.theme(world).reducedMotion];
  };
  try {
    expect(engine.advance(5).ok).toBeTrue();
    settings.set(world, { volume: 0.5, music: 0.25, effects: 0.75, textScale: 1.25, reducedMotion: true, language: "zh-CN", shake: 0 });
    for (const from of ["title", "result"] as const) {
      stack.go(world, from);
      points().points = 7;
      expect(engine.advance(5).ok).toBeTrue();
      stack.request(world, "restart", "playing");
      expect(engine.advance(5).ok).toBeTrue();
      expect([stack.top(world), points().points]).toEqual(["playing", 0]);
      expect(heard()).toEqual([0.5, 0.25, 0.75, 0.75, 1.25, true]);
      expect(og.i18n.locale(world).requested).toBe("zh-CN");
      expect(settings.get(world).shake).toBe(0);
      engine.probe.input({ kind: "key", key: "Escape", action: "down" } as never);
      expect(engine.advance(2).ok).toBeTrue();
      engine.probe.input({ kind: "key", key: "Escape", action: "up" } as never);
      expect(stack.top(world)).toBe("paused");
    }
    settings.reset(world);
    expect(engine.advance(2).ok).toBeTrue();
    expect(heard()).toEqual([1, 1, 1, 1, 1, false]);
    expect(og.i18n.locale(world).requested).toBe("");
  } finally {
    engine.destroy();
  }
});
