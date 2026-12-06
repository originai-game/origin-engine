// Ashfall Keep's gameplay facts (state:<fact>, src/game.ts `facts`), played
// through the game: the duel and the hunt, the knight's combo, roll, stamina
// and bleed from the keyboard, and the yard's crates, winch and plate
// (`drill:<place>` stands the revenants down and puts the knight there).
// The game's og.assert sites hold on every tick of every run: stamina is its
// pool less the bleed's stacks, at most 3 of them; a footfall marker of the
// clip weighing most of its layer is dominant and at most one a tick sounds;
// the plate's contents are in entity order; no crate's chunk falls through
// the flags. The duel replays to one hash within the frame budget (an L4 at
// 1280x720).
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

/** A run may draw its frames on the CPU. */
const SLOW = 900_000;

const at = (t: number, checks: string[]) => checks.map((c) => `${t}:expect:state:${c}`);
const tap = (t: number, key: string) => `${t}:key_down:${key};${(t + 0.05).toFixed(2)}:key_up:${key}`;
/** Steps in time order, steps at one time as written. */
const script = (steps: string[]) =>
  steps
    .join(";")
    .split(";")
    .map((step, i) => ({ step, i, t: Number(step.split(":")[0]) }))
    .sort((a, b) => a.t - b.t || a.i - b.i)
    .map((s) => s.step)
    .join(";");

test("the duel lands its blows, fells the three revenants and their ragdolls settle, in budget", async () => {
  const run = await runPlaytest({
    runs: 2,
    size: "1280x720",
    budget: { frameMs: { p95: 16.7 } },
    // A swing strikes each target once, however many ticks its blade sweeps through it.
    invariants: ["state:dups==0"],
    require: ["the knight's blade lands", "a footfall of the lighter clip fires too"],
    commands: script([
      "0:shell_show:playing",
      "0:duel",
      "0.1:invariant:state:health>=1",
      // The moments the screens are shot at (project.ts).
      ...at(4.4, ["firstHit==259", "firstStruck==174"]),
      ...at(5.3, ["firstHeavy==312"]),
      ...at(7.4, ["firstDodge==407"]),
      ...at(10.6, ["firstKill==625"]),
      ...at(18, [
        "kills==3", "standing==0", "hits>=6", "heavyHits>=3", "hitStops>=6", "dodges>=1",
        // A body at rest lies on the cobbles: its hips within 40 cm of them.
        "settled==3", "restHeight<=40",
        // Blended locomotion fires the footfalls of every clip it weighs; one a tick is dominant.
        "markers>=12", "dominantSteps>=6", "dominantSteps<=11",
      ]),
      "18.05:quit",
    ]),
  });
  expect(run.hashes).toHaveLength(2);
  expect(run.hashes[1]).toBe(run.hashes[0]);
}, SLOW);

test("the revenants wake, hunt the standing knight across the navmesh and strike him", async () => {
  await runPlaytest({
    commands: script([
      "0:shell_show:playing",
      ...at(8, ["roars==3", "reached>=2", "strikes>=2", "playerHits>=1", "health<=150"]),
      "8.05:quit",
    ]),
  });
}, SLOW);

test("a revenant's blow bleeds the knight's stamina, three stacks at most", async () => {
  await runPlaytest({
    commands: script([
      "0:shell_show:playing",
      ...at(4, ["bleed==0", "stamina==100"]),
      // Each blow stacks a bleed (10 of the pool each); past the third the stacks hold at 3.
      ...at(11, ["playerHits>=4", "bleed==3", "stamina<=70"]),
      "11.05:quit",
    ]),
  });
}, SLOW);

test("the knight runs, swings and rolls from the keyboard", async () => {
  await runPlaytest({
    commands: script([
      "0:shell_show:playing",
      "0.1:key_down:KeyW",
      "1.6:key_up:KeyW",
      tap(1.7, "KeyJ"),
      tap(2.5, "KeyL"),
      ...at(3.3, ["steps>=2", "swings==1", "dodges==1"]),
      "3.35:quit",
    ]),
  });
}, SLOW);

