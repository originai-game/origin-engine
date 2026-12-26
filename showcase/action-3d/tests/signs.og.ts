// The knight's four signs as numbers. Against the revenant: Yrden's circle
// (2.6 m about where it was cast) snares it to 0.45 of its pace and strikes
// it for 5 every 45 ticks, Igni's cone burns it for 22 and sets it alight,
// Aard staggers it and shoves it back down the blast, and Quen takes the
// revenant's blow whole and breaks. Alone in the courtyard: a sign cast at
// nothing touches nothing, each recharges on its own clock, Quen runs its
// 480 ticks unbroken and Aard throws the barrel in its path.
import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";
import { SIGN_CAST_TICKS } from "../lib/moves.ts";
import { OPEN, drawn, tap, type DrawnDump } from "./support.ts";

/** A sign loosed on the tick of `at` seconds: its key goes down the cast time before, half a tick early so the press lands on that tick. */
function sign(at: number, key: string): At[] {
  const down = Math.round(at * 60) - SIGN_CAST_TICKS - 0.5;
  return [[Number((down / 60).toFixed(4)), `key_down:${key}`], [Number(((down + 3) / 60).toFixed(4)), `key_up:${key}`]];
}

interface Get<T> {
  value: T;
}

const ALWAYS = ["state:quenBroken<=$quen", "state:igniBurned<=$igni", "state:aardBlasted<=$aard", "state:foeHp>=0"];

