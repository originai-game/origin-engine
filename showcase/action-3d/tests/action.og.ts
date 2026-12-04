// Ashfall Keep's gameplay facts (state:<fact>, src/game.ts `facts`): the duel
// lands its blows and fells all three revenants into ragdolls that come to
// rest on the cobbles; the revenants wake, walk the navmesh to the knight and
// strike him; the knight answers the keyboard; and the duel replays to one
// hash within the frame budget (an L4 at 1280x720).
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

/** A run may draw its frames on the CPU. */
const SLOW = 900_000;

const at = (t: number, checks: string[]) => checks.map((c) => `${t}:expect:state:${c}`);

test("the duel lands its blows, fells the three revenants and their ragdolls settle, in budget", async () => {
  const run = await runPlaytest({
    runs: 2,
    size: "1280x720",
    budget: { frameMs: { p95: 16.7 } },
    commands: [
      "0:shell_show:playing",
      "0:duel",
      "0.1:invariant:state:health>=1",
      // The moments the screens are shot at (project.ts).
      ...at(4.4, ["firstHit==259", "firstStruck==174"]),
      ...at(5.3, ["firstHeavy==312"]),
      ...at(7.4, ["firstDodge==439"]),
      ...at(10.1, ["firstKill==598"]),
      ...at(18, [
        "kills==3", "standing==0", "hits>=6", "heavyHits>=3", "hitStops>=6", "dodges>=1",
        // A body at rest lies on the cobbles: its hips within 40 cm of them.
        "settled==3", "restHeight<=40",
      ]),
      "18.05:quit",
    ].join(";"),
  });
  expect(run.hashes).toHaveLength(2);
  expect(run.hashes[1]).toBe(run.hashes[0]);
}, SLOW);

test("the revenants wake, hunt the standing knight across the navmesh and strike him", async () => {
  await runPlaytest({
    commands: [
      "0:shell_show:playing",
      ...at(8, ["roars==3", "reached>=2", "strikes>=2", "playerHits>=1", "health<=150"]),
      "8.05:quit",
    ].join(";"),
  });
}, SLOW);

test("the knight runs, swings and rolls from the keyboard", async () => {
  const tap = (t: number, key: string) => `${t}:key_down:${key};${(t + 0.05).toFixed(2)}:key_up:${key}`;
  await runPlaytest({
    commands: [
      "0:shell_show:playing",
      "0.1:key_down:KeyW",
      "1.6:key_up:KeyW",
      tap(1.7, "KeyJ"),
      tap(2.5, "KeyL"),
      ...at(3.3, ["steps>=2", "swings==1", "dodges==1"]),
      "3.35:quit",
    ].join(";"),
  });
}, SLOW);
