// Two runners in lockstep (src/seats.ts, src/input.ts): in a room of two
// peers the second runner joins when lockstep starts, each runner plays from
// its own seat's input, and both peers end on one world; the host's frame
// draws both runners.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("two peers play two runners in one lockstep world", async () => {
  const host = "show:playing;wait:0.5;key_down:KeyD;wait:1.5;key_up:KeyD;wait:0.9;screenshot:pair.png;expect:entity:hero:within:0,0,1280,720;expect:entity:hero-2:within:0,0,1280,720;wait:0.1;get:hero.og.Transform:hero.json;get:hero-2.og.Transform:hero-2.json;wait:0.1;quit";
  const guest = "show:playing;wait:0.5;key_down:KeyA;wait:1;key_up:KeyA;wait:1.5;get:hero.og.Transform:hero.json;get:hero-2.og.Transform:hero-2.json;wait:0.1;quit";
  const run = await runPlaytest({
    commands: host,
    room: { players: 2, commands: [host, guest], name: "coop" },
    invariants: ["state:hp>=0"],
    require: ["a second runner joins in lockstep"],
  });
  const peer = run.peers[0]!;
  expect(run.lockstep?.running === true && peer.lockstep?.running === true, "both worlds ran lockstep").toBe(true);
  expect([run.lockstep?.desync, peer.lockstep?.desync], "no tick desynchronized").toEqual([null, null]);
  expect(peer.netHash, "both worlds end on one hash").toBe(run.netHash);
  const x = (r: typeof run, file: string) => r.json<{ value: { position: [number, number, number] } }>(file).value.position[0];
  // The run's place held right, its peer's left: the runner of the run's seat went right of the other.
  const [right, left] = run.lockstep?.peer === 0 ? ["hero.json", "hero-2.json"] : ["hero-2.json", "hero.json"];
  expect(x(run, right) - x(run, left), "each seat's runner went its own way").toBeGreaterThan(4);
  expect(x(peer, "hero.json"), "both peers see the first runner in one place").toBe(x(run, "hero.json"));
  // The host's frame: both runners on screen (expect steps).
  run.frame("pair.png", () => {
    expect(run.png("pair.png").width, "the frame is drawn at the run's size").toBe(1280);
  });
});
