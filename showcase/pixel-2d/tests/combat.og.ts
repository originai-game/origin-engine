// Blows and harm (src/runner.ts, src/foes.ts, src/destruction.ts): a slash
// plays the sprite graph's attack state and returns it to idle, its clip's
// hit frame arms the blade once a swing, the blade knocks a crate and breaks
// it, strikes a slime on its path down, and a slime's touch hurts the
// runner, who flashes and is knocked away.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

const slashes = (from: number, count: number, every: number) =>
  Array.from({ length: count }, (_, i) => [`${(from + i * every).toFixed(2)}:key_down:KeyJ`, `${(from + i * every + 0.05).toFixed(2)}:key_up:KeyJ`]).flat();

test("the blade breaks a crate and fells a slime, and a slime's touch hurts the runner", async () => {
  const run = await runPlaytest({
    runs: 2,
    invariants: ["state:hp>=0", "state:hp<=5", "state:foesDefeated<=3"],
    require: [
      "the runner's sprite graph plays its attack",
      "the slash's hit frame arms the blade",
      "a blow knocks a crate",
      "a crate breaks",
      "a slime is struck",
      "a slime is struck down",
      "a runner is hurt",
      "a burst plays out",
    ],
    commands: [
      "0.05:show:playing",
      // Up to the first crate: a blow knocks it a hop away, the next breaks it.
      "0.3:teleport:hero:10.6,5.2",
      // The first slash: the graph's attack state (5), one hit frame, then idle (0) again, standing.
      "0.5:expect:state:slashesPlaying==0",
      ...slashes(0.6, 1, 0.4),
      "0.75:screenshot:slash.png",
      "0.75:expect:entity:hero:within:0,0,1280,720",
      "0.75:expect:state:slashesPlaying==1",
      "0.95:expect:state:slashHits==1",
      "0.95:expect:state:pose==0",
      ...slashes(1, 2, 0.4),
      "1.75:expect:state:slashHits==3",
      "1.75:expect:state:cratesBroken==1",
      // Facing the first slime as it comes along its path, slashing.
      "1.8:teleport:hero:56.3,5.2",
      ...slashes(1.9, 8, 0.35),
      "4.9:expect:state:foesDefeated>=1",
      "4.9:screenshot:field.png",
      "4.9:expect:entity:hero:within:0,0,1280,720",
      // Stand still in the second slime's way.
      "5:teleport:hero:61,5.2",
      "7.5:expect:state:hp<5",
      "7.6:quit",
    ].join(";"),
    budget: budget("wind", "prepass", "lights-2d", "overlay"),
  });
  expect(run.hashes[0], "two runs of the script end on one hash").toBe(run.hashes[1]);
  // The frames a person looks at: the runner on screen as it slashes with its burst playing (the burst's
  // og.Vfx, slashesPlaying) and on the field, as expect steps.
  run.frame("slash.png", () => {
    expect(run.png("slash.png").width, "the frame is drawn at the run's size").toBe(1280);
  });
  run.frame("field.png", () => {
    expect(run.png("field.png").width, "the frame is drawn at the run's size").toBe(1280);
  });
});
