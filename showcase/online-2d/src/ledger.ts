// The order board and the farm ledger, kept by the game's server
// (server/main.ts, og.server). Opening the mailbox asks the board for the
// day's order and the ledger for its totals; at the mailbox a farmer ships the crops it asks for out of the bag,
// and the ledger counts them. An order filled pays its reward, which the
// shipping peer turns into a one-tick order every peer applies: the coins
// land in the shipper's bag. Only the shipping seat's own peer calls the
// server, so a room ships once. In a room the board is not asked: a server
// answer reaches one peer's world alone, and lockstep hashes it.
import { og, defineResource, defineSystem, str, u32, type World } from "@origingame/engine";
import { Daylight } from "./daylight.ts";
import { farmerOf } from "./farmers.ts";
import { good } from "./goods.ts";
import { FarmCommand, VERB, seatOrders } from "./input.ts";
import { must, type Command } from "./state.ts";
import { PLACE, Yard } from "./yard.ts";

/** The day's order as the board answered it, the ledger's totals, and the requests in flight (issued on the same ticks on every peer). */
export const Ledger = defineResource("FarmLedger", {
  boardReq: u32(), totalReq: u32(), reportReq: u32(), seen: u32(),
  day: u32(), crop: str(24), count: u32(), reward: u32(), shipped: u32(),
  days: u32(), total: u32(), filled: u32(), notices: u32(), reported: u32(), refused: u32(), error: str(48),
});

type Data = Record<string, unknown>;

/** Whether this world plays outside a room, where a server answer is its own. */
const alone = (world: World) => og.platform.roomInfo(world).state === "none";


/** A seat's delivery: the order's crops leave its bag on every peer; its own peer tells the server. */
export const Deliver = defineSystem(
  "Deliver",
  { writes: [Ledger], access: { resources: [og.Lockstep, Daylight, Yard], write: [og.Container, og.ItemStack] } },
  (_q, _t, world) => {
    const l = must(world.resource(Ledger));
    const y = must(world.resource(Yard));
    if (y.uses0 + y.uses1 !== l.seen) {
      l.seen = y.uses0 + y.uses1;
      if ((y.used0 === PLACE.mailbox || y.used1 === PLACE.mailbox) && alone(world)) {
        l.boardReq = must(og.server.query(world, "board.today", { day: must(world.resource(Daylight)).day }));
        l.totalReq = must(og.server.query(world, "ledger.total", {}));
      }
    }
    for (const o of seatOrders(world, VERB.deliver)) {
      const f = farmerOf(world, o.player);
      if (f === null || l.crop === "" || l.day !== must(world.resource(Daylight)).day || l.shipped >= l.count) continue;
      const crop = good(world, l.crop);
      const n = Math.min(og.inventory.count(world, f, crop), l.count - l.shipped);
      if (n === 0) continue;
      must(og.inventory.remove(world, f, crop, n));
      l.shipped += n;
      og.assert.reachable("crops are shipped to the order board", { seat: o.player, n });
      if (o.player === must(world.resource(og.Lockstep)).localPlayer) must(og.server.mutate(world, "ledger.ship", { day: l.day, crop: l.crop, count: n }));
    }
  },
);

/** The server's answers read into Ledger; its notices counted. */
export const LedgerAnswers = defineSystem(
  "LedgerAnswers",
  { reads: [og.ServerAnswered, og.ServerNotice], writes: [Ledger] },
  (_q, _t, world) => {
    if (!alone(world)) return;
    const l = must(world.resource(Ledger));
    for (const ev of world.events(og.ServerAnswered)) {
      const r = og.server.result(world, ev.request);
      if (r === null) continue;
      if (!r.ok) {
        l.refused += 1;
        l.error = og.fitText(`${r.error?.code ?? ""}: ${r.error?.message ?? ""}`, 48);
        continue;
      }
      const d = r.data as Data;
      if (ev.request === l.boardReq) {
        // A board query sent before a shipment can answer after it.
        const day = Number(d["day"]);
        const shipped = Math.max(day === l.day ? l.shipped : 0, Number(d["shipped"]));
        Object.assign(l, { day, crop: String(d["crop"]), count: Number(d["count"]), reward: Number(d["reward"]), shipped });
        og.assert.reachable("the order board answers");
      } else if (ev.request === l.totalReq || ev.request === l.reportReq) {
        Object.assign(l, { days: Number(d["days"]), total: Number(d["shipped"]), filled: Number(d["filled"]) });
        if (ev.request === l.reportReq) l.reported += 1;
      }
    }
    for (const ev of world.events(og.ServerNotice)) {
      const n = og.server.notice(world, ev.notice);
      if (n === null || n.name !== "order.filled") continue;
      l.notices += 1;
      og.assert.reachable("the server says an order is filled");
    }
  },
);

/** A filled order's reward, read without writing the world, becomes a one-tick order: every peer pays the shipper. */
export const Rewards = defineSystem(
  "Rewards",
  { reads: [og.ServerAnswered], access: { resources: [og.Lockstep] } },
  (_q, _t, world) => {
    for (const ev of world.events(og.ServerAnswered)) {
      const r = og.server.result(world, ev.request);
      const d = (r?.ok ? r.data : null) as Data | null;
      if (d === null || d["filled"] !== true) continue;
      must(og.net.command(world, FarmCommand, { verb: VERB.gift, item: good(world, "coin"), count: Number(d["reward"]) }));
      og.assert.reachable("a filled order pays its reward");
    }
  },
);

export function ledgerFacts(world: World) {
  const l = must(world.resource(Ledger));
  return { orderDay: l.day, orderCount: l.count, orderShipped: l.shipped, ledgerDays: l.days, ledgerFilled: l.filled, ledgerNotices: l.notices, serverPending: og.server.info(world).pending, reported: l.reported, serverRefused: l.refused, serverUp: og.server.info(world).connected ? 1 : 0 };
}

export const ledgerCommands: Record<string, Command> = {
  deliver: { usage: "", doc: "Ship this seat's crops the day's order asks for (as at the mailbox).", run: (world) => void must(og.net.command(world, FarmCommand, { verb: VERB.deliver })) },
  report: { usage: "", doc: "Ask the server for the ledger's report (og.server.action).", run: (world) => void (must(world.resource(Ledger)).reportReq = must(og.server.action(world, "ledger.report", {}))) },
};
