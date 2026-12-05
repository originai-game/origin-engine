// The car above the south-western bay, taken and driven down the meadow,
// then thrown into a handbrake turn: it passes 20 km/h, its rear slides
// (smoke and skid marks), the HUD reads its speed, and it never falls
// through the island's ground.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

const SLOW = 900_000;

test("vehicle-terrain: a car driven on the island slides through a handbrake turn, leaving smoke and skid marks", async () => {
  const run = await runPlaytest({
    size: "960x540",
    invariants: ["state:kmh<250"],
    require: ["vehicle-terrain: the car drives over 20 km/h", "vehicle-terrain: the rear slides"],
    commands: [
      "0:hour:16",
      "1:expect:state:built==true",
      "1:drive",
      "1.1:expect:state:driving==1",
      "1.2:key_down:KeyW",
      "3.0:key_down:KeyD",
      "3.0:key_down:Space",
      "3.3:key_up:Space",
      "3.6:expect:state:kmh>25",
      "3.6:expect:state:marks>=3",
      "3.6:expect:state:smoking>0",
      "3.6:expect:ui:text:km/h",
      "3.6:screenshot:drive.png",
      "3.7:key_up:KeyW",
      "3.7:key_up:KeyD",
      // E (out of the car): the walker stands on the ground beside it.
      "5:key_down:KeyE", "5.05:key_up:KeyE",
      "5.2:expect:state:driving==0",
      "6.5:expect:state:grounded==true",
      "6.6:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, SLOW);
