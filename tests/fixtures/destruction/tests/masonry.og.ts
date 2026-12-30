import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

describe("destruction", () => {
  test("a weakened deck holds an empty span and a car over the pier, but fails under the same car at the edge", async () => {
    for (const [x, result] of [[0, "deckHealth==0.5"], [2.2, "deckHealth==0"]] as const) {
      const run = await runPlaytest({ commands: [
        "wait:0.1;deck;wait:0.2;weaken;wait:0.5;expect:state:deckHealth==0.5",
        `park:${x};wait:2;expect:state:${result};quit`,
      ].join(";") });
      expect(run.quit).toBe(true);
    }
  });

  test("an intact deck holds the parked car and fails identically after reloading under load", async () => {
    const hashes = [];
    for (const restore of [false, true]) {
      const run = await runPlaytest({ commands: [
        "wait:0.1;deck;wait:0.2;park:2.2;wait:0.7",
        ...(restore ? ["reload"] : []),
        "wait:0.3;expect:state:deckHealth==1;weaken;wait:2;expect:state:deckHealth==0;expect:state:carHeight<2;quit",
      ].join(";") });
      expect(run.quit).toBe(true);
      hashes.push(run.hashes[0]);
    }
    expect(hashes[1]).toBe(hashes[0]);
  });

  test("a wall, a pillar and a pane break on their beats, scatter sound grains, and stay above the floor", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:wallHealth>=0", "state:pillarHealth>=0", "state:masonryBlows<=1"],
      require: ["the brick wall breaks", "the cast pillar breaks", "the ward-glass shatters", "a heavy blow breaks the masonry"],
      commands: [
        "wait:0.2;expect:state:wallHealth==1",
        "expect:state:pillarHealth==1",
        "expect:state:paneIntact>0",
        "wait:0.1;quake:-4.5:-8.35",
        "wait:0.3;blow:cast-pillar",
        "wait:0.4;hurl:ward-glass",
        "wait:1.2;expect:state:wallHealth<1",
        "expect:state:pillarHealth<1",
        "expect:state:wallAnchored>0",
        "expect:state:pillarAnchored>0",
        "expect:state:paneIntact==0",
        "expect:state:quakes==1",
        "expect:state:masonryBlows==1",
        "expect:state:rubbleGrains>=12",
        "expect:state:shardGrains>=6",
        "wait:0.05;quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });

  // Bricks take 400 N·s unhurt. A block of 30 t bears down with 30,000 × 9.81 / 60 = 4,905 N·s a tick on the few under it, and meets them at no speed; dropped a metre it lands with 30,000 × √(2 × 9.81) = 133,000.
  test.each([["set down on", 0, "wallHealth==1"], ["dropped on", 1, "wallHealth<1"]] as const)("a block %s a wall", async (_how, height, after) => {
    const run = await runPlaytest({
      commands: ["wait:0.2;expect:state:wallHealth==1", `wait:0.1;load:${height}`, `wait:0.9;expect:state:${after}`, "wait:0.05;quit"].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
  });
});
