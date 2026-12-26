// The knight's abilities and statuses as numbers: two rolls a lock apart
// whose charges come back one at a time, a kindle that spends embers and is
// refused once they are under its cost, a burn that stacks to three, a
// rattle refreshed, a stronger ward replacing a weaker one, and armour and
// speed as those statuses make them (the game's og.assert sites hold the
// stats to them every tick).
import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { OPEN, drawn, tap, type DrawnDump } from "./support.ts";

describe("abilities and statuses", () => {
  test("charges return one by one, costs are paid, statuses stack by their rules", async () => {
    const run = await runPlaytest({
      runs: 2,
      invariants: ["state:rollCharges<=2", "state:kindleCharges<=1", "state:embers>=0", "state:burnStacks<=3"],
      require: ["both rolls spent", "the knight kindles his blade"],
      commands: timeline([
        ...OPEN,
        // The revenant stays out of it: a cinder it hurled would set him burning again.
        [0.40, "hold"],
        [0.40, "expect:state:rollCharges==2"],
        [0.40, "expect:state:embers==50"],
        // Sidestepping while he rolls, clear of the revenant and the south wall.
        [0.45, "key_down:KeyD"],
        [1.30, "key_up:KeyD"],
        ...tap(0.5, "Space"), // roll 1 (tick 30)
        ...tap(0.6, "Space"), // inside its 34-tick lock: not taken
        [0.70, "expect:state:rolls==1"],
        ...tap(1.2, "Space"), // roll 2 (tick 72)
        [1.25, "expect:state:rolls==2"],
        [1.25, "expect:state:rollCharges==0"],
        // The first charge is back 60 ticks after roll 1 (tick 90), the second 60 after that.
        [1.45, "expect:state:rollCharges==0"],
        [1.55, "expect:state:rollCharges==1"],
        [2.45, "expect:state:rollCharges==1"],
        [2.55, "expect:state:rollCharges==2"],
        ...tap(1.0, "KeyG"), // kindle (tick 60): 50 - 20 embers
        ...tap(1.1, "KeyG"), // no charge: not taken
        [1.15, "expect:state:kindles==1"],
        [1.15, "expect:state:embers==30"],
        [1.15, "expect:state:kindled==1"],
        [1.15, "expect:entity:knight/sword/flame:og.Vfx.scale==0.22"],
        // Wait past the revenant's opening roar cut so cam/play frames the knight and his blade.
        [2.50, "screenshot:calm.png"],
        ...tap(2.6, "KeyG"), // recharged at tick 150
        [2.65, "expect:state:embers==10"],
        [2.65, "expect:entity:knight/sword/flame:og.Vfx.scale==0.22"],
        [2.65, "screenshot:kindled.png"],
        [2.65, "dump_drawn:kindled.json"],
        ...tap(4.2, "KeyG"), // recharged, but 10 embers are under its cost
        [4.30, "expect:state:kindles==2"],
        [4.30, "expect:state:embers==10"],
        // Wards: 5, then a weaker 3 (dropped), then a stronger 8 (replaces it).
        [1.00, "ward:5"],
        [1.10, "ward:3"],
        [1.15, "expect:state:ward==5"],
        [1.20, "ward:8"],
        [1.25, "expect:state:ward==8"],
        // Burns four times: 3 stacks at most, -2 armour each.
        [1.20, "burn"],
        [1.30, "burn"],
        [1.40, "burn"],
        [1.50, "burn"],
        [1.60, "expect:state:burnStacks==3"],
        [1.60, "expect:state:armour==12"],
        // A rattle at 2 s, refreshed at 2.5 s: it ends 60 ticks after the refresh.
        [2.00, "rattle"],
        [2.05, "expect:state:speed==2.5"],
        [2.50, "rattle"],
        [3.20, "expect:state:rattled==1"],
        [3.60, "expect:state:rattled==0"],
        [3.60, "expect:state:speed==5"],
        // The burn's last stack came at 1.5 s: gone 180 ticks later, and the ward's 8 stays.
        [4.45, "expect:state:burnStacks==3"],
        [4.55, "expect:state:burnStacks==0"],
        [4.55, "expect:state:armour==18"],
        [4.60, "quit"],
      ]),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    run.frame(["calm.png", "kindled.png"], () => {
      // The kindled blade is in the shot; its flame is the og.Vfx the expect at 1.15 s finds on it.
      expect(drawn(run.json<DrawnDump>("kindled.json")), "the kindled sword is drawn").toContain("knight/sword");
    });
  });
});
