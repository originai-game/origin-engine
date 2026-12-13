// Composed effects (og.vfx) and their events: a draught's glow heals the
// knight on its "healed" event, 1.2 s in, once; a heavy blow's crack in the
// flagstones sends "impact" 0.05 s in, once. The game's og.assert sites hold
// each event's time to its effect's. Frames: the heal's flash over the knight,
// the crack's flash at the revenant.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, drawn, script, tap, type DrawnDump } from "./support.ts";

describe("effects", () => {
  test("a draught's glow heals once, 1.2 s after it is drunk", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:healed<=$draughts"],
      require: ["the ember flask heals"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        "0.40:teleport:revenant-0:8,0.02,8",
        "0.45:set:knight.og.Health.value=100",
        "0.55:screenshot:calm.png",
                // Drunk over its 24-tick wind-up: the draught goes down at tick 62, its glow heals at tick 134.
        ...tap(0.6, "KeyE", 0.08),
        "1.10:expect:state:draughts==1",
        "2.20:expect:state:healed==0",
        "2.20:expect:state:heroHp==100",
        "2.30:expect:state:healed==1",
        "2.30:expect:state:heroHp==145",
        // The revenant's roar holds the camera on its close-up until 2.3 s and blends back over 0.6 s: the frame is taken once the play shot is back.
        "3.00:screenshot:healed.png",
        "3.00:dump_drawn:healed.json",
        "3.30:expect:state:healed==1",
        "3.35:quit",
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    run.frame(["calm.png", "healed.png"], () => {
      expect(drawn(run.json<DrawnDump>("healed.json")), "the healed knight is drawn").toContain("knight");
    });
  });

  test("a heavy blow cracks the flagstones and the crack's impact lands once", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:impacts<=$cracks"],
      require: ["a heavy blow cracks the flagstones"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        ...tap(1.6, "KeyJ", 0.08),
        ...tap(2.05, "KeyJ", 0.08),
        ...tap(2.65, "KeyK", 0.08),
        "1.50:screenshot:calm.png",
        "1.50:dump_render:calm.json",
        "2.00:screenshot:slash.png",
        "2.00:dump_render:slash.json",
        "3.30:expect:state:cracks==0",
        "3.30:expect:state:impacts==0",
        "3.55:screenshot:crack.png",
        "3.55:dump_drawn:crack.json",
        "3.60:expect:state:cracks==1",
        "3.60:expect:state:impacts==1",
        "4.00:expect:state:impacts==1",
        "4.05:quit",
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
