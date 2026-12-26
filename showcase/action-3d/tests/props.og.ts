import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";
import { drawn, type DrawnDump } from "./support.ts";

interface Get<T> {
  value: T;
}

const ALWAYS = ["entity:knight:og.Transform.position.y>-1", "state:cratesBroken<=4", "state:chainsSnapped<=4"];
const QUARTER = Math.PI / 2;

/** The knight stands at (x, z) facing a heading, the camera behind him. */
function stand(t: number, x: number, z: number, heading: number): At[] {
  return [[t, `teleport:knight:${x},0.02,${z}`], [t, `set:knight.Hero.facing=${heading.toFixed(4)}`], [t, `set:knight.og.OrbitCamera.azimuth=${(heading + Math.PI).toFixed(4)}`]];
}

/** A slash, a backslash and a heavy from `t`. */
function combo(t: number): At[] {
  return [[0, "KeyJ"], [0.45, "KeyJ"], [1, "KeyK"]].flatMap(([dt, key]) => [[t + (dt as number), `key_down:${key}`], [t + (dt as number) + 0.08, `key_up:${key}`]]);
}

describe("the courtyard's props", () => {
  test("a blow swings a lantern off its chain, a shoulder tips a barrel and the sword splits a crate", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["a blow knocks a prop", "a lantern chain snaps", "a crate breaks"],
      commands: timeline([
        [0.05, "show:playing"],
        [0.30, "key_down:Enter"],
        [0.38, "key_up:Enter"],
        // The revenant waits in the far corner.
        [0.60, "teleport:revenant-0:8,0.05,8"],
        [0.60, "set:revenant-0.Revenant.dead=true"],
        [0.60, "set:revenant-0.Revenant.actionTicks=0"],
        // A heavy from 1.5 m: its lunge ends short of the lantern, so the blade meets it hanging free (tick 108).
        ...stand(0.6, -10.2, -4.5, -QUARTER),
        [1.00, "key_down:KeyK"],
        [1.08, "key_up:KeyK"],
        [2.80, "expect:state:chainsSnapped==1"],
        [2.80, "expect:state:thuds>=1"],
        ...stand(3.0, -9.2, -9.8, -QUARTER),
        [3.20, "key_down:KeyW"],
        [3.30, "get:lantern-0.og.Transform:lantern.json"],
        [4.20, "key_up:KeyW"],
        [4.40, "expect:entity:barrel-0:og.Transform.position.y>0.2"],
        ...stand(4.6, -9.3, -9.3, Math.PI),
        ...combo(4.9),
        [6.80, "expect:state:cratesBroken==1"],
        [6.80, "expect:state:crate0Health<1"],
        [6.80, "dump_drawn:split.json"],
        [6.80, "screenshot:split.png"],
        [6.90, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.quit).toBe(true);
    const lantern = run.json<Get<{ position: number[] }>>("lantern.json").value.position;
    expect(lantern[1]!, "the lantern fell from its bracket").toBeLessThan(1);
    run.frame("split.png", () => {
      const { width, height } = run.pixels("split.png");
      expect(width).toBeGreaterThan(height);
      expect(drawn(run.json<DrawnDump>("split.json")), "the knight at the split crate is drawn").toContain("knight");
    });
  });
});
