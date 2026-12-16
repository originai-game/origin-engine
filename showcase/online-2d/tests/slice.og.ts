// The farm's 1280x720 vertical slice and sole GPU-budgeted playtest:
// title art, working a field plot through its gate, opening the merchant's
// stall shop, both co-op farmers at the homestead at dusk, the SE barn &
// duck pond, and sleeping through to dawn.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

const press = (at: number, code: string, hold = 0.05) => `${at}:key_down:${code};${at + hold}:key_up:${code}`;

test("Duskacre Co-op vertical slice: title, field work, merchant shop, homestead, barn & pond, and dawn", async () => {
  const frames = ["title.png", "work.png", "shop.png", "homestead.png", "barn_pond.png", "dawn.png"] as const;
  const run = await runPlaytest({
    size: "1280x720",
    runs: 2,
    commands: [
      "0.3:screenshot:title.png",
      "0.4:show:playing",
      // Walk west through the open east gate to the west plot's edge and work a cell.
      press(0.5, "KeyA", 1.83),
      press(2.4, "Space"), "2.55:expect:state:harvested==1",
      press(2.7, "Space"), "2.85:expect:state:tilled==1",
      press(3.0, "Space"), "3.15:expect:state:watered==1",
      press(3.3, "Space"), "3.45:expect:state:sown==1",
      "3.5:screenshot:work.png",
      // Bring in the co-op partner and frame the dusk homestead (farmhouse, stall, well, mailbox, both farmers).
      "3.6:teleport:farmer-0:22.4,21.8",
      "3.65:gamepad:-@1",
      "3.95:expect:state:seated==2",
      "4.0:teleport:farmer-1:23.8,22.0",
      "4.05:look:25.6:24.1",
      "4.25:screenshot:homestead.png",
      // Frame the SE homestead: red barn, hay bales, lantern, duck pond, and meadow path.
      "4.35:look:34.2:7.8",
      "4.55:screenshot:barn_pond.png",
      // Sleep to dawn and let the dusk lamps fade out cleanly.
      "4.6:sleep",
      "4.7:expect:state:day==2",
      "4.75:look:25.6:24.1",
      "5.95:screenshot:dawn.png",
      // Open the merchant's seed shop last (warm cedar-wood UI and crisp pixel-art icons).
      "6.0:teleport:farmer-0:21.08,22.5",
      press(6.15, "KeyE"),
      "6.4:expect:state:visits==1",
      "6.5:screenshot:shop.png",
      "6.6:quit",
    ].join(";"),
    invariants: ["state:seated>=1", "state:pours0<=6"],
    require: [
      "a ripe crop is harvested",
      "a cell is tilled",
      "a cell is watered",
      "seeds are sown",
      "a second farmer joins",
      "a new day dawns",
    ],
    budget: budget("lights-2d"),
  });
  expect(run.quit, "the slice reached quit").toBe(true);
  expect(run.hashes[0], "the slice is deterministic on replay").toBe(run.hashes[1]);
  run.frame([...frames], () => {
    for (const f of frames) {
      const { width, height } = run.png(f);
      expect([width, height], `${f} is 1280x720`).toEqual([1280, 720]);
    }
  });
});
