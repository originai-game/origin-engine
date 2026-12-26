// Composed effects (og.vfx) and their events: a draught's glow heals the
// knight on its "healed" event, 1.2 s in, once; a heavy blow's crack in the
// flagstones sends "impact" 0.05 s in, once; Cinderfall's blow lands on its
// "burst". The game's og.assert sites hold
// each event's time to its effect's. Frames: the heal's flash over the knight,
// the crack's flash at the revenant.
import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { OPEN, drawn, tap, type DrawnDump } from "./support.ts";

describe("effects", () => {
  test("a draught's glow heals once, 1.2 s after it is drunk", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:healed<=$draughts"],
      require: ["the ember flask heals"],
      commands: timeline([
        ...OPEN,
        [0.40, "teleport:revenant-0:8,0.02,8"],
        [0.45, "set:knight.og.Health.value=100"],
        [0.55, "screenshot:calm.png"],
                // Drunk over its 24-tick wind-up: the draught goes down at tick 62, its glow heals at tick 134.
        ...tap(0.6, "KeyE", 0.08),
        [1.10, "expect:state:draughts==1"],
        [2.20, "expect:state:healed==0"],
        [2.20, "expect:state:heroHp==100"],
        [2.30, "expect:state:healed==1"],
        [2.30, "expect:state:heroHp==145"],
        // The revenant's roar holds the camera on its close-up until 2.3 s and blends back over 0.6 s: the frame is taken once the play shot is back.
        [3.00, "screenshot:healed.png"],
        [3.00, "dump_drawn:healed.json"],
        [3.30, "expect:state:healed==1"],
        [3.35, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    run.frame(["calm.png", "healed.png"], () => {
      expect(drawn(run.json<DrawnDump>("healed.json")), "the healed knight is drawn").toContain("knight");
    });
  });

  test("Cinderfall strikes the revenant when the ground breaks, not when it is cast", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:ultimateStruck<=$ultimates"],
      require: ["the knight casts Cinderfall", "Cinderfall strikes the revenant"],
      commands: timeline([
        ...OPEN,
        ...tap(1.6, "KeyV", 0.08),
        [1.70, "expect:state:ultimates==1"],
        [1.70, "expect:state:heroBusy==1"],
        // The cut lands 1.1 s in and the world holds on it for 0.15 s more.
        [2.80, "expect:state:ultimateStruck==0"],
        [2.80, "expect:state:foeHp==120"],
        [2.92, "expect:state:ultimateStruck==1"],
        [2.92, "expect:state:foeHp==56"],
        [2.92, "expect:state:foeState==stagger"],
        [3.05, "screenshot:burst.png"],
        [4.30, "expect:state:ultimateCasting==false"],
        [4.30, "expect:state:heroBusy==0"],
        [4.30, "expect:state:heroHp==150"],
        [4.35, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });

  test("in slow motion the knight casts Cinderfall for as long as its picture lasts", async () => {
    const run = await runPlaytest({
      runs: 2,
      require: ["Cinderfall strikes the revenant"],
      commands: timeline([
        ...OPEN,
        [1.50, "set:og.TimeScale.scale=0.35"],
        ...tap(1.6, "KeyV", 0.08),
        // The ground breaks 1.25 s in on the effect's clock, 3.57 s of the player's; he is let go at 2.2 s, 6.29 s.
        [5.05, "expect:state:ultimateCasting==true"],
        [5.05, "expect:state:ultimateStruck==0"],
        [5.30, "expect:state:ultimateStruck==1"],
        [7.75, "expect:state:ultimateCasting==true"],
        [7.75, "expect:state:heroBusy==1"],
        [8.00, "expect:state:ultimateCasting==false"],
        [8.00, "expect:state:heroBusy==0"],
        [8.00, "expect:state:heroHp==150"],
        [8.05, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
  });

  test("a heavy blow cracks the flagstones and the crack's impact lands once", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:impacts<=$cracks"],
      require: ["a heavy blow cracks the flagstones"],
      commands: timeline([
        ...OPEN,
        ...tap(1.6, "KeyJ", 0.08),
        ...tap(2.05, "KeyJ", 0.08),
        ...tap(2.65, "KeyK", 0.08),
        [1.50, "screenshot:calm.png"],
        [1.50, "dump_render:calm.json"],
        [2.00, "screenshot:slash.png"],
        [2.00, "dump_render:slash.json"],
        [3.30, "expect:state:cracks==0"],
        [3.30, "expect:state:impacts==0"],
        [3.55, "screenshot:crack.png"],
        [3.55, "dump_drawn:crack.json"],
        [3.60, "expect:state:cracks==1"],
        [3.60, "expect:state:impacts==1"],
        [4.00, "expect:state:impacts==1"],
        [4.05, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    run.frame(["calm.png", "slash.png", "crack.png"], () => {
      const calm = run.json<{ stripSegments: number }>("calm.json");
      const slash = run.json<{ stripSegments: number; vfx: { sweeps: { motion: number[][] }[] } }>("slash.json");
      expect(slash.stripSegments, "the moving blade leaves a trail during the cut").toBeGreaterThan(calm.stripSegments);
      const motion = slash.vfx.sweeps.find(s => s.motion.length >= 2)?.motion;
      expect(motion, "the blade records both moving sockets").toBeDefined();
      for (const sample of motion!) {
        expect(Math.hypot(...sample.slice(3)), "the span retains the scaled blade length").toBeCloseTo(0.94 * 0.56, 3);
      }
      expect(drawn(run.json<DrawnDump>("crack.json")), "the cracked-at revenant is drawn").toContain("revenant-0");
    });
  });
});