test("slash, backslash and charged slash chain inside their links; a roll is refused in the active frames and cuts the recovery", async () => {
  const run = await runPlaytest({
    runs: 1,
    commands: script([
      "0:shell_show:playing",
      tap(0.5, "KeyJ"), // the slash
      tap(0.9, "KeyJ"), // the backslash, inside the slash's link
      tap(1.4, "KeyJ"), // the charged slash, inside the backslash's
      tap(1.9, "KeyL"), // its active frames: refused
      tap(2.4, "KeyL"), // its recovery: the roll cuts it
      ...at(2.9, ["seq==57", "starts==3", "refused==1", "dodges==1"]), // 1 | 2 << 2 | 3 << 4
      "2.95:quit",
    ]),
  });
  expect(run.hashes[1]).toBe(run.hashes[0]);
}, SLOW);

test("a roll spends a charge and stamina; one more before a charge is back is refused, and a recharged charge rolls", async () => {
  await runPlaytest({
    commands: script([
      "0:shell_show:playing",
      tap(0.5, "KeyL"), // roll 1 (tick 30): its charge is back at tick 120
      tap(1.2, "KeyL"), // roll 2
      tap(1.92, "KeyL"), // no charge: refused
      ...at(1.98, ["dodges==2", "spent==1", "rollCharges==0", "stamina<=75"]),
      tap(2.2, "KeyL"), // the first charge is back
      ...at(2.5, ["dodges==3", "spent==1"]),
      "2.55:quit",
    ]),
  });
}, SLOW);

test("a roll into a revenant's blow carries the knight through it on its i-frames", async () => {
  await runPlaytest({
    commands: script([
      "0:shell_show:playing",
      tap(6.75, "KeyL"), // as the first blow falls on the standing knight
      ...at(8, ["dodges==1", "shrugged>=1"]),
      "8.05:quit",
    ]),
  });
}, SLOW);

test("the winch raises the portcullis on a full hold, not a short one", async () => {
  const run = await runPlaytest({
    runs: 1,
    require: ["the knight uses something"],
    invariants: ["state:used<=1"],
    commands: script([
      "0:shell_show:playing",
      "0.2:drill:winch",
      ...at(0.4, ["focus==1"]),
      "0.5:key_down:KeyE", // 24 ticks of a 45-tick hold
      "0.9:key_up:KeyE",
      ...at(1, ["gateOpen==0", "progress==0", "used==0"]),
      "1.1:key_down:KeyE", // the whole hold
      "2:key_up:KeyE",
      ...at(2.1, ["gateOpen==1", "used==1"]),
      ...at(4, ["gateRaised==1"]),
      "4.05:quit",
    ]),
  });
  expect(run.hashes[1]).toBe(run.hashes[0]);
}, SLOW);

test("a barrel carried and thrown onto the plate holds it down", async () => {
  await runPlaytest({
    require: ["something lies on the plate"],
    commands: script([
      "0:shell_show:playing",
      "0.2:drill:barrels",
      ...at(0.4, ["focus==2", "plateOn==0"]),
      tap(0.5, "KeyE"), // lifted
      ...at(0.8, ["holding==1"]),
      tap(1, "KeyS"), // turned to the plate
      tap(1.6, "KeyE"), // thrown
      ...at(1.8, ["holding==0"]),
      ...at(4, ["plateOn==1", "onPlate==1"]),
      "4.05:quit",
    ]),
  });
}, SLOW);

test("a slash splits the crates it meets, once a swing however many chunks it cuts", async () => {
  const run = await runPlaytest({
    runs: 1,
    require: ["a crate splits"],
    invariants: ["state:dups==0"],
    commands: script([
      "0:shell_show:playing",
      "0.2:drill:crates",
      tap(0.5, "KeyJ"),
      ...at(1.1, ["cratesBroken==2", "propHits==2", "chunks>0"]),
      ...at(3, ["cratesBroken==2", "propHits==2"]),
      "3.05:quit",
    ]),
  });
  expect(run.hashes[1]).toBe(run.hashes[0]);
}, SLOW);
