// The cavern itself (src/level.ts, src/platforms.ts, src/lava.ts,
// src/hangings.ts, src/destruction.ts): the bridge's planks give way under
// the runner and come back, the brambles below sting, the see-saw tips, the
// lever sets the raft going over the lava, the lava throws a runner out,
// the wind carries the vines, the pool keeps its lava on the level's
// tiles, and the rubble is bored, blasted and split.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

const press = (t: number, key: string) => [`${t.toFixed(2)}:key_down:${key}`, `${(t + 0.05).toFixed(2)}:key_up:${key}`];

test("touching the lever button starts the raft and a touch pauses play", async () => {
  const run = await runPlaytest({
    size: "844x390",
    runs: 2,
    commands: [
      "0.05:show:playing",
      "0.3:touch:1:down:400,160", "0.35:touch:1:up:400,160",
      "0.5:teleport:hero:84.2,5.3", "1.2:expect:state:leverOn==0",
      "1.3:touch:1:down:touch-use", "1.4:touch:1:up:touch-use",
      "1.6:expect:state:leverOn==1", "2.4:expect:state:raftX>89",
      "2.5:touch:1:down:touch-pause", "2.55:touch:1:up:804,84",
      "2.9:dump_ui:pause.json", "3:quit",
    ].join(";"),
    require: ["a runner throws the lever", "the lever sets the raft moving"],
    budget: budget("wind", "main", "lights-2d", "metaballs", "overlay"),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  const pause = run.json<{ elements: { id: string; text?: string }[] }>("pause.json").elements;
  expect(pause.some((e) => e.id === "resume")).toBe(true);
  for (const hint of ["jump", "dash", "slash"]) expect(pause.filter((e) => e.text?.toLowerCase() === hint)).toHaveLength(1);
});

test("planks fall and return, brambles and lava hurt, the see-saw tips, the lever moves the raft, the rubble breaks", async () => {
  const run = await runPlaytest({
    runs: 2,
    invariants: ["state:hp>=0", "state:lavaSunk==0"],
    require: [
      "a plank falls",
      "a plank comes back",
      "the brambles sting",
      "a runner tips the see-saw",
      "a runner throws the lever",
      "the lever sets the raft moving",
      "the lava burns a runner",
      "the wind carries the vines",
      "a blade blasts the rubble",
      "the rubble breaks into pieces",
      "a dash bores into the rubble",
      "a bar line pulses the lamps",
    ],
    commands: [
      "0.05:show:playing",
      "0.3:teleport:hero:39.5,5.3",
      "1.4:expect:state:planksFallen>=1",
      "1.6:expect:state:stings>=1",
      "1.7:teleport:hero:52,7.5",
      "2.4:expect:state:tilt>0.2",
      "2.5:teleport:hero:84.2,5.3",
      ...press(2.8, "KeyE"),
      "3.1:expect:state:leverOn==1",
      "3.9:expect:state:raftX>89",
      // The pool, settled in its dip on the level's tiles, keeps every particle.
      "3.9:expect:state:lavaHeld==520",
      "3.95:screenshot:lava.png",
      "3.95:expect:entity:raft/look:within:0,0,1280,720",
      "4:teleport:hero:91,3.4",
      "4.6:expect:state:burns>=1",
      // A dash into the heap's face bores in; blows blast it, and the pieces thrown down split where they lie.
      "4.7:teleport:hero:103.4,5.3",
      "4.9:key_down:KeyD",
      ...press(4.95, "ShiftLeft"),
      "5.4:key_up:KeyD",
      "5.5:expect:state:rubbleBores>=1",
      ...[5.6, 5.95, 6.3, 6.65, 7, 7.35, 7.7, 8.05].flatMap((t) => press(t, "KeyJ")),
      "8.4:expect:state:rubbleBlows>=1",
      "8.4:expect:state:rubblePieces>=1",
      "8.5:get:CavernLevel:level.json",
      "8.6:quit",
    ].join(";"),
    budget: budget("wind", "main", "lights-2d", "metaballs", "overlay"),
  });
  expect(run.hashes[0], "two runs of the script end on one hash").toBe(run.hashes[1]);
  const level = run.json<{ value: { planksFallen: number; planksBack: number } }>("level.json").value;
  expect(level.planksBack, "every plank that came back had fallen").toBeLessThanOrEqual(level.planksFallen);
  // The lava's frame: the raft on screen over the pool (an expect step); lavaHeld holds the pool.
  run.frame("lava.png", () => {
    expect(run.png("lava.png").width, "the frame is drawn at the run's size").toBe(1280);
  });
});
