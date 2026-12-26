// Emberwood Cavern's 1280x720 vertical slice and sole GPU-budgeted playtest:
// title art, running the meadow, throwing the lava lever, kindling the shrine,
// and waking and breaking the cavern guardian.
import { expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

const press = (t: number, key: string): At[] => [[t, `key_down:${key}`], [t + 0.05, `key_up:${key}`]];
const slashes = (from: number, count: number, every: number) =>
  Array.from({ length: count }, (_, i) => press(from + i * every, "KeyJ")).flat();

test("Emberwood Cavern vertical slice: title, meadow, lava raft, shrine, and guardian arena", async () => {
  const frames = ["title.png", "meadow.png", "lava.png", "shrine.png", "arena.png"] as const;
  const run = await runPlaytest({
    size: "1280x720",
    runs: 2,
    invariants: ["state:hp>=0", "state:lavaSunk==0", "state:guardianHp>=0"],
    require: [
      "a runner picks up an ember",
      "a runner throws the lever",
      "a runner kindles the shrine",
      "the plate wakes the guardian",
      "the guardian breaks and the door opens",
    ],
    commands: timeline([
      [0.25, "screenshot:title.png"],
      [0.35, "show:playing"],
      // Run across the meadow collecting embers.
      [0.5, "key_down:KeyD"],
      [1.8, "key_up:KeyD"],
      [1.85, "expect:state:embers>=1"],
      [1.9, "screenshot:meadow.png"],
      // Throw the lever beside the molten lava pool so the raft glides across.
      [2.0, "teleport:hero:84.2,5.3"],
      ...press(2.3, "KeyE"),
      [2.6, "expect:state:leverOn==1"],
      [3.3, "expect:state:raftX>89"],
      [3.35, "screenshot:lava.png"],
      // Kindle the shrine beside the lava pool.
      [3.45, "teleport:hero:99.2,5.3"],
      [3.85, "expect:state:kindled==1"],
      [3.85, "screenshot:shrine.png"],
      // Wake and defeat the cavern guardian in its arena.
      [3.95, "teleport:hero:112,5.3"],
      [4.25, "expect:state:guardian==1"],
      [4.35, "teleport:hero:130.4,5.3"],
      ...press(4.5, "KeyA"),
      ...slashes(4.7, 16, 0.3),
      [9.6, "expect:state:guardian==3"],
      [9.6, "expect:state:doorOpen==1"],
      [9.6, "screenshot:arena.png"],
      [9.7, "quit"],
    ]),
    budget: budget("wind", "main", "lights-2d", "metaballs", "overlay"),
  });
  expect(run.quit, "the slice reached quit").toBe(true);
  expect(run.hashes[0], "the slice is deterministic on replay").toBe(run.hashes[1]);
  run.frame([...frames], () => {
    for (const f of frames) {
      const { width, height } = run.png(f);
      expect([width, height], `${f} is 1280x720`).toEqual([1280, 720]);
    }
  });
});
