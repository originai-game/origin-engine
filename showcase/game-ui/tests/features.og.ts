// The engine features the village plays on, each named in its test's title:
// the satchel and the healer's cauldron (og.systems.inventory), the
// cauldron's recipes (og.table), the Strike's press timing and buffer
// (og.input) and the built-in screens by pointer and touch (og.ui). Each run
// plays twice and ends on one world hash.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// Standing on a herb of the square (content/kit/stage.ts) gathers it.
const ON_HERB = ["-3.2,0.8,-4.2", "-6.0,0.8,-8.4", "-5.6,0.8,5.2"];

test("inventory: pickups fill the satchel, moves are all or nothing, a brew needs room, loot replays", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["herb gathered"],
    commands: [
      "0.1:kit_new",
      // The cauldron starts with bread and the ember in two of its three slots.
      "1.1:expect:state:potBread==2",
      "1.1:expect:state:potEmber==1",
      "1.1:expect:state:bagBread==3",
      "1.1:expect:state:bagHerb==0",
      // Three herbs walked over: each pickup's sensor puts it in the satchel.
      `1.15:teleport:kit-player:${ON_HERB[0]}`,
      `1.45:teleport:kit-player:${ON_HERB[1]}`,
      `1.75:teleport:kit-player:${ON_HERB[2]}`,
      "2.1:expect:state:bagHerb==3",
      // The three into the cauldron's free slot: it is full.
      "2.15:cauldron_put:herb:3",
      "2.2:expect:state:potHerb==3",
      "2.2:expect:state:bagHerb==0",
      // The lantern has no slot there: refused, neither side changes.
      "2.25:cauldron_put:lantern:1",
      "2.3:expect:state:refused==1",
      "2.3:expect:state:bagLantern==1",
      "2.3:expect:state:potHerb==3",
      "2.3:expect:state:potBread==2",
      // A tonic takes two of the three herbs and has no slot for its elixir: refused, nothing used.
      "2.35:cauldron_brew",
      "2.4:expect:state:refused==2",
      "2.4:expect:state:potHerb==3",
      "2.4:expect:state:potElixir==0",
      // The bread taken out frees a slot: the tonic brews.
      "2.45:cauldron_take:bread",
      "2.5:expect:state:bagBread==5",
      "2.5:expect:state:potBread==0",
      "2.55:cauldron_brew",
      "2.6:expect:state:brewed==1",
      "2.6:expect:state:potHerb==1",
      "2.6:expect:state:potElixir==1",
      // Two of the satchel's five bread split off and merged back.
      "2.65:satchel_split:bread:2",
      "2.7:expect:state:split==2",
      "2.7:expect:state:merged==2",
      "2.7:expect:state:bagBread==5",
      // Five draws of the guardian's loot: the key's zero weight is never drawn.
      "2.75:loot_roll",
      "2.8:expect:state:rolled==5",
      "2.8:expect:state:rollKeys==0",
      "2.8:expect:state:rollSum>=5",
      "2.8:expect:state:rollSum<=15",
      "2.85:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[1]).toBe(run.hashes[0]!);
}, 120_000);

test("data tables: a recipe names item rows by handle, a live edit keeps handles, a bad row is refused by field", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0.1:kit_new",
      // The cauldron's tonic, read through its handle; its herb's limit two tables away; its name in both languages.
      "1.1:expect:state:brewUses==2",
      "1.1:expect:state:brewInputStack==8",
      "1.1:expect:state:brewName==Herbal Tonic",
      "1.1:expect:state:missing==0",
      "1.15:lang:zh",
      "1.2:expect:state:brewName==草药补剂",
      "1.25:lang:en",
      // Reordered, the tonic dearer: the held handle reads the new row.
      "1.3:recipes_edit",
      "1.35:expect:state:sameHandle==1",
      "1.35:expect:state:brewUses==3",
      // A word in a number field: refused naming it, the edited recipes kept.
      "1.4:recipes_bad",
      "1.45:expect:state:refusals==1",
      "1.45:expect:state:refusedField==1",
      "1.45:expect:state:brewUses==3",
      // The tonic's row gone: the cauldron's handle is what og.table.missing names.
      "1.5:recipes_drop",
      "1.55:expect:state:missing==1",
      "1.6:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[1]).toBe(run.hashes[0]!);
}, 120_000);

test("input timing: a Strike carries when in its tick it was pressed, and a buffered Strike is taken once", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0.1:kit_new",
      // 150.2 and 209.7 ticks: the steps round to ticks 150 and 210, 0.2 of a tick after and 0.3 before.
      `${150.2 / 60}:key_down:KeyJ`,
      "2.6:key_up:KeyJ",
      "2.6:expect:state:strikes==1",
      "2.6:expect:state:strikeAt>0.00233",
      "2.6:expect:state:strikeAt<0.00433",
      "2.6:expect:state:swings==1",
      `${209.7 / 60}:key_down:KeyJ`,
      "3.55:key_up:KeyJ",
      "3.6:expect:state:strikes==2",
      "3.6:expect:state:strikeAt>-0.006",
      "3.6:expect:state:strikeAt<-0.004",
      "3.6:expect:state:swings==2",
      // A Strike pressed 15 ticks into a 19-tick swing waits in its 8-tick buffer and swings once the first ends.
      "4.0:key_down:KeyJ", "4.05:key_up:KeyJ",
      "4.25:key_down:KeyJ", "4.3:key_up:KeyJ",
      "4.7:expect:state:swings==4",
      // One pressed 2 ticks in has gone 8 ticks later, before the swing ends: no second swing.
      `${300 / 60}:key_down:KeyJ`, `${301 / 60}:key_up:KeyJ`,
      `${302 / 60}:key_down:KeyJ`, `${303 / 60}:key_up:KeyJ`,
      "5.7:expect:state:swings==5",
      "5.75:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[1]).toBe(run.hashes[0]!);
}, 120_000);
