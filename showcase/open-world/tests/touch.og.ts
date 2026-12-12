import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("touch sprint, jump and chart replace the key hints", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: [
      "0.05:show:playing",
      "0.3:touch:1:down:400,150", "0.34:touch:1:up:400,150",
      "0.5:touch:1:down:touch-move", "0.55:touch:1:move:64,266",
      "0.6:touch:2:down:touch-sprint", "1:expect:state:stamina<100",
      "1.1:dump_ui:walk.json", "1.2:touch:2:up:680,346", "1.3:touch:1:up:64,266",
      "1.4:touch:2:down:touch-jump", "1.6:expect:state:grounded==0", "1.7:touch:2:up:780,346",
      "2:touch:2:down:touch-chart", "2.05:touch:2:up:680,282",
      "2.2:expect:state:chartOpen==1", "2.5:dump_ui:chart.json",
      "2.6:touch:2:down:touch-chart", "2.7:touch:2:up:700,300",
      "2.8:expect:state:chartOpen==0", "3:quit",
    ].join(";"),
  });
  const elements = (file: string) => run.json<{ elements: { id: string; text?: string }[] }>(file).elements;
  expect(elements("walk.json").filter(e => e.text === "Jump / Glide")).toHaveLength(1);
  expect(elements("chart.json").some(e => e.id === "touch-move" || e.id === "touch-look")).toBe(false);
});
