import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

describe("destruction", () => {
  test("a wall, a pillar and a pane break on their beats, scatter sound grains, and stay above the floor", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:wallHealth>=0", "state:pillarHealth>=0", "state:masonryBlows<=1"],
      require: ["the brick wall breaks", "the cast pillar breaks", "the ward-glass shatters", "a heavy blow breaks the masonry"],
      commands: [
        "0.20:expect:state:wallHealth==1",
        "0.20:expect:state:pillarHealth==1",
        "0.20:expect:state:paneIntact>0",
        "0.30:quake:-4.5:-8.35",
        "0.60:blow:cast-pillar",
        "1.00:hurl:ward-glass",
        "2.20:expect:state:wallHealth<1",
        "2.20:expect:state:pillarHealth<1",
        "2.20:expect:state:wallAnchored>0",
        "2.20:expect:state:pillarAnchored>0",
        "2.20:expect:state:paneIntact==0",
        "2.20:expect:state:quakes==1",
        "2.20:expect:state:masonryBlows==1",
        "2.20:expect:state:rubbleGrains>=12",
        "2.20:expect:state:shardGrains>=6",
        "2.25:quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });
});
