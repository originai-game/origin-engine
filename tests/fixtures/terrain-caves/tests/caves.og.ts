// The caves: the volume cut cells out of the hill; a ball dropped over the
// sinkhole falls into the chamber, not through its floor, and stays on
// it; the cooked navmesh paths from the plain through the tunnel, under
// the hill's surface, and the walker arrives. One frame of each view is
// captured for review.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a ball falls into the cave and an agent walks into it", async () => {
  const run = await runPlaytest({
    size: "960x540",
    require: ["the walker reaches the chamber"],
    commands: [
      "0.5:expect:state:cut>0",
      "0.5:expect:state:pathComplete==1",
      "0.5:expect:state:pathBelow>0",
      "0.5:screenshot:mouth.png",
      "0.6:key_down:KeyV", "0.65:key_up:KeyV",
      "0.9:screenshot:arch.png",
      "1.0:key_down:KeyV", "1.05:key_up:KeyV",
      "1.3:screenshot:chamber.png",
      "1.4:key_down:KeyV", "1.45:key_up:KeyV",
      "1.7:screenshot:sinkhole.png",
      // Down the 21 m sinkhole and on the chamber's floor (about -2 m),
      // still there seconds later: in the cave, never through its floor.
      "3:expect:state:ballY<0",
      "3:expect:state:ballY>-3",
      "9:expect:state:ballY<0",
      "9:expect:state:ballY>-3",
      "9:expect:state:agentStatus==2",
      "9.05:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
});
