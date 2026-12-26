// The arena (src/arena.ts, src/camera.ts): the plate wakes the golem, it
// slams on its rig's impact event, the blade's blows break it, time slows
// as it falls apart, the door at the foot of the wall opens and the vault
// beyond grows to its depth, and a runner walks through into it.
import { expect, test } from "bun:test";
import { runPlaytest, timeline, type At } from "@origingame/engine/playtest";

const slashes = (from: number, count: number, every: number) =>
  Array.from({ length: count }, (_, i): At[] => [[from + i * every, "key_down:KeyJ"], [from + i * every + 0.05, "key_up:KeyJ"]]).flat();

test("the plate wakes the guardian, it slams, the blade breaks it, the door opens and the vault grows", async () => {
  const run = await runPlaytest({
    runs: 2,
    invariants: ["state:guardianHp>=0", "state:vaultWidth<=16"],
    require: [
      "the plate wakes the guardian",
      "the guardian slams",
      "a blade strikes the guardian",
      "the guardian breaks and the door opens",
      "the vault opens to its depth",
    ],
    commands: timeline([
      [0.05, "ui:activate:#newgame"],
      [0.28, "dump_ui:dormant.json"],
      [0.3, "teleport:hero:112,5.3"],
      [0.6, "expect:state:guardian==1"],
      [0.6, "dump_ui:awake.json"],
      [0.7, "teleport:hero:130.4,5.3"],
      [0.9, "key_down:KeyA"],
      [0.95, "key_up:KeyA"],
      ...slashes(1.1, 16, 0.3),
      [6, "expect:state:guardian==3"],
      [6, "expect:state:doorOpen==1"],
      [6, "dump_ui:broken.json"],
      [6, "screenshot:arena.png"],
      [6, "expect:entity:hero:within:0,0,1280,720"],
      [6, "expect:entity:guardian:within:0,0,1280,720"],
      [8, "expect:state:vaultWidth==16"],
      [8.1, "teleport:hero:143,5.3"],
      [8.2, "key_down:KeyD"],
      [9.6, "key_up:KeyD"],
      [9.7, "expect:state:x>151"],
      [9.8, "quit"],
    ]),
  });
  expect(run.hashes[0], "two runs of the script end on one hash").toBe(run.hashes[1]);
  const words = (file: string) => run.json<{ elements: { opening?: string; text?: string }[] }>(file).elements.flatMap((e) => [e.opening, e.text]);
  expect(words("dormant.json")).toEqual(expect.arrayContaining(["hearts", "dash"]));
  expect(words("dormant.json"), "hearts alone show vitality").not.toContain("5/5");
  expect(words("dormant.json")).not.toContain("Guardian");
  expect(words("awake.json")).toContain("Guardian");
  expect(words("awake.json")).toContain("Watching");
  expect(words("broken.json")).not.toContain("Guardian");
  run.frame("arena.png", () => {
    expect(run.png("arena.png").width, "the frame is drawn at the run's size").toBe(1280);
  });
});
