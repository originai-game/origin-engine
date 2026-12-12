import { expect, test } from "bun:test";
import { og } from "@origingame/engine";
import { defineScreenStack } from "../src/ui/layout/screen-stack.ts";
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
