import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// The script holds the keys a player would.
test("the stage can be driven from the line to the finish", async () => {
  const run = await runPlaytest({
    commands: "wait:5:ui:text:Start;ui:activate:#start;wait:10:state:phase==1;go:road:2290;wait:30:state:phase==2;wait:10:ui:text:Run it again;quit",
    require: ["the truck finishes the stage", "the truck passes a split", "the truck fords the river"],
  });
  expect(run.quit, "the results are up").toBe(true);
});

test("a truck left on the line runs out of time, pauses hold the clock, and a retry starts afresh", async () => {
  await runPlaytest({
    commands: [
      "wait:5:ui:text:Start;ui:activate:#start;wait:20:state:clock>2;key_down:Escape;wait:0.1;key_up:Escape;wait:2;expect:state:clock<2.3;ui:activate:#resume;wait:5:state:clock>2.5",
      // The 0.2 s: `ui:text` finds the results two frames before `ui:activate` finds their buttons. Drop it once the engine shows both at once.
      "wait:120:state:phase==3;wait:10:ui:text:Out of time;wait:0.2;ui:activate:#retry;wait:5:state:phase==0;expect:state:clock==0;wait:20:state:phase==1;quit",
    ].join(";"),
    require: ["the time runs out"],
  });
});
