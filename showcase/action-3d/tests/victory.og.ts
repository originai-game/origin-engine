import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";
import { drawn, type DrawnDump } from "./support.ts";

const ALWAYS = ["entity:knight:og.Transform.position.y>-1", "state:achievements<=2"];

/** Win at `kill` seconds, then walk from the courtyard into the Ash Gate; `early` checks at half a second, `last` at the end. */
function winAndLeave(kill: number, early: readonly string[], last: readonly string[]): string {
  const at = (dt: number) => kill + dt;
  return timeline([
    [0.05, "show:playing"],
    [0.30, "key_down:Enter"],
    [0.38, "key_up:Enter"],
    ...early.map((step): At => [0.5, step]),
    [at(0), "kill"],
    [at(0.3), "expect:state:victoryStage==1"],
    [at(0.3), "expect:state:platformAnswers>=1"],
    [at(0.3), "expect:state:achievements==2"],
    // The finisher's slow motion, then the gate opens.
    [at(2), "dump_ui:won.json"],
    [at(3.5), "expect:state:victoryStage==2"],
    [at(3.5), "dump_drawn:gate.json"],
    [at(3.5), "screenshot:gate.png"],
    // The gate's glow swells from 18 once it opens.
    [at(3.6), "expect:entity:ash-gate-glow:og.PointLight.intensity>18"],
    [at(3.6), "teleport:knight:0,0.02,-6"],
    [at(3.6), "set:knight.Hero.facing=3.1416"],
    [at(3.6), "set:knight.og.OrbitCamera.azimuth=0"],
    [at(3.7), "key_down:KeyW"],
    [at(5.2), "key_up:KeyW"],
    [at(5.4), "expect:state:victoryStage==3"],
    [at(5.6), "expect:state:scene==base/scenes/gate"],
    ...last.map((step): At => [at(5.6), step]),
    // The first Enter ends the telling, the second fights again.
    [at(5.7), "key_down:Enter"],
    [at(5.75), "key_up:Enter"],
    [at(5.95), "dump_ui:reckoning.json"],
    [at(5.95), "expect:state:victoryStage==3"],
    [at(6), "key_down:Enter"],
    [at(6.05), "key_up:Enter"],
    [at(6.3), "expect:state:victoryStage==0"],
    [at(6.4), "quit"],
  ]);
}

interface UiDump {
  elements: { text?: string }[];
}

describe("the warden slain", () => {
  test("the duel's time reaches the leaderboard and is the best the next time, and the knight walks through the Ash Gate", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant dies", "the platform takes the duel's record", "the knight cheers", "the knight passes the Ash Gate"],
      store: "keep",
      platform: { player: { name: "Ser Test" } },
      // The first duel lasts 42 ticks from the intro's skip to the killing blow.
      commands: winAndLeave(1, [], ["expect:state:duelTicks==42", "expect:state:bestTicks==42"]),
      // Relaunched, the record is read back, and a slower win keeps it.
      then: [{ commands: winAndLeave(2, ["expect:state:bestTicks==42"], ["expect:state:duelTicks==102", "expect:state:bestTicks==42"]) }],
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.then.length).toBe(1);
    const won = run.json<UiDump>("won.json").elements.map((e) => e.text ?? "");
    expect(won, "the victory banner").toContain("COURTYARD CLEARED");
    const reckoning = run.json<UiDump>("reckoning.json").elements.map((e) => e.text ?? "");
    expect(reckoning, "the time, counted to its end by the skip").toContain("0:00.70");
    expect(reckoning, "the record").toContain("Best 0.70s");
    run.frame("gate.png", () => {
      const { width, height } = run.pixels("gate.png");
      expect(width).toBeGreaterThan(height);
      expect(drawn(run.json<DrawnDump>("gate.json")), "the open gate is in the shot").toContain("ash-gate-arch");
    });
  });
});
