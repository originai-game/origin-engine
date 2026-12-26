import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// The test driver steers, brakes and accelerates as a player does.
test("the stage can be driven from the line to the finish", async () => {
  const run = await runPlaytest({
    commands: "0.3:ui:activate:#start;0.4:pilot:1;1:wait:260:state:phase==2;5:dump_ui:end.json;5.1:quit",
    require: ["the truck finishes the stage", "the truck passes a split", "the truck fords the river"],
  });
  const shown = run.json<{ elements: { id: string }[] }>("end.json").elements.map((e) => e.id);
  expect(shown, "the results are up").toContain("retry");
});

test("a truck left on the line runs out of time, pauses hold the clock, and a retry starts afresh", async () => {
  await runPlaytest({
    commands: [
      "0.3:ui:activate:#start;6:key_down:Escape;6.1:key_up:Escape;8:expect:state:clock<2.6;8.1:ui:activate:#resume;10:expect:state:clock>3.5",
      "10.1:wait:120:state:phase==3;14:expect:ui:text:Out of time;14.1:ui:activate:#retry;14.8:expect:state:phase==0;14.8:expect:state:clock==0;19:expect:state:phase==1;19.1:quit",
    ].join(";"),
    require: ["the time runs out"],
  });
});
