// The duel's blows as numbers: slash, backslash and heavy chain twice
// (the moves started, two bits each), three blows take 120 and the revenant
// dies once; a knife into the fallen body strikes it for nothing; a roll
// pressed in a slash's active frames is refused and one in its recovery cuts
// it; a roll through the axe's blow takes nothing inside its i-frames.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, script, tap } from "./support.ts";

const ALWAYS = ["state:foeDeaths<=1", "state:foeBlows<=3", "entity:revenant-0:og.Health.value>=0", "entity:knight:og.Health.value>=0"];

/** Slash, backslash, heavy from `at` seconds. */
const combo = (at: number) => [...tap(at, "KeyJ", 0.08), ...tap(at + 0.45, "KeyJ", 0.08), ...tap(at + 1.05, "KeyK", 0.08)];

describe("combat", () => {
  test("combos chain, the revenant dies once, the dead take nothing, a roll cuts only in the cancel window", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant takes damage", "the revenant dies"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        ...combo(1.6),
        ...combo(4.0),
        "6.40:expect:state:moves==3449", // 1 | 2 << 2 | 3 << 4 | 1 << 6 | 2 << 8 | 3 << 10
        "6.40:expect:state:foeBlows==3",
        "6.40:expect:state:foeDealt==120",
        "6.40:expect:state:foeDeaths==1",
        "6.40:expect:state:foesAlive==0",
        ...tap(6.8, "KeyR"), // a knife into the fallen revenant
        "7.15:expect:state:foeStruck==4",
        "7.15:expect:state:foeBlows==3",
        ...tap(7.2, "KeyJ"), // a slash (tick 432)
        ...tap(7.53, "Space"), // its active frames: refused
        ...tap(7.8, "Space"), // its recovery, inside the cancel window: cut
        "8.00:expect:state:moves==7545", // ... | 1 << 12
        "8.00:expect:state:rollsRefused==1",
        "8.00:expect:state:rolls==1",
        "8.00:expect:state:rollCuts==1",
        "8.00:expect:state:swingIdle==1",
        "8.00:expect:state:foeDeaths==1",
        "8.05:quit",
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
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        // The revenant's second strike lands at about 7.2 s: the roll starts just before it.
        ...tap(7.08, "Space"),
        "7.60:expect:state:shrugged==1",
        "7.60:expect:state:heroHp==150",
        "7.60:expect:state:rolls==1",
        "7.65:quit",
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });
});
