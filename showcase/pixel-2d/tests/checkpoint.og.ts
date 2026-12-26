// Saving and starting again (src/checkpoint.ts, src/main.ts): before the
// shrine a fallen runner stands up at the start; the shrine kindles and
// saves; a runner burnt and then fallen out of the cavern afterwards comes
// back as it was at the shrine, whole, its embers with it; and quitting to the menu starts a world
// that is a fresh start's.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a fall before the shrine stands the runner up at the start; after it, going down restores the shrine's moment", async () => {
  const run = await runPlaytest({
    runs: 2,
    invariants: ["state:hp<=5", "state:restores<=3"],
    require: [
      "a fallen runner stands up at the start",
      "a runner kindles the shrine",
      "the world comes back to the shrine",
    ],
    commands: [
      "wait:0.05;show:playing",
      // Out of the level: back to the start.
      "wait:0.25;teleport:hero:40,-4",
      "wait:0.2;expect:state:respawns==1",
      "expect:state:x<8",
      // Up to the shrine with an ember: it kindles and saves.
      "wait:0.1;teleport:hero:10,5.3",
      "wait:0.3;expect:state:embers>=1",
      "wait:0.1;teleport:hero:99.2,5.3",
      "wait:0.4;expect:state:kindled==1",
      "screenshot:shrine.png",
      "expect:entity:shrine-altar:within:0,0,1280,720",
      "expect:entity:shrine-crown:within:0,0,1280,720",
      "expect:entity:shrine-heart:within:0,0,1280,720",
      "expect:entity:hero:within:0,0,1280,720",
      // Burnt in the lava, then out of the cavern: the world comes back to the shrine's moment, whole.
      "wait:0.1;teleport:hero:91,3.4",
      "wait:0.5;expect:state:hp<5",
      "wait:0.1;teleport:hero:120,-4",
      "wait:0.4;expect:state:restores==1",
      "expect:state:embers>=1",
      "expect:state:hp==5",
      "expect:state:x<102",
      "wait:0.1;quit",
    ].join(";"),
  });
  expect(run.hashes[0], "two runs of the script end on one hash").toBe(run.hashes[1]);
  // The shrine's frame: the kindled shrine and the runner beside it on screen (expect steps).
  run.frame("shrine.png", () => {
    expect(run.png("shrine.png").width, "the frame is drawn at the run's size").toBe(1280);
  });
});

test("quitting to the menu starts the cavern afresh", async () => {
  const run = await runPlaytest({
    invariants: ["state:hp>=0"],
    require: ["the cavern starts afresh"],
    commands: [
      "wait:0.05;show:playing",
      "wait:0.15;key_down:KeyD",
      "wait:1.3;key_up:KeyD",
      "wait:0.1;teleport:hero:99.2,5.3",
      "wait:0.4;expect:state:kindled==1",
      "wait:0.4;menu",
      "wait:0.4;expect:state:kindled==0",
      "wait:0.2;quit",
    ].join(";"),
    // The menu command at 2.4 s: its restarted world is checked a tick later.
    restart: { at: 2.4 + 1 / 60 },
  });
  expect(run.restart?.ok, `the restarted world is a fresh start's: ${run.restart?.first ?? ""}`).toBe(true);
});
