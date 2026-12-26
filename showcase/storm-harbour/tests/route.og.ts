import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("one night: out to the wreck, three men aboard, home between the lights", async () => {
  const run = await runPlaytest({
    commands: "wait:0.2;ui:activate:#start;wait:0.1;pilot;wait:100:state:phase==rescue;wait:140:state:aboard==3;expect:state:phase==home;wait:120:state:ending==home;wait:1;expect:ui:text:All Home;dump_entity:survivor-2:aboard.json;quit",
  });
  expect(run.quit, "the night ended").toBe(true);
  // The last man taken in sits in the boat, a few metres from her middle, wherever the sea has carried her.
  const [x, y, z] = run.json<{ components: { "og.Transform": { position: [number, number, number] } } }>("aboard.json").components["og.Transform"].position;
  expect(Math.hypot(x, y, z)).toBeLessThan(6);
}, 600_000);

test("the cold takes them, and the next night starts afresh", async () => {
  const run = await runPlaytest({
    commands: "wait:0.2;ui:activate:#start;wait:0.8;set:Mission.cold=0.5;wait:2:state:ending==cold;wait:0.5;expect:ui:text:Lost to the Sea;wait:0.5;ui:activate:#again;wait:0.5;expect:state:phase==out;expect:state:aboard==0;expect:state:cold>=230;quit",
  });
  expect(run.quit).toBe(true);
}, 120_000);

test("a broken hull ends the night, and pausing holds it", async () => {
  const run = await runPlaytest({
    commands: "wait:0.2;ui:activate:#start;wait:0.8;key_down:Escape;wait:0.05;key_up:Escape;wait:0.45;get:Mission.clock:a.json;wait:1;get:Mission.clock:b.json;expect:ui:text:Paused;ui:activate:#resume;wait:0.3;set:Mission.hull=0;wait:2:state:ending==holed;quit",
  });
  const clock = (file: string) => run.json<{ value: number }>(file).value;
  expect(clock("b.json"), "the clock stands while paused").toBe(clock("a.json"));
}, 120_000);
