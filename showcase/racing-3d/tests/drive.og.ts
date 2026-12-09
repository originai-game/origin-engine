// Free drive: the car driven up the road and thrown into a handbrake turn:
// it passes 20 km/h, its rear slides (smoke and skid marks), it never falls
// through the terrain, and it takes one frame of the slide (the HUD's speed,
// the marks, the smoke, the eased camera) for a person to look at.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

// The script's expect: steps, require and invariants are its checks: runPlaytest
// rejects naming the first failing tick and value of each.
test("a car driven on terrain slides through a handbrake turn, leaving smoke and skid marks", async () => {
  const run = await runPlaytest({
    size: "960x540",
    budget: budget("prepass", "main", "overlay", "gi-probes"),
    invariants: ["state:kmh<250"],
    require: ["the car drives over 20 km/h", "the rear slides"],
    commands: [
      "0:show:playing",
      "0.2:key_down:KeyW",
      "2.0:key_down:KeyD",
      "2.0:key_down:Space",
      "2.3:key_up:Space",
      "2.6:expect:state:kmh>25",
      "2.6:expect:state:marks>=3",
      "2.6:expect:state:smoking>0",
      "2.6:expect:ui:text:km/h",
      "2.6:screenshot:drive.png",
      "2.65:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
});
