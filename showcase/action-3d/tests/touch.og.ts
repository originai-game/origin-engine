import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("skip does not spend a roll; the two thumbs steer, roll and turn the camera", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: [
      "0.05:show:playing",
      "0.3:touch:1:down:400,150", "0.34:touch:1:up:400,150",
      "0.5:touch:1:down:touch-skip", "0.55:touch:1:up:44,44", "0.65:expect:state:introDone==1",
      "0.7:touch:1:down:touch-move", "0.75:touch:1:move:120,326",
      "1.1:expect:state:rolls==0", "1.1:expect:entity:knight:og.Transform.position.x>1",
      "1.2:touch:2:down:touch-dodge", "1.25:touch:2:up:804,346",
      "1.4:expect:state:rolls==1", "1.5:touch:1:up:120,326",
      "1.6:touch:1:down:530,170", "1.65:touch:1:move:600,170", "1.7:touch:1:up:600,170",
      "1.8:expect:entity:knight:og.OrbitCamera.azimuth>6",
      "2.1:touch:1:down:touch-pause", "2.2:touch:1:up:792,52", "2.4:dump_ui:pause.json", "2.5:quit",
    ].join(";"),
  });
  const paused = run.json<{ elements: { id: string }[] }>("pause.json").elements;
  expect(paused.some(e => e.id === "resume")).toBe(true);
});

test("a thumb that holds the stick through Cinderfall walks on when the HUD is back, without being lifted", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: [
      "0.05:show:playing",
      "0.3:touch:1:down:400,150", "0.34:touch:1:up:400,150",
      "0.5:touch:1:down:touch-skip", "0.55:touch:1:up:44,44",
      "0.9:touch:1:down:touch-move", "0.95:touch:1:move:120,326",
      "1.6:touch:2:down:touch-ultimate", "1.65:touch:2:up:700,300",
      "2.5:dump_ui:cast.json", "2.5:expect:state:ultimates==1", "2.5:expect:entity:knight:og.Transform.position.x<4",
      "3.6:expect:entity:knight:og.Transform.position.x<4",
      "5.2:expect:entity:knight:og.Transform.position.x>8", "5.3:quit",
    ].join(";"),
  });
  const cast = run.json<{ elements: { id: string }[] }>("cast.json").elements;
  expect(cast.some(e => e.id === "touch-move")).toBe(false);
});
