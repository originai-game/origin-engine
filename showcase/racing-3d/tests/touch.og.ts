import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("steering releases independently of the gas pedal", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: [
      "0.05:show:playing",
      "0.3:touch:1:down:400,150", "0.34:touch:1:up:400,150",
      "0.6:touch:1:down:touch-throttle",
      "1.2:touch:2:down:touch-move", "1.26:touch:2:move:100,326",
      "1.3:expect:entity:car:og.Vehicle.steer>0",
      "1.5:touch:2:up:100,326", "1.6:expect:entity:car:og.Vehicle.steer==0",
      "2.5:expect:state:kmh>10", "2.6:touch:1:up:800,340",
      "2.7:touch:1:down:touch-brake", "2.8:expect:entity:car:og.Vehicle.brake==1",
      "2.9:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
});
