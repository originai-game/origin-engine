// The keeper's chest as `og test` plays it: the explorer gathers the hearth's
// whole cache (partial pickups fill the satchel's four slots), the charm is
// refused into a full satchel with nothing changed, shards go into the chest,
// a stack is split and merged back, forging is refused without room and done
// once there is, and the omens roll a loot line. Two runs end on one hash.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget, ISLAND_PASSES } from "./budget.ts";

interface GetDump<T> {
  value: T;
}

test("a full satchel refuses the charm, the chest takes shards, splits and merges, forging needs room, the omens roll", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["everything lying in the hearth's cache was gathered"],
    invariants: ["state:shards<=36", "state:chestCharm<=1", "state:refused<=2"],
    budget: budget(ISLAND_PASSES),
    commands: [
      "0.05:show:playing",
      // Sprint over the ember's cache: the ember and all thirty shards, twelve to a slot.
      "0.35:key_down:ShiftLeft",
      "0.35:key_down:KeyW",
      "1.3:key_up:KeyW",
      "1.3:key_up:ShiftLeft",
      "1.6:expect:state:relics==1",
      "1.6:expect:state:shards==30",
      "1.6:expect:state:hearthLying==0",
      "1.6:expect:state:chestShards==4",
      // The charm does not fit: refused, and nothing moved.
      "1.7:take_charm",
      "1.8:expect:state:refused==1",
      "1.8:expect:state:chestCharm==1",
      "1.8:expect:state:shards==30",
      "1.8:expect:state:chestShards==4",
      "1.9:deposit",
      "2.0:expect:state:chestShards==10",
      "2.0:expect:state:shards==24",
      "2.1:sort_chest",
      "2.2:expect:state:split==3",
      "2.2:expect:state:merged==3",
      "2.2:expect:state:chestShards==10",
      // A sigil needs a slot of its own: the satchel has none.
      "2.3:forge",
      "2.4:expect:state:refused==2",
      "2.4:expect:state:sigils==0",
      "2.5:stash",
      "2.6:expect:state:chestShards==16",
      "2.7:forge",
      "2.8:expect:state:sigils==1",
      "2.8:expect:state:shards==16",
      "2.9:omens",
      "3.0:get:Chest:omens.json",
      "3.1:quit",
    ].join(";"),
  });
  const omens = run.json<GetDump<{ omens: number; omenSum: number }>>("omens.json").value;
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "two runs end on one hash").toBe(run.hashes[1]!);
  expect(omens.omens, "five omens are drawn").toBe(5);
  expect(omens.omenSum, "each omen is one to ten shards or two sigils").toBeGreaterThanOrEqual(5);
  expect(omens.omenSum).toBeLessThanOrEqual(50);
});
