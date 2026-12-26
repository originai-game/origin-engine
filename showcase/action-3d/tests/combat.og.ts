// The duel's blows as numbers: slash, backslash and heavy chain twice
// (the moves started, two bits each), four blows fell the revenant and it
// dies once; a knife into the fallen body strikes it for nothing; a roll
// pressed in a slash's active frames is refused and one in its recovery cuts
// it; a roll through the axe's blow takes nothing inside its i-frames.
import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { OPEN, tap } from "./support.ts";

const ALWAYS = ["state:foeDeaths<=1", "state:foeBlows<=4", "entity:revenant-0:og.Health.value>=0", "entity:knight:og.Health.value>=0"];

/** Slash, backslash, heavy from `at` seconds. */
const combo = (at: number) => [...tap(at, "KeyJ", 0.08), ...tap(at + 0.45, "KeyJ", 0.08), ...tap(at + 1.05, "KeyK", 0.08)];

describe("combat", () => {
  test("combos chain, the revenant dies once, the dead take nothing, a roll cuts only in the cancel window", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant takes damage", "the revenant dies"],
      commands: timeline([
        ...OPEN,
        ...combo(1.6),
        ...combo(4.3), // after the flinch the revenant's first cleave leaves (it lands at tick 233)
        [6.40, "expect:state:moves==3705"], // 1 | 2 << 2 | 3 << 4 | 1 << 6 | 2 << 8 | 3 << 10
        // The first combo closes the distance and only its heavy reaches (48); the second lands 24, 30 and the killing 48.
        [6.40, "expect:state:foeBlows==4"],
        [6.40, "expect:state:foeDealt==150"],
        [6.40, "expect:state:foeStruck==4"],
        [6.40, "expect:state:foeDeaths==1"],
        [6.40, "expect:state:foesAlive==0"],
        ...tap(6.8, "KeyR"), // a knife into the fallen revenant
        [7.15, "expect:state:foeStruck==5"],
        [7.15, "expect:state:foeBlows==4"],
        [7.15, "expect:state:foeDealt==150"],
        ...tap(7.2, "KeyJ"), // a slash (tick 432)
        ...tap(7.53, "Space"), // its active frames: refused
        ...tap(7.8, "Space"), // its recovery, inside the cancel window: cut
        [8.00, "expect:state:moves==7801"], // ... | 1 << 12
        [8.00, "expect:state:rollsRefused==1"],
        [8.00, "expect:state:rolls==1"],
        [8.00, "expect:state:rollCuts==1"],
        [8.00, "expect:state:swingIdle==1"],
        [8.00, "expect:state:foeDeaths==1"],
        [8.05, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });

  test("a roll through the axe takes nothing inside its i-frames", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant strikes", "a strike inside its target's i-frames takes nothing"],
      commands: timeline([
        ...OPEN,
        // First cleave starts at tick 216 and winds up for 40 ticks.
        ...tap(4.18, "Space"),
        [4.70, "expect:state:shrugged==1"],
        [4.70, "expect:state:heroHp==150"],
        [4.70, "expect:state:rolls==1"],
        [4.75, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });
});
