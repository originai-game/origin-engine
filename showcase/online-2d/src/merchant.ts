// The merchant by the path. He keeps his stall, strolls the yard and walks
// back (og.ai's behaviour content/ai/merchant.ts, moved by og.NavAgent on a
// grid of the farm's map, og.nav.gridFromTilemap). He buys crops and sells
// seeds at the goods table's prices: the shop's orders are one-tick orders
// (src/input.ts) every peer applies. A farmer who comes to him is
// remembered (og.mind), and his greeting is asked of the host's mind
// (og.mind.request): without one he says his own line (src/hud.tsx).
import { og, defineResource, defineSystem, str, u32, type World } from "@origingame/engine";
import { farmerOf } from "./farmers.ts";
import { good, goodOf } from "./goods.ts";
import { VERB, seatOrders } from "./input.ts";
import { must } from "./state.ts";
import { PLACE, Yard } from "./yard.ts";
import { farmMap } from "./farm.ts";

/** The shop's tally, his greeting as the host's mind gave it, and the request for it. */
export const Shop = defineResource("FarmShop", { bought: u32(), sold: u32(), refused: u32(), visits: u32(), seen: u32(), lineReq: u32(), line: str(96), unanswered: u32(), context: u32() });

/** Where his stall stands. */
const STALL = { x: 20.4, y: 21.2 };

export function startMerchant(world: World): void {
  const sheet = must(og.load.flipbook(world, "base/farmer/farmer"));
  const merchant = must(world.spawn({ name: "merchant", position: { x: STALL.x, y: STALL.y, z: 0 } }));
  must(world.insert(merchant, og.Sprite, { width: sheet.frameWidth / 16, height: sheet.frameHeight / 16, sortY: true, shadow: 0.4, color: { r: 0.7, g: 1.05, b: 0.75 } }));
  must(world.insert(merchant, og.Flipbook, { sheet: sheet.sheet, clip: og.anim.clip(sheet, "walk"), speed: 0.8 }));
  must(world.insert(merchant, og.Interactable, {}));
  const grid = must(og.nav.gridFromTilemap(world, { entity: farmMap(world), layers: ["ground"] }));
  must(world.insert(merchant, og.NavAgent, { nav: grid, speed: 1.1, radius: 0.3 }));
  const behaviour = must(og.ai.load(world, "base/ai/merchant"));
  must(world.insert(merchant, og.AiAgent, { behaviour: behaviour.behaviour, thinkEveryTicks: 6 }));
}

/** Back to the title: the merchant goes and his grid is freed (startMerchant makes both again). */
export function freeMerchant(world: World): void {
  const merchant = world.find("merchant");
  if (merchant === null) return;
  const grid = must(world.get(merchant, og.NavAgent)).nav;
  must(world.despawn(merchant));
  must(og.nav.destroy(world, grid));
}

/** The shop's orders on every peer; a visit remembered and a greeting asked. */
export const Trade = defineSystem(
  "Trade",
  { reads: [og.PlatformAnswered], writes: [Shop], access: { resources: [og.Lockstep, Yard], write: [og.Container, og.ItemStack] } },
  (_q, _t, world) => {
    const shop = must(world.resource(Shop));
    for (const [verb, buying] of [[VERB.buy, true], [VERB.sell, false]] as const) {
      for (const o of seatOrders(world, verb)) {
        const f = farmerOf(world, o.player);
        if (f === null || o.item === null || o.count <= 0) continue;
        const row = goodOf(world, o.item);
        const coin = good(world, "coin");
        const ok = buying
          ? row.price > 0 && og.inventory.craft(world, f, { inputs: [{ item: coin, count: row.price * o.count }], outputs: [{ item: o.item, count: o.count }] }).ok
          : row.worth > 0 && og.inventory.craft(world, f, { inputs: [{ item: o.item, count: o.count }], outputs: [{ item: coin, count: row.worth * o.count }] }).ok;
        if (!ok) {
          shop.refused += 1;
          continue;
        }
        if (buying) shop.bought += o.count;
        else shop.sold += o.count;
        og.assert.reachable(buying ? "seeds are bought from the merchant" : "crops are sold to the merchant");
      }
    }
    // A visit: he remembers the farmer, and asks the host's mind how to greet them.
    const y = must(world.resource(Yard));
    const merchant = world.find("merchant");
    if (merchant !== null && y.uses0 + y.uses1 !== shop.seen) {
      shop.seen = y.uses0 + y.uses1;
      if (y.used0 === PLACE.merchant || y.used1 === PLACE.merchant) {
        shop.visits += 1;
        must(og.mind.remember(world, merchant, "visit", `a farmer came to the stall on visit ${shop.visits}`, 0.5));
        shop.context = JSON.stringify(og.mind.context(world, merchant, 6, 4)).length;
        if (og.mind.dispatchAction(world, merchant, { action: "greet" }).accepted) {
          shop.lineReq = must(og.mind.request(world, merchant, { prompt: "Greet the farmer at your seed stall in one short line.", radius: 6, maxMemories: 4 }));
          og.assert.reachable("the merchant is asked for a greeting");
        }
      }
    }
    for (const ev of world.events(og.PlatformAnswered)) {
      if (ev.request !== shop.lineReq || shop.lineReq === 0) continue;
      const r = og.platform.result(world, ev.request);
      if (r === null) continue;
      if (r.ok) shop.line = String((r.data as Record<string, unknown> | null)?.["text"] ?? "").slice(0, 96);
      else {
        shop.unanswered += 1;
        og.assert.reachable("the merchant greets in his own words when no mind answers", { code: r.error?.code ?? "" });
      }
    }
  },
);

export function shopFacts(world: World) {
  const s = must(world.resource(Shop));
  const m = world.find("merchant");
  const p = m === null ? null : must(world.get(m, og.Transform)).position;
  return {
    shopBought: s.bought, shopSold: s.sold, shopRefused: s.refused, visits: s.visits, greeted: s.line.length > 0 ? 1 : 0, unanswered: s.unanswered, context: s.context,
    memories: m === null ? 0 : og.mind.recall(world, m, 8).length,
    strolled: p === null ? 0 : Math.round(Math.sqrt((p.x - STALL.x) ** 2 + (p.y - STALL.y) ** 2) * 100) / 100,
  };
}
