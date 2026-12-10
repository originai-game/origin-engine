// The warden's lodge as `og test` plays it: in the hall, a hold released early
// leaves the stiff study door shut, a full hold opens it and its navmesh link,
// and the warden walks out of the study through it and on out of the front
// door into the yard on the lodge's navmesh; in the yard, the explorer
// turns to the lever (used, the lamp lit), the lever behind the pillar (never
// focused) and the crate, picks it up and throws it onto the plate, which opens
// the yard gate. Two runs end on one hash.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

const tap = (at: number, key: string) => `${at}:key_down:${key};${(at + 0.02).toFixed(2)}:key_up:${key}`;
// The explorer's stands are the game's (src/stands.ts): in the hall before the study door, facing it, and in the yard
// before the front door; there it turns to the yard's things by name.

test("hold forces the study door and its link, focus follows the turn and sight, a thrown crate holds the plate down", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["something at the lodge is used", "the warden goes through the lodge's door", "the warden walks out of the lodge's front door into the yard"],
    invariants: ["state:hiddenOn==0", "state:lodgeUses<=4"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      "0.1:stand:hall",
      "0.6:expect:state:focus==1", // the door
      "0.6:expect:state:wardenOut==0",
      "0.7:key_down:KeyE", // 12 ticks of a 30-tick hold
      "0.9:key_up:KeyE",
      "1.0:expect:state:doorOpen==0",
      "1.0:expect:state:progress==0",
      "1.1:key_down:KeyE", // the whole hold
      "1.8:key_up:KeyE",
      "1.9:expect:state:doorOpen==1",
      "1.95:stand:yard",
      "1.95:face:lodge/lever",
      "2.1:expect:state:focus==2",
      tap(2.2, "KeyE"),
      "2.3:expect:state:leverOn==1",
      "2.5:face:lodge/hidden-lever", // the lever behind the pillar
      "2.6:expect:state:focus==0",
      tap(2.7, "KeyE"),
      "2.9:face:lodge/crate",
      "3.0:expect:state:focus==4",
      tap(3.1, "KeyE"), // picked up
      "3.3:expect:state:holding==1",
      tap(3.5, "KeyE"), // thrown
      "3.6:expect:state:holding==0",
      "5.5:expect:state:plateOn==1",
      "5.5:expect:state:gateOpen==1",
      "5.5:expect:state:lodgeUses==3",
      "8:expect:state:linkReached>=1",
      "8:expect:state:wardenOut==1",
      "8.05:expect:state:wardenToYard<0.6",
      // The lit lamp over the lodge's front door, seen from the street.
      "8.1:set:Vistas.index=6",
      "8.7:screenshot:lamp.png",
      "8.8:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "two runs end on one hash").toBe(run.hashes[1]!);
  run.frame("lamp.png", () => expect(run.png("lamp.png").width, "the lodge is drawn").toBe(1280));
});
