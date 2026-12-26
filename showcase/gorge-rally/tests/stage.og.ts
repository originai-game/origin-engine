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

test("a truck left on the line runs out of time", async () => {
  await runPlaytest({
    commands: "0.3:ui:activate:#start;1:wait:120:state:phase==3;5:expect:ui:text:Out of time;5.1:quit",
    require: ["the time runs out"],
  });
});
