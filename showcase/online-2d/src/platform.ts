// The farm on its host platform (og.platform): who is playing and their
// friends, invitations to farm together, the seed packs the host sells,
// achievements, the harvest leaderboard, a cloud record of the best farm,
// sharing it, and the host's notices (src/hud.tsx shows them as toasts).
// Answers come back as og.PlatformAnswered and are read here into Platform.
// While a room's lockstep runs, an answer read by a system that writes the
// world comes back null, so nothing a peer alone hears changes the farm;
// a bought seed pack reaches the farm as a one-tick order every peer
// applies (Purchases reads it without writing, then og.net.command).
import { og, defineResource, defineSystem, str, u32, type World } from "@origingame/engine";
import { Field } from "./crops.ts";
import { Dawn, Daylight } from "./daylight.ts";
import { farmerOf } from "./farmers.ts";
import { addPacks } from "./goods.ts";
import { FarmCommand, VERB } from "./input.ts";
import { must, type Command } from "./state.ts";

/** What the platform answered, read by each answer's method (request numbers are the session's, not the farm's). */
export const Platform = defineResource("FarmPlatform", {
  name: str(32), friends: u32(), invites: u32(), products: u32(), achievements: u32(), top: u32(), record: u32(), unlocked: u32(), bought: u32(), cancelled: u32(), notices: u32(), lastNotice: str(24), shared: u32(), invited: u32(), submitted: u32(), keys: u32(), around: u32(), mine: u32(),
});

/** The leaderboard of harvests, the cloud record's key, and the seed pack the host sells. */
const BOARD = "harvest";
const RECORD = "farm.record";
/** The store key og.platform.loadSettings reads. */
const SETTINGS = "og.settings";
const PACK = "seed-pack";

export function startPlatform(world: World): void {
  og.platform.player(world);
  og.platform.friends(world, { count: 10 });
  og.platform.invites(world);
  must(og.platform.products(world, { ids: [PACK] }));
  og.platform.achievements(world);
  og.platform.leaderboardTop(world, { board: BOARD, count: 5 });
  must(og.platform.storeGet(world, RECORD));
  og.platform.loadSettings(world);
}

type Data = Record<string, unknown>;
const list = (d: Data, key: string) => ((d[key] as unknown[] | undefined) ?? []).length;

/** Each answer read into Platform; each dawn the day's harvest goes to the board, the best and the cloud record; notices are counted for the toasts. */
export const PlatformAnswers = defineSystem(
  "PlatformAnswers",
  { reads: [og.PlatformAnswered, og.PlatformNotice, Dawn], writes: [Platform], access: { resources: [Field, Daylight] } },
  (_q, _t, world) => {
    // In a room each peer hears its own platform: what one peer alone hears never enters the shared farm.
    if (og.platform.roomInfo(world).state !== "none") return;
    const p = must(world.resource(Platform));
    for (const ev of world.events(og.PlatformAnswered)) {
      const r = og.platform.result(world, ev.request);
      if (r === null) continue;
      if (!r.ok) {
        if (r.error?.code === "cancelled") {
          p.cancelled += 1;
          og.assert.reachable("a seed pack purchase is cancelled");
        }
        continue;
      }
      const d = (r.data ?? {}) as Data;
      if (r.method === "player.get") p.name = og.fitText(String(d["name"] ?? ""), 32);
      else if (r.method === "friends.list") p.friends = list(d, "friends");
      else if (r.method === "invite.list") p.invites = list(d, "invites");
      else if (r.method === "purchase.products") p.products = list(d, "products");
      else if (r.method === "achievement.list") p.achievements = list(d, "achievements");
      else if (r.method === "leaderboard.top") p.top = list(d, "entries");
      else if (r.method === "leaderboard.around") {
        // Display names may be shortened or shared by several players.
        const rows = (d["entries"] as { me?: boolean }[] | undefined) ?? [];
        p.around = rows.length;
        p.mine = rows.some((e) => e.me === true) ? 1 : 0;
      }
      else if (r.method === "store.list") {
        // The record and the best score are public keys. A slot may occupy several private parts.
        const keys = (d["keys"] ?? []) as { key: string }[];
        p.keys = keys.filter(({ key }) => key === RECORD || key === BOARD).length;
      }
      else if (r.method === "store.get" && d["key"] === RECORD) p.record = Number((d["value"] as Data | null)?.["harvested"] ?? 0);
      else if (r.method === "store.get" && d["key"] === SETTINGS) {
        // The language the player chose last time (the `lang` command saves it).
        const locale = String((d["value"] as Data | null)?.["locale"] ?? "");
        if (locale !== "") og.i18n.setLocale(world, locale);
      }
      else if (d["unlocked"] === true && d["new"] === true) p.unlocked += 1;
      else if (d["shared"] === true) p.shared += 1;
      else if (typeof d["invite"] === "string") p.invited += 1;
    }
    for (const ev of world.events(og.PlatformNotice)) {
      const n = og.platform.notice(world, ev.notice);
      if (n === null) continue;
      p.notices += 1;
      p.lastNotice = og.fitText(n.kind, 24);
      og.assert.reachable("a platform notice arrives", { kind: n.kind });
    }
    const field = must(world.resource(Field));
    for (const _ of world.events(Dawn)) {
      if (field.harvested === 0) continue;
      must(og.platform.leaderboardSubmit(world, { board: BOARD, score: field.harvested, order: "desc" }));
      og.platform.submitBest(world, BOARD, field.harvested);
      must(og.platform.storeSet(world, { key: RECORD, value: { day: must(world.resource(Daylight)).day, harvested: field.harvested, at: og.platform.now(world) } }));
      og.platform.leaderboardAround(world, { board: BOARD, count: 3 });
      og.platform.storeList(world);
      must(og.platform.telemetry(world, "dawn", { harvested: field.harvested }));
      p.submitted += 1;
      if (field.harvested >= 1) must(og.platform.achievementUnlock(world, "first-harvest"));
      must(og.platform.achievementProgress(world, { id: "green-thumb", percent: Math.min(100, field.harvested * 5) }));
    }
  },
);

