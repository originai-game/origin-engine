import { og, defineResource, defineSystem, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, pressed, sound, cyan, gold } from "./kit-support.ts";
import { cardHud } from "./hud-state.ts";

// An authored deck, deliberately visible to its owner; replace this with a seeded shuffle.
const DECK = [6, 5, 3, 7, 4, 9, 2, 8, 10, 1, 5, 6];
const Run = defineResource("CardRun", { total: u32(11), dealer: u32(10), next: u32(2), draws: u32(), ended: u32() });
const Play = defineSystem("KitCards", { state: "session", value: "playing", reads: [og.Input], writes: [Run, og.Transform, og.Sprite] }, (_q, _time, world) => {
  const r = must(world.resource(Run)); if (r.ended) return;
  if (pressed(world, "interact")) {
    const value = DECK[r.next % DECK.length]!; r.next++; r.total += value; r.draws++;
    rect(world, `card-${r.draws}`, -5 + r.draws * 1.4, -1, 1.1, 1.6, cyan); sound(world);
    og.assert.reachable("card drawn");
    if (r.total > 21) r.ended = 2;
  }
  if (pressed(world, "act")) {
    while (r.dealer < 17) { r.dealer += DECK[r.next % DECK.length]!; r.next++; }
    r.ended = r.dealer > 21 || r.total > r.dealer ? 1 : r.total === r.dealer ? 3 : 2;
    og.assert.reachable("hand settled");
  }
  must(cardHud(world).set({ total: r.total, dealer: r.dealer, draws: r.draws, ended: r.ended }));
});
export const kit = {
  resources: [Run], systems: [Play], commands: {},
  start(world: World) { setup(world); cardHud(world); rect(world, "initial-hand", -4, -1, 1.1, 1.6, cyan); rect(world, "dealer-hand", -4, 2, 1.1, 1.6, gold); },
  facts(world: World) { const r = must(world.resource(Run)); return { total: r.total, dealer: r.dealer, draws: r.draws, ended: r.ended }; },
};
