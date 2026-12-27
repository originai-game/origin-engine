// A playtest played in a room (PlaytestDesc.room): each place runs its own
// script in its own process, and all of them end on one world.
import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";

test("two places with their own scripts play one lockstep world and keep their own files", async () => {
  const first = timeline([[0, "bot:1"], [2.5, "get:seat-0.og.PlayerInput:first.json"], [3, "quit"]]);
  const second = timeline([[0, "bot:1"], [2.5, "get:seat-1.og.PlayerInput:second.json"], [3, "quit"]]);
  const run = await runPlaytest({
    commands: first,
    room: { players: 2, commands: [first, second], name: "pair" },
    require: ["both seats supply inputs"],
  });
  expect(run.peers).toHaveLength(1);
  const peer = run.peers[0]!;
  expect([run.lockstep?.running, peer.lockstep?.running]).toEqual([true, true]);
  expect([run.lockstep?.desync, peer.lockstep?.desync]).toEqual([null, null]);
  expect(peer.netHash, "both worlds end on one hash").toBe(run.netHash);
  expect([run.lockstep?.peer, peer.lockstep?.peer].sort()).toEqual([0, 1]);
  expect(run.files).toContain("first.json");
  expect(run.files).not.toContain("second.json");
  expect(peer.files).toContain("second.json");
});