describe("the four signs", () => {
  test("yrden snares and strikes, igni burns, aard staggers and shoves", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["yrden snares the revenant", "yrden strikes the revenant", "igni sets the revenant alight", "aard staggers the revenant"],
      commands: timeline([
        ...OPEN,
        // The knight stands at (0, 3.2) facing the revenant, 5.2 m off at (0, -2), which walks at him.
        ...sign(1.5, "Digit4"), // Yrden (tick 90) about his feet: the revenant is outside its 2.6 m
        [1.60, "expect:state:yrden==1"],
        [1.60, "expect:state:yrdenUp==1"],
        [1.60, "expect:state:yrdenZaps==0"],
        [1.60, "expect:state:foeSnared==0"],
        [1.60, "expect:state:foeHp==120"],
        // Inside the circle by 4 s: snared, slowed and struck, 5 a strike and nothing else yet.
        [4.00, "expect:state:foeSnared==1"],
        [4.00, "expect:state:foePace==0.45"],
        [4.00, "get:Signs:before-igni.json"],
        [4.00, "get:revenant-0.og.Health:hp-before-igni.json"],
        [4.00, "screenshot:yrden.png"],
        [4.00, "dump_drawn:yrden.json"],
        ...sign(4.2, "Digit1"), // Igni (tick 252): the revenant is 1.6 m ahead
        [4.30, "expect:state:igni==1"],
        [4.30, "expect:state:igniBurned==1"],
        [4.30, "get:Signs:after-igni.json"],
        [4.30, "get:revenant-0.og.Health:hp-after-igni.json"],
        [4.50, "screenshot:igni.png"],
        ...tap(4.4, "Digit1", 0.05), // inside its 300-tick recharge: not taken
        [4.60, "expect:state:igni==1"],
        [5.90, "get:revenant-0.og.Transform:foe-before-aard.json"],
        ...sign(6.0, "Digit2"), // Aard (tick 360)
        [6.05, "expect:state:aard==1"],
        [6.05, "expect:state:aardBlasted==1"],
        [6.05, "expect:state:foeState==stagger"],
        [6.15, "screenshot:aard.png"],
        // Its 70-tick stagger holds to tick 430; its slide back down the blast is long over.
        [7.00, "expect:state:foeState==stagger"],
        [7.00, "get:revenant-0.og.Transform:foe-after-aard.json"],
        [7.30, "expect:state:foeState!=stagger"],
        // Yrden's 420 ticks end at tick 510.
        [8.40, "expect:state:yrdenUp==1"],
        [8.60, "expect:state:yrdenUp==0"],
        // The snare outlasts the circle by its last refresh, a few ticks.
        [9.00, "expect:state:foeSnared==0"],
        [9.00, "expect:state:foePace==1"],
        [9.10, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.quit).toBe(true);
    const zaps = (file: string) => run.json<Get<{ zaps: number }>>(file).value.zaps;
    const hp = (file: string) => run.json<Get<{ value: number }>>(file).value.value;
    expect(zaps("before-igni.json"), "Yrden struck before Igni").toBeGreaterThanOrEqual(1);
    expect(hp("hp-before-igni.json"), "each strike took 5 and nothing else did").toBe(120 - 5 * zaps("before-igni.json"));
    // Igni's 22, the strikes between the two readings, and no burn tick yet (the first is 30 ticks after tick 253).
    expect(hp("hp-after-igni.json")).toBe(hp("hp-before-igni.json") - 22 - 5 * (zaps("after-igni.json") - zaps("before-igni.json")));
    const z = (file: string) => run.json<Get<{ position: number[] }>>(file).value.position[2]!;
    // The knight faces -Z: 9 m/s falling to nothing over 30 ticks is some 2.3 m.
    expect(z("foe-before-aard.json") - z("foe-after-aard.json"), "Aard shoved the revenant down the blast").toBeGreaterThan(1.5);
    run.frame(["yrden.png", "igni.png", "aard.png"], () => {
      expect(drawn(run.json<DrawnDump>("yrden.json")), "Yrden's circle is drawn").toContain("yrden");
    });
  });

  test("quen takes the revenant's blow whole, breaks and staggers it", async () => {
    const run = await runPlaytest({
      runs: 2,
      // The game's own assertion holds every warded tick: no blow reaches a warded knight.
      invariants: ALWAYS,
      require: ["quen breaks on a blow", "quen's burst staggers the revenant"],
      commands: timeline([
        ...OPEN,
        ...sign(1.0, "Digit3"), // Quen (tick 60), 480 ticks long: the revenant's first blow comes well inside them
        [1.10, "expect:state:quen==1"],
        [1.10, "expect:state:quenUp==1"],
        [1.10, "expect:state:quenBroken==0"],
        [1.50, "screenshot:warded.png"],
        [1.50, "dump_drawn:warded.json"],
        [9.00, "expect:state:quenBroken==1"],
        [9.00, "expect:state:quenUp==0"],
        [9.00, "expect:state:quen==1"],
        [9.05, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    run.frame("warded.png", () => {
      expect(drawn(run.json<DrawnDump>("warded.json")), "Quen's shell is drawn").toContain("knight/quen-shell");
    });
  });

  test("a sign cast at nothing touches nothing, quen runs its time, aard throws the barrel in its path", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: [...ALWAYS, "state:heroHp==150"],
      require: ["aard throws a prop"],
      commands: timeline([
        ...OPEN,
        // The revenant waits in the far corner.
        [0.60, "teleport:revenant-0:8,0.05,8"],
        [0.60, "set:revenant-0.Revenant.dead=true"],
        [0.60, "set:revenant-0.Revenant.actionTicks=0"],
        // One hand draws one sign: each is drawn (14 ticks) after the last is loosed.
        ...sign(1.0, "Digit1"), // Igni (tick 60) at empty flagstones
        ...sign(1.3, "Digit3"), // Quen (tick 78)
        ...sign(1.6, "Digit4"), // Yrden (tick 96)
        [1.70, "expect:state:igni==1"],
        [1.70, "expect:state:igniBurned==0"],
        [1.70, "expect:state:quenUp==1"],
        [1.70, "expect:state:yrdenUp==1"],
        // He stands 1.2 m north of barrel-0 (-10.4, -9.8), his back to the wall, facing it and the yard beyond.
        [2.00, "teleport:knight:-10.4,0.02,-11"],
        [2.00, "set:knight.Hero.facing=0"],
        [2.00, `set:knight.og.OrbitCamera.azimuth=${Math.PI.toFixed(4)}`],
        [2.40, "get:barrel-0.og.Transform:barrel-before.json"],
        ...sign(2.5, "Digit2"), // Aard (tick 150)
        [2.60, "expect:state:aard==1"],
        [2.60, "expect:state:aardBlasted==0"],
        [2.60, "expect:state:aardThrown>=1"],
        [2.70, "screenshot:thrown.png"],
        [4.00, "get:barrel-0.og.Transform:barrel-after.json"],
        // Igni is back 300 ticks after tick 60.
        ...tap(5.9, "Digit1", 0.05),
        [5.98, "expect:state:igni==1"],
        // Pressed at tick 366 and loosed 14 ticks on.
        ...tap(6.1, "Digit1", 0.05),
        [6.20, "expect:state:igni==1"],
        [6.40, "expect:state:igni==2"],
        // Yrden's 420 ticks end at tick 516, Quen's 480 at tick 558; nothing struck either.
        [8.50, "expect:state:yrdenUp==1"],
        [8.70, "expect:state:yrdenUp==0"],
        [9.20, "expect:state:quenUp==1"],
        [9.40, "expect:state:quenBroken==0"],
        [9.40, "expect:state:quenUp==0"],
        [9.40, "expect:state:yrdenZaps==0"],
        [9.50, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.quit).toBe(true);
    const z = (file: string) => run.json<Get<{ position: number[] }>>(file).value.position[2]!;
    // Thrown at 9 m/s down +Z and 3.5 m/s up: some 6 m through the air alone.
    expect(z("barrel-after.json") - z("barrel-before.json"), "Aard threw the barrel into the yard").toBeGreaterThan(3);
    run.frame("thrown.png", () => {
      const { width, height } = run.pixels("thrown.png");
      expect(width).toBeGreaterThan(height);
    });
  });
});
