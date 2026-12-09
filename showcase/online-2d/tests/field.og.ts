// The field's work and weather. A farmer harvests a ripe crop, tills the
// cell, waters it from the can and sows the bag's seeds; a night slept
// through grows it ripe for a second harvest. Rain soaks the ground and
// waters every tilled cell. A fresh breeze blows over the meadow, whose
// trees are drawn swaying (the frames show how they move).
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn { entities: { name: string | null; reason: string }[] }
interface Entity { components: { "og.Sprite": { sway: number } } }

const press = (at: number) => `${at}:key_down:Space;${at + 0.05}:key_up:Space`;

test("harvest, till, water, sow, and the crop grows by the next dawn", async () => {
  const run = await runPlaytest({
    size: "960x540",
    runs: 2,
    commands: [
      "0:show:playing",
      // West along the path to the plot's watered edge, facing its last column.
      "0.3:key_down:KeyA", "2.13:key_up:KeyA",
      press(2.3), "2.4:expect:state:harvested==1", "2.4:expect:state:crops0==1",
      press(2.6), "2.7:expect:state:tilled==1",
      press(2.9), "3.0:expect:state:watered==1", "3.0:expect:state:pours0==5",
      press(3.2), "3.3:expect:state:sown==1", "3.3:expect:state:seeds0==9",
      "3.4:screenshot:sown.png",
      "3.5:sleep", "3.6:expect:state:day==2",
      press(3.8), "3.9:expect:state:harvested==2", "3.9:expect:state:crops0==2",
      "4:quit",
    ].join(";"),
    invariants: ["state:seated==1", "state:pours0<=6"],
    require: ["a ripe crop is harvested", "a cell is tilled", "a cell is watered", "seeds are sown", "a new day dawns", "a watered crop grows at dawn"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0], "the field's work is the same on a replay").toBe(run.hashes[1]);
  run.frame("sown.png", () => {
    const { width, height } = run.png("sown.png");
    expect([width, height]).toEqual([960, 540]);
  });
});

test("rain waters the tilled soil", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: ["0:show:playing", "0.1:rain", "0.2:expect:state:raining==1", "3:expect:state:rained==1", "3:expect:state:wetness>=0.5", "3.1:quit"].join(";"),
    require: ["rain waters the field"],
    invariants: ["state:rained<=1"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0], "the rain falls the same on a replay").toBe(run.hashes[1]);
});

test("a fresh breeze blows over the meadow, whose trees are drawn swaying", async () => {
  const run = await runPlaytest({
    size: "960x540",
    runs: 2,
    // The frames are for the eye: the leaves between them are the wind's.
    commands: ["0:show:playing", "0.1:look:10:11.5", "0.1:wind:8", "2.0:screenshot:a.png", "2.05:dump_drawn:drawn.json", "2.05:dump_entity:tree-7:tree.json", "2.05:expect:state:wind==8", "2.25:screenshot:b.png", "2.3:quit"].join(";"),
    invariants: ["state:seated==1"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0]).toBe(run.hashes[1]);
  run.frame(["a.png", "b.png"], () => expect(run.png("a.png").width).toBe(960));
  const drawn = run.json<Drawn>("drawn.json").entities;
  for (const name of ["tree-7", "tree-8"]) expect(drawn.find((e) => e.name === name)?.reason, `${name} in the meadow is drawn`).toBe("drawn");
  expect(run.json<Entity>("tree.json").components["og.Sprite"].sway, "its leaves take the wind").toBe(1);
});
