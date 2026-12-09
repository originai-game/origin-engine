import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, drawn, type DrawnDump } from "./support.ts";

interface Get<T> {
  value: T;
}

const ALWAYS = ["entity:knight:og.Transform.position.y>-1", "entity:knight:og.Health.value>=0", "state:burnStacks<=3", "state:flasks<=3"];

describe("fighting at a distance", () => {
  test("kept away, the revenant hurls cinders that burn; a knife answers and the flask puts the fire out", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ALWAYS,
      require: ["the revenant hurls a cinder", "the knight burns", "the camera locks on to the revenant", "a knife is thrown", "the ember flask heals"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: [
        ...OPEN,
        // Back off, out of the axe's reach but clear of the south wall, so the orbit stays behind him.
        "0.50:key_down:KeyS",
        "1.30:key_up:KeyS",
        "2.90:screenshot:calm.png",
        "3.10:key_down:KeyT",
        "3.18:key_up:KeyT",
        // A knife before the cinder lands (its flinch refuses one).
        "3.25:key_down:KeyR",
        "3.30:key_up:KeyR",
        "3.30:expect:state:lockedOn==1",
        "4.20:expect:state:knivesThrown==1",
        "4.20:expect:state:knives==2",
        "4.20:expect:state:foeHp==112",
        "4.60:expect:state:burnStacks>=1",
        "4.60:get:knight.og.Health:burnt.json",
        "4.60:expect:entity:knight/flames:og.Vfx.scale==0.4",
        "4.60:screenshot:burning.png",
        "4.60:dump_drawn:burning.json",
        // Between two bites of the fire: the draught puts it out at once and heals 1.2 s later.
        "4.78:key_down:KeyE",
        "4.86:key_up:KeyE",
        "5.40:expect:state:flasks==2",
        "5.40:expect:state:burnStacks==0",
        "5.40:expect:state:heroHp<150",
        "6.60:expect:state:heroHp==150",
        "6.70:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    expect(run.quit).toBe(true);
    expect(run.json<Get<{ value: number }>>("burnt.json").value.value, "the cinder and its fire hurt").toBeLessThan(150);
    run.frame(["calm.png", "burning.png"], () => {
      // The burning knight is in the shot; his flames are the og.Vfx the expect at 4.60 s finds on him.
      expect(drawn(run.json<DrawnDump>("burning.json")), "the burning knight is drawn").toContain("knight");
    });
  });
});
