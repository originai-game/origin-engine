// What a race puts beside the road: the plank barrier a car that misses the
// first bend splinters (in slow motion, with the view shaken), the farm gate
// that swings on its hinge when a car pushes through, the hairpin's cones,
// and the ground the car is on (gravel or grass) read by a ray under it.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn {
  entities: { id: string; reason: string }[];
}

const ALWAYS = ["entity:car:og.Transform.position.y>-1", "state:kmh<250"];
/** Most of a lap's time, drawn, twice: longer than a playtest's default ten minutes on a shared GPU. */
const LONG = 1_200_000;

describe("hazards", () => {
  test("straight on at the first bend into the barrier, then through the gate and the cones", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
      invariants: ALWAYS,
      require: ["a car breaks the barrier", "a hard knock shakes the view", "a car swings the gate open", "a car knocks a cone"],
      budget: budget("prepass", "main", "overlay", "gi-probes", "reflection-probes"),
      commands: [
        "0:race:coupe:1",
        "0:show:playing",
        // The barrier's model streams in with the race (the circuit's `race` group): resident before the run.
        "4.5:expect:state:raceGroup==resident",
        "4.5:dump_drawn:grid.json",
        "4.6:key_down:KeyW",
        "9.0:expect:state:offRoad>0",
        "9.5:screenshot:crash.png",
        "9.6:expect:state:barrierBroken==1",
        "9.6:expect:entity:barrier:og.Destructible.broken>0",
        "9.6:expect:state:knocks>=1",
        "10.5:key_up:KeyW",
        // Beside the road before the gate, heading along it.
        "10.6:teleport:car:-53.6,5,-10.6",
        "10.6:set:car.og.Transform.quaternion=0,0.9856,0,0.169",
        "10.6:set:car.og.Velocity.linear=0,0,0",
        "10.8:key_down:KeyW",
        "13.0:key_up:KeyW",
        "13.1:expect:state:gateAngle<-0.3",
        // Short of the hairpin's cones, heading through them.
        "13.2:teleport:car:-65.2,3,16",
        "13.2:set:car.og.Transform.quaternion=0,1,0,0",
        "13.2:set:car.og.Velocity.linear=0,0,0",
        "13.4:key_down:KeyW",
        "15.5:expect:state:conesKnocked>=1",
        "15.6:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.warnings.filter((w) => w.includes("hidden until it is resident")), "no model waits on its stream group").toEqual([]);
    run.frame("crash.png", () => {
      // The barrier stands drawn ahead of the grid; it is splintered (og.Destructible.broken) by the crash.
      expect(run.json<Drawn>("grid.json").entities.find((e) => e.id === "barrier")?.reason, "the barrier in view").toBe("drawn");
    });
  }, LONG);
});
