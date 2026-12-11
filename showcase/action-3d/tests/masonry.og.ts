// The courtyard's masonry on fixed beats: an overhead's blast at the brick
// wall's foot leaves its piers, a heavy blow at the cast pillar drops its top
// onto its stump, a hurled stone shatters the ward-glass. Each is seen to
// break, and the game's og.assert sites hold on every tick: no chunk falls
// through the flagstones.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, script, tap } from "./support.ts";

describe("masonry", () => {
  test("a wall, a pillar and a pane break on their beats and nothing falls through the flagstones", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:wallHealth>=0", "state:pillarHealth>=0", "state:masonryBlows<=1"],
      require: ["the brick wall breaks", "the cast pillar breaks", "the ward-glass shatters", "a heavy blow breaks the masonry"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        // The revenant far off; the knight a step north of the pillar, facing it.
        "0.40:teleport:revenant-0:-8,0.02,8",
        "0.40:teleport:knight:6,0.02,5.6",
        "0.40:set:knight.Hero.facing=0",
        "0.90:expect:state:wallHealth==1",
        "0.90:expect:state:pillarHealth==1",
        "0.90:expect:state:paneIntact>0",
        // An overhead's blast at the wall's foot.
        "1.00:quake:-4.5:-8.35",
        // The heavy blow (it lands about 0.7 s after the key).
        ...tap(1.1, "KeyK", 0.08),
        // A stone from the battlements through the pane.
        "2.00:hurl:ward-glass",
        // The wall is down to its piers, the pillar to its stump, the pane to shards:
        // their foundations hold (the solver's remaining bond area is not pinned).
        "2.90:expect:state:wallHealth<1",
        "2.90:expect:state:pillarHealth<1",
        "2.90:expect:state:wallAnchored>0",
        "2.90:expect:state:pillarAnchored>0",
        "2.90:expect:state:paneIntact==0",
        "2.90:expect:state:quakes==1",
        "2.90:expect:state:masonryBlows==1",
        // Each break was heard as its pieces landing: rubble for the wall and the pillar, shards for the pane.
        "2.90:expect:state:rubbleGrains>=12",
        "2.90:expect:state:shardGrains>=6",
        "3.00:screenshot:masonry.png",
        "3.05:quit",
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });
});
