// Swept volumes and the marks a knife picks: a knife is thinner than a tick
// of its flight, so only its sweep meets a banner's cloth, and every knife
// thrown at one crosses it; the sword's volume meets each target (the stone
// of the east wall) once a swing, in every swing; of the marks in range one
// stands in sight and one behind a corner column, nearest first.
import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { OPEN, tap } from "./support.ts";

interface Get<T> {
  value: T;
}

describe("blades", () => {
  test("knives sweep through the banner in sight; the banner behind the corner column is hidden", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:repeats==0", "state:bannerHits<=$knivesThrown"],
      require: ["a knife is thrown", "a knife's sweep alone meets a banner"],
      commands: timeline([
        ...OPEN,
        // The revenant far off; the knight near the NW corner where column-0 hides war-banner-2 and war-banner-0 is in sight.
        [0.40, "teleport:revenant-0:8,0.02,8"],
        [0.40, "teleport:knight:-8.4,0.02,-10.0"],
        [0.40, "set:knight.Hero.facing=2.0"],
        ...tap(0.6, "KeyR"),
        ...tap(1.0, "KeyR"),
        ...tap(1.4, "KeyR"),
        [2.00, "expect:state:knivesThrown==3"],
        [2.00, "expect:state:marksSeen==1"],
        [2.00, "expect:state:marksHidden==1"],
        [2.00, "expect:state:knifeAimed==war-banner-0"],
        [2.00, "expect:state:bannerHits==3"],
        [2.00, "expect:state:knifeSweeps==3"],
        [2.05, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });

  test("the sword meets the wall's stone once a swing, in every swing", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:repeats==0", "state:swordOnFoe<=$swings"],
      require: ["the sword rings on stone"],
      commands: timeline([
        ...OPEN,
        [0.40, "teleport:revenant-0:-8,0.02,8"],
        [0.40, "teleport:knight:10.9,0.02,0"],
        [0.40, "set:knight.Hero.facing=1.5708"],
        ...tap(0.6, "KeyJ", 0.08),
        ...tap(1.05, "KeyJ", 0.08),
        ...tap(1.65, "KeyK", 0.08),
        [3.00, "expect:state:swings==3"],
        [3.00, "expect:state:moves==57"],
        [3.00, "get:wall-east.Struck:wall.json"],
        [3.00, "expect:state:swordOnStone==3"],
        [3.00, "get:strike/stone.og.ContactResponse:answer.json"],
        [3.00, "get:strike/stone.og.AudioEvent:sound.json"],
        [3.05, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    // Struck in each of the three swings, and once in each.
    const wall = run.json<Get<{ swing: number; hits: number }>>("wall.json").value;
    expect(wall.hits, "the wall is struck once a swing, in every swing").toBe(3);
    expect(wall.swing, "the last swing that struck it (stored plus one) is the third").toBe(3 + 1);
    // The stone answers each strike with one burst of sparks and one ring.
    const answer = run.json<Get<{ answered: number; effects: number }>>("answer.json").value;
    expect([answer.answered, answer.effects]).toEqual([3, 3]);
    expect(run.json<Get<{ played: number }>>("sound.json").value.played).toBe(3);
  });
});
