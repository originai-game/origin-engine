// Played on one screen. A second pad brings in a couch partner: seat 1's
// farmer joins, walks on that pad's stick, fills its can at the well and
// harvests with its own buttons, while seat 0's keys keep their own farmer;
// the camera holds both. On a touch screen the HUD's stick walks the farmer
// and its Use button works the well.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

type Camera = { value: { position: [number, number, number] } };

test("a second pad brings in a couch partner who walks, fills a can and harvests on its own buttons", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0:show:playing",
      "0.2:dump_ui:solo.json",
      "0.3:gamepad:-@1", "0.6:expect:state:seated==2",
      "0.6:dump_ui:party.json",
      // East on seat 1's stick: only its farmer moves.
      "0.7:gamepad:-@1:1,0", "1.7:gamepad:-@1", "1.8:expect:state:x0==23", "1.8:expect:state:steps1>=2",
      "1.8:get:og.Camera:cam.json",
      // Its X at the well, then its A on a ripe crop.
      "1.9:teleport:farmer-1:24.4,20.9", "2.0:gamepad:x@1", "2.05:gamepad:-@1", "2.2:expect:state:used1==1", "2.2:expect:state:used0==0",
      "2.3:teleport:farmer-1:17.6,22.5", "2.4:gamepad:-@1:-1,0", "2.45:gamepad:-@1", "2.6:gamepad:a@1", "2.65:gamepad:-@1", "2.9:expect:state:crops1==1", "2.9:expect:state:crops0==0",
      "3:quit",
    ].join(";"),
    invariants: ["state:seated>=1"],
    require: ["a second farmer joins", "the well fills a can", "a ripe crop is harvested"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0], "the couch plays the same on a replay").toBe(run.hashes[1]);
  const seats = (file: string) => run.json<{ elements: { id: string }[] }>(file).elements.map((e) => e.id).filter((id) => id.startsWith("purse-")).sort();
  expect(seats("solo.json")).toEqual(["purse-0"]);
  expect(seats("party.json")).toEqual(["purse-0", "purse-1"]);
  // The view holds both: halfway between the farmers (x 23 and seat 1's).
  const cam = run.json<Camera>("cam.json").value.position;
  expect(cam[0], "the camera is between the farmers").toBeGreaterThan(23.5);
  expect(cam[0]).toBeLessThan(26);
});

test("on a touch screen the HUD's stick walks the farmer and its Use button works the well", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0:show:playing",
      // A tap makes touch the device: the stick and the buttons appear (UI pixels of a 1280x720 layout).
      "0.3:touch:1:down:640,300", "0.34:touch:1:up:640,300",
      // Drag the stick up: north.
      "0.6:touch:1:down:96,608", "0.65:touch:1:move:96,560", "0.7:touch:1:move:96,540", "1.7:touch:1:up:96,540",
      "1.75:expect:state:walked<=-1", "1.75:expect:state:steps0>=2",
      "1.8:teleport:farmer-0:24.4,20.9", "2.0:touch:1:down:1092,616", "2.05:touch:1:up:1092,616", "2.2:expect:state:used0==1",
      "2.3:quit",
    ].join(";"),
    require: ["a farmer steps", "the well fills a can"],
    budget: budget("lights-2d"),
  });
  expect(run.hashes[0], "the touches play the same on a replay").toBe(run.hashes[1]);
});
