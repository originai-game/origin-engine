// The runner's moves (src/runner.ts, src/input.ts): running on keys through
// the first embers and into a crate it shoves, its run clip's steps, jumping,
// when in its tick each press went down, a jump pressed before landing taken
// on landing within the action's buffer and one pressed too early lost, a
// jump taken in coyote time off the mound's edge, a dash, a run on a pad's
// stick and one on the touch stick. The meadow shows the runner, dash and shard count.
import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";

test("the runner runs, jumps in coyote time and from a buffered press, dashes, and runs on a pad and a touch stick", async () => {
  const run = await runPlaytest({
    runs: 2,
    invariants: ["entity:hero:og.Transform.position.y>-5", "state:hp>=1"],
    require: [
      "a jump is taken in coyote time",
      "a buffered jump is taken on landing",
      "a runner dashes",
      "a runner picks up an ember",
      "a runner shoves a crate",
      "the view follows the runner",
      "loading is done",
    ],
    commands: timeline([
      [0.05, "show:playing"],
      [0.3, "expect:state:grounded==1"],
      // Keys: run right through the first embers and into the first crate, shoving it.
      [0.4, "key_down:KeyD"],
      [1.7, "key_up:KeyD"],
      [1.75, "expect:state:x>12"],
      [1.75, "expect:state:steps>=2"],
      [1.8, "expect:state:embers>=1"],
      // Two jumps from rest on flat ground (x 6), each a jump, an air jump, and a press while falling
      // with no air jump left. A key press carries its time in the tick (ActionState.pressedAt): 0.2 of
      // a tick after tick 126 and 0.3 of a tick before tick 144 report +3.33 ms and -5 ms, each within
      // 1 ms. The jump's bufferTicks is 8 and the falls land on ticks 177 and 311: the first press, on
      // tick 169, is taken on landing 8 ticks later and only once; the second, on tick 302, is 9 ticks
      // early, gone by the landing, and the runner stays down.
      [1.8, "teleport:hero:6,5.2"],
      [126.2 / 60, "key_down:Space"],
      [2.15, "expect:state:jumpAt>0.00233"],
      [2.15, "expect:state:jumpAt<0.00433"],
      [2.2, "key_up:Space"],
      [143.7 / 60, "key_down:Space"],
      [2.42, "expect:state:jumpAt>-0.006"],
      [2.42, "expect:state:jumpAt<-0.004"],
      [2.42, "expect:state:jumpPresses==2"],
      [2.45, "key_up:Space"],
      [2.5, "expect:state:y>8"],
      [169 / 60, "key_down:Space"],
      [174 / 60, "key_up:Space"],
      [3.1, "expect:state:jumpWait==8"],
      [3.1, "expect:state:jumpsTaken==3"],
      [260 / 60, "key_down:Space"],
      [266 / 60, "key_up:Space"],
      [278 / 60, "key_down:Space"],
      [281 / 60, "key_up:Space"],
      [302 / 60, "key_down:Space"],
      [307 / 60, "key_up:Space"],
      [5.4, "expect:state:jumpPresses==6"],
      [5.4, "expect:state:jumpsTaken==5"],
      [5.4, "expect:state:grounded==1"],
      // Off the mound's edge: the jump comes just after the feet leave it.
      [5.5, "teleport:hero:29.3,7.1"],
      [6, "key_down:KeyD"],
      [6.28, "key_down:Space"],
      [6.4, "key_up:Space"],
      [6.5, "expect:state:y>9"],
      [6.8, "key_up:KeyD"],
      // A dash.
      [7.4, "key_down:ShiftLeft"],
      [7.45, "expect:state:vx>10"],
      [7.5, "key_up:ShiftLeft"],
      [8.1, "screenshot:meadow.png"],
      [8.1, "dump_ui:meadow-ui.json"],
      [8.1, "expect:entity:hero:within:0,0,1280,720"],
      // A pad's stick, then the touch stick.
      [8.2, "get:hero.og.Transform:before-pad.json"],
      [8.2, "gamepad:-:0.9,0"],
      [8.8, "gamepad:-:0,0"],
      [8.8, "get:hero.og.Transform:after-pad.json"],
      // A first touch brings the touch controls up; the second lands on the stick and pushes it right.
      [8.9, "touch:1:down:100,600"],
      [8.95, "touch:1:up:100,600"],
      [9.1, "touch:1:down:touch-move"],
      [9.15, "touch:1:move:200,614"],
      [9.7, "get:hero.og.Transform:after-touch.json"],
      [9.7, "touch:1:up:200,614"],
      [9.8, "quit"],
    ]),
  });
  expect(run.hashes[0], "two runs of the script end on one hash").toBe(run.hashes[1]);
  const x = (file: string) => run.json<{ value: { position: [number, number, number] } }>(file).value.position[0];
  expect(x("after-pad.json"), "the pad's stick runs the runner right").toBeGreaterThan(x("before-pad.json") + 1);
  expect(x("after-touch.json"), "the touch stick runs the runner right").toBeGreaterThan(x("after-pad.json") + 1);
  run.frame("meadow.png", () => {
    const { width, height } = run.png("meadow.png");
    const ui = run.json<{ elements: Array<{ opening?: string; text: string; x: number; y: number; width: number; clipped: boolean }> }>("meadow-ui.json");
    const top = ui.elements.filter((e) => !e.clipped && e.y >= 0 && e.y < height / 6);
    expect(top.some((e) => e.opening === "dash" && e.x >= 0 && e.x < width / 4), "dash status at top left").toBe(true);
    expect(top.some((e) => /^[1-9]\d*\/\d+$/.test(e.text) && e.x > width * 0.75 && e.x + e.width <= width), "collected shards at top right").toBe(true);
  });
});