/** On a personal farm, save the whole pack and its grant together before consuming the receipt. */
export function deliverPacks(world: World): string[] {
  const delivered: string[] = [];
  const scope = og.ui.scope(world, "farm-purchases", { session: true });
  const blocked = scope.writable<Record<string, number>>("blocked", {});
  const waiting = new Map(Object.entries(scope.get(blocked)));
  const incoming = og.platform.consumables(world, PACK);
  if (!incoming.length && !waiting.size) return delivered;
  for (const { purchase, quantity } of incoming) waiting.set(purchase, quantity);
  for (const [purchase, quantity] of waiting) {
    if (!og.platform.granted(world, purchase)) {
      const bag = farmerOf(world, 0);
      if (bag === null || !addPacks(world, bag, quantity)) continue;
      must(og.platform.grant(world, purchase));
      must(world.resource(Platform)).bought += quantity;
      og.assert.reachable("a seed pack is bought");
    }
    waiting.delete(purchase);
    delivered.push(purchase);
  }
  if (incoming.length || delivered.length) must(blocked.set(Object.fromEntries(waiting)));
  return delivered;
}

/** In a room only the buyer hears the host; every peer applies the same one-tick order. */
export const Purchases = defineSystem(
  "Purchases",
  { reads: [og.PlatformAnswered, og.PlatformNotice], access: { resources: [og.Lockstep], resourcesWrite: [og.PlatformGrants] } },
  (_q, _t, world) => {
    if (og.platform.roomInfo(world).state === "none") return;
    for (const { purchase, quantity } of og.platform.consumables(world, PACK)) {
      if (!must(og.platform.grant(world, purchase))) continue;
      must(og.net.command(world, FarmCommand, { verb: VERB.pack, count: quantity }));
      must(og.platform.consume(world, purchase));
    }
  },
);

export function platformFacts(world: World) {
  const p = must(world.resource(Platform));
  return {
    named: p.name.length > 0 ? 1 : 0, friends: p.friends, invites: p.invites, products: p.products, achievements: p.achievements, top: p.top, record: p.record,
    unlocked: p.unlocked, bought: p.bought, cancelled: p.cancelled, notices: p.notices, shared: p.shared, invited: p.invited, submitted: p.submitted, keys: p.keys, around: p.around, mine: p.mine, zh: og.i18n.locale(world).requested === "zh-CN" ? 1 : 0,
    best: og.platform.best(world, BOARD).best,
    canBuy: og.platform.supports(world, "purchase.buy") ? 1 : 0,
  };
}

export const platformCommands: Record<string, Command> = {
  pack: { usage: "", doc: "Buy a seed pack from the host's store (og.platform.purchase): its seeds go in this seat's bag.", run: (world) => void must(og.platform.purchase(world, { product: PACK, quantity: 1 })) },
  invite: { usage: "[player]", doc: "Invite a friend to farm together (og.platform.inviteSend).", run: (world, args) => void must(og.platform.inviteSend(world, { to: args[0] ?? "", message: "Come farm with me", payload: { room: "farm" } })) },
  share: { usage: "", doc: "Share the farm (og.platform.share).", run: (world) => void must(og.platform.share(world, { title: "Duskacre", text: "Our farm at dusk" })) },
  host: { usage: "[room]", doc: "Open a room of two for a partner to join (og.platform.roomCreate).", run: (world, args) => void must(og.platform.roomCreate(world, { name: args[0] ?? "farm", capacity: 2 })) },
  quickplay: { usage: "", doc: "Find a farm to join, or open one (og.platform.quickPlay).", run: (world) => void must(og.platform.quickPlay(world, { mode: "coop", players: 2 })) },
};
