import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("one night: out to the wreck, three men aboard, home between the lights", async () => {
  const run = await runPlaytest({
    commands: "0.2:ui:activate:#start;0.3:pilot;0.4:wait:70:state:phase==rescue;0.5:wait:140:state:aboard==3;0.6:expect:state:phase==home;0.7:wait:90:state:ending==home;1.7:expect:ui:text:All Home;1.8:dump_entity:survivor-2:aboard.json;1.9:quit",
  });
  expect(run.quit, "the night ended").toBe(true);
  // The last man taken in sits in the boat, a few metres from her middle, wherever the sea has carried her.
  const [x, y, z] = run.json<{ components: { "og.Transform": { position: [number, number, number] } } }>("aboard.json").components["og.Transform"].position;
  expect(Math.hypot(x, y, z)).toBeLessThan(6);
}, 600_000);

test("the cold takes them, and the next night starts afresh", async () => {
  const run = await runPlaytest({
    commands: "0.2:ui:activate:#start;1:set:Mission.cold=0.5;2:expect:state:ending==cold;2.5:expect:ui:text:Lost to the Sea;3:ui:activate:#again;3.5:expect:state:phase==out;3.5:expect:state:aboard==0;3.5:expect:state:cold>=230;4:quit",
  });
  expect(run.quit).toBe(true);
}, 120_000);

test("a broken hull ends the night, and pausing holds it", async () => {
  const run = await runPlaytest({
    commands: "0.2:ui:activate:#start;1:key_down:Escape;1.05:key_up:Escape;1.5:get:Mission.clock:a.json;2.5:get:Mission.clock:b.json;2.6:expect:ui:text:Paused;2.7:ui:activate:#resume;3:set:Mission.hull=0;3.5:expect:state:ending==holed;4:quit",
  });
  const clock = (file: string) => run.json<{ value: number }>(file).value;
  expect(clock("b.json"), "the clock stands while paused").toBe(clock("a.json"));
}, 120_000);
