import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("skip does not spend a roll; the two thumbs steer, roll and turn the camera", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: [
      "wait:0.05;show:playing",
      "wait:0.25;touch:1:down:400,150", "wait:0.04;touch:1:up:400,150",
      "wait:0.16;touch:1:down:touch-skip", "wait:0.05;touch:1:up:44,44", "wait:0.1;expect:state:introDone==1",
      "wait:0.05;touch:1:down:touch-move", "wait:0.05;touch:1:move:120,326",
      "wait:0.35;expect:state:rolls==0", "expect:entity:knight:og.Transform.position.x>1",
      "wait:0.1;touch:2:down:touch-dodge", "wait:0.05;touch:2:up:804,346",
      "wait:0.15;expect:state:rolls==1", "wait:0.1;touch:1:up:120,326",
      "wait:0.1;touch:1:down:530,170", "wait:0.05;touch:1:move:600,170", "wait:0.05;touch:1:up:600,170",
      "wait:0.1;expect:entity:knight:og.OrbitCamera.azimuth>6",
      "wait:0.3;touch:1:down:touch-pause", "wait:0.1;touch:1:up:792,52", "wait:0.2;dump_ui:pause.json", "wait:0.1;quit",
    ].join(";"),
  });
  const paused = run.json<{ elements: { id: string }[] }>("pause.json").elements;
  expect(paused.some(e => e.id === "resume")).toBe(true);
});

test("a thumb that holds the stick through Cinderfall walks on when the HUD is back, without being lifted", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: [
      "wait:0.05;show:playing",
      "wait:0.25;touch:1:down:400,150", "wait:0.04;touch:1:up:400,150",
      "wait:0.16;touch:1:down:touch-skip", "wait:0.05;touch:1:up:44,44",
      "wait:0.35;touch:1:down:touch-move", "wait:0.05;touch:1:move:120,326",
      "wait:0.65;touch:2:down:touch-ultimate", "wait:0.05;touch:2:up:700,300",
      "wait:0.85;dump_ui:cast.json", "expect:state:ultimates==1", "expect:entity:knight:og.Transform.position.x<4",
      "wait:1.1;expect:entity:knight:og.Transform.position.x<4",
      "wait:1.6;expect:entity:knight:og.Transform.position.x>8", "wait:0.1;quit",
    ].join(";"),
  });
  const cast = run.json<{ elements: { id: string }[] }>("cast.json").elements;
  expect(cast.some(e => e.id === "touch-move")).toBe(false);
});
