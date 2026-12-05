// Emberwood played (docs/ci.md, the showcase step). The attract route runs
// the whole slice with no input: it jumps the brambles' pit on the bridge,
// bursts the three slimes, gathers the embers, wakes the shrine, blasts the
// rockfall and breaks the guardian, unhurt, and two runs end on one world
// hash; its frames hold a 60 fps p95 at 1280x720 on the release GPU. The
// keys then take the hero over: holding down on the one-way bridge drops it
// into the brambles.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

/** A run may draw its frames on the CPU. */
const SLOW = 900_000;

test("the attract route clears the slice unhurt, in budget, and replays to one hash", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: [
      "hero jumped", "ember taken", "slime struck", "slime burst", "shrine woke",
      "guardian woke", "guardian slammed", "guardian struck", "guardian broken",
    ],
    invariants: ["state:hurt==0"],
    budget: { frameMs: { p95: 16.7 } },
    commands: [
      // Over the pit on the bridge's deck, not in the brambles.
      "7:expect:state:x>46",
      "16:expect:state:kills==3",
      "18.5:expect:state:shrine==1",
      "34:expect:state:won==1",
      "34:expect:state:guardianHp==0",
      "34:expect:state:embers>=10",
      "34:expect:state:demo==1",
      "34.1:quit",
    ].join(";"),
  });
  expect(run.hashes).toHaveLength(2);
  expect(run.hashes[1]).toBe(run.hashes[0]);
}, SLOW);

test("a key takes the hero, and down drops it through the bridge into the brambles", async () => {
  const run = await runPlaytest({
    require: ["player took the hero", "hero jumped", "brambles", "hero hurt"],
    commands: [
      "0.5:key_down:KeyD", "0.6:expect:state:demo==0",
      "3:key_down:Space", "3.3:key_up:Space",
      // On the bridge over the pit: let go of D and hold S.
      "5.2:key_up:KeyD", "5.2:key_down:KeyS", "6:key_up:KeyS",
      "6.5:expect:state:hurt==1", "6.5:expect:state:respawns==1", "6.5:expect:state:x<34",
      "6.6:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);
