// People and animals in one scene on og.motion's shared family runtime.
// The simulation: goals cut by game logic at their ticks, and a replay
// ends on the same world. The presentation (with a renderer): feet reach
// the step, a cut mid-walk carries the pose on without a jump, a masked
// layer shows and blends out, every trained clip plays (one put on
// another family's skeleton), and far agents are drawn less often while
// every model still steps each tick.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { CUT_FELINE, CUT_HUMAN } from "../src/main.ts";
import { type Dump, FELINE, HUMAN, TICKS, at, goal, presented } from "./presented.ts";

test("humans and animals share the runtime in one scene", async () => {
  const commands = TICKS.map((t) => `${at(t)}:dump_motion:t${t}.json`);
  commands.push(`${at(CUT_FELINE + 10)}:dump_motion:pounce.json`, "9.5:dump_motion:end.json", "9.5:screenshot:crowd.png", "9.6:quit");
  const run = await runPlaytest({
    size: "960x540",
    runs: 2,
    commands: commands.sort((a, b) => parseFloat(a) - parseFloat(b)).join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(new Set(run.hashes).size, "a replay ends on the same world").toBe(1);
  const d = (t: number) => run.json<Dump>(`t${t}.json`);
  // Game logic decides by tick, whatever is drawn.
  expect(goal(d(CUT_HUMAN + 1), HUMAN).goal, "the human is cut into its clip mid-walk").toBe("play");
  expect(goal(d(CUT_HUMAN - 1), HUMAN).goal).toBe("walkTo");
  expect(goal(run.json<Dump>("pounce.json"), FELINE).goal, "the feline is cut into its pounce").toBe("play");
  run.frame("crowd.png", () => presented((f) => run.json<Dump>(f)));
});
