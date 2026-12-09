// The farm's HUD: both farmers' purses and bags side by side, the day, the
// room, the platform's notices as toasts, the merchant's shop and the
// order board as dialogs that open on this player's screen when their seat
// uses the stall or the mailbox, and the touch stick and buttons. Orders
// the panels give go into the game as og.input.intent (src/input.ts's
// Order), then to every peer as one-tick orders.
import { og, type TableRow, type World } from "@origingame/engine";
import { Show, Text, View, createEffect, createToastQueue, t, useClock, useRead, useResource, useStore, useWorld } from "@origingame/engine/ui";
import { Button, Dialog, SafeFrame, Toaster, VirtualJoystick } from "@origingame/engine/ui/controls";
import { Daylight } from "./daylight.ts";
import { Farmer, farmerOf } from "./farmers.ts";
import { coins, contents, good, goodOf } from "./goods.ts";
import { Order, VERB } from "./input.ts";
import { Ledger } from "./ledger.ts";
import { Shop } from "./merchant.ts";
import { Platform } from "./platform.ts";
import { GOODS, must } from "./state.ts";
import { PLACE, Yard } from "./yard.ts";
import { toolOf } from "./farmers.ts";

/** Which panel is open on this screen: presentation, kept in the UI's scope, never in the world. */
const panel = (world: World) => og.ui.scope(world, "farm-hud").writable<"" | "shop" | "mail">("panel", "");

type Purse = { seat: number; coins: number; seeds: number; pours: number; away: boolean } | null;

function purses(world: World): Purse[] {
  return [0, 1].map((seat) => {
    const f = farmerOf(world, seat);
    if (f === null || !world.has(f, og.Container)) return null;
    const held = contents(world, f);
    const can = toolOf(world, seat, "can");
    return {
      seat,
      coins: coins(world, f),
      seeds: held.filter((s) => goodOf(world, s.item).days > 0).reduce((n, s) => n + s.count, 0),
      pours: can === null ? 0 : must(world.get(can, og.Ability)).charges,
      away: must(world.get(f, Farmer)).away === 1,
    };
  });
}

/** The shop's lines: seeds to buy, and the local farmer's crops to sell. */
function wares(world: World) {
  const me = farmerOf(world, must(world.resource(og.Lockstep)).localPlayer);
  return {
    seeds: must(og.table.rows(world, GOODS)).map((row) => ({ row, g: goodOf(world, row) })).filter((r) => r.g.price > 0).map((r) => ({ row: r.row, name: r.g.name, price: r.g.price })),
    crops: me === null || !world.has(me, og.Container) ? [] : contents(world, me).filter((s) => goodOf(world, s.item).worth > 0).map((s) => ({ row: s.item, name: s.name, worth: goodOf(world, s.item).worth, count: s.count })),
  };
}

export function FarmHud() {
  const world = useWorld();
  const day = useResource(Daylight);
  const yard = useResource(Yard);
  const platform = useResource(Platform);
  const ledger = useResource(Ledger);
  const shop = useResource(Shop);
  const both = useRead(purses);
  const local = useRead((w) => must(w.resource(og.Lockstep)).localPlayer);
  const room = useRead((w) => ({ running: og.net.status(w).running, peers: og.platform.roomPeers(w).length }));
  const touch = useRead((w) => og.input.device(w) === "touch");
  const goods = useRead(wares);
  const open = useStore(panel(world));
  const clock = useClock();
  const toasts = createToastQueue({ now: () => clock().tick * clock().dt, max: 3 });

  // A delivery names no good: it carries the coin row, which it ignores.
  const order = (verb: number, item: TableRow | null, count: number) => og.input.intent(world, Order, { verb, item: item ?? good(world, "coin"), count, ref: 0 });
  const close = () => panel(world).set("");

  // A panel opens when this screen's seat uses the stall or the mailbox.
  createEffect<number>((prev) => {
    const y = yard();
    const seat = local() ?? 0;
    const uses = y === undefined ? 0 : seat === 0 ? y.uses0 : y.uses1;
    const used = y === undefined ? 0 : seat === 0 ? y.used0 : y.used1;
    if (prev !== undefined && uses > prev) panel(world).set(used === PLACE.merchant ? "shop" : used === PLACE.mailbox ? "mail" : "");
    return uses;
  });
  createEffect<number>((prev) => {
    const n = platform()?.notices ?? 0;
    if (prev !== undefined && n > prev) toasts.add({ title: t("toast.notice"), description: platform()?.lastNotice ?? "", tone: "info", duration: 4 });
    return n;
  });
  createEffect<number>((prev) => {
    const n = platform()?.bought ?? 0;
    if (prev !== undefined && n > prev) toasts.add({ title: t("toast.bought"), tone: "success", duration: 3 });
    return n;
  });
  createEffect<number>((prev) => {
    const n = ledger()?.notices ?? 0;
    if (prev !== undefined && n > prev) toasts.add({ title: t("toast.filled"), tone: "success", duration: 3 });
    return n;
  });

  const purse = (p: Purse, i: number) => (
    <View class={`flex-col gap-y-0.5 px-3 py-2 rounded-sm border-2 ${p !== null && p.seat === (local() ?? 0) ? "border-[#e8b45a]" : "border-[#5a4a6e]"} bg-[#1b1424]/90 ${p === null ? "opacity-40" : ""}`}>
      <Text class="text-xs uppercase tracking-wider text-[#fff1d0]">{p !== null && p.seat === (local() ?? 0) ? t("farm.you") : t("farm.seat", { seat: i + 1 })}{p?.away ? ` · ${t("farm.away")}` : ""}</Text>
      <Text class="text-sm text-[#ffd77a]">{t("farm.coins", { coins: p?.coins ?? 0 })}</Text>
      <Text class="text-xs text-[#cfe8b8]">{t("farm.seeds", { seeds: p?.seeds ?? 0 })} · {t("farm.pours", { pours: p?.pours ?? 0 })}</Text>
    </View>
  );

  return (
    <SafeFrame class="pointer-events-none">
      <View class="absolute top-4 start-4 flex-row gap-x-2">{(both() ?? [null, null]).map(purse)}</View>
      <View class="absolute top-4 end-4 flex-col items-end gap-y-1 bg-[#1b1424]/85 rounded-sm px-3 py-2">
        <Text class="text-base text-[#fff1d0]">{t("farm.day", { day: day()?.day ?? 1 })}</Text>
        <Text class="text-xs text-[#d9cfe6]">{room()?.running ? t("farm.room", { peers: room()?.peers ?? 0 }) : t("farm.alone")}</Text>
      </View>
      <Toaster queue={toasts} position="bottom-start" label={t("toast.notice")} />
      <Show when={touch() === true}>
        <View class="absolute bottom-12 start-8 pointer-events-auto">
          <VirtualJoystick id="stick" action="rig.move" size="md" floating label={t("farm.hint.move")} />
        </View>
        <View class="absolute bottom-14 end-8 flex-row gap-x-3 pointer-events-auto">
          <VirtualJoystick id="touch-use" action="use" kind="button" size="sm" label={t("farm.hint.use")} />
          <VirtualJoystick id="touch-work" action="work" kind="button" size="sm" label={t("farm.hint.work")} />
        </View>
      </Show>
      <Show when={open() === "shop"}>
        <Dialog id="shop" open onClose={close} title={t("shop.title")} description={shop()?.line || t("shop.greeting")} size="md" showClose>
          <View class="flex-col gap-y-2 w-full">
            {(goods()?.seeds ?? []).map((s, i) => <Button id={`buy-${i}`} size="sm" onPress={() => order(VERB.buy, s.row, 1)} label={t("shop.buy", { name: t(s.name), price: s.price })}><Text class="text-sm">{t("shop.buy", { name: t(s.name), price: s.price })}</Text></Button>)}
            {(goods()?.crops ?? []).map((c, i) => <Button id={`sell-${i}`} size="sm" onPress={() => order(VERB.sell, c.row, c.count)} label={t("shop.sell", { name: t(c.name), worth: c.worth })}><Text class="text-sm">{t("shop.sell", { name: t(c.name), worth: c.worth })}</Text></Button>)}
            <Button id="pack" size="sm" variant="ghost" onPress={() => og.platform.purchase(world, { product: "seed-pack", quantity: 1 })} label={t("shop.pack")}><Text class="text-sm">{t("shop.pack")}</Text></Button>
          </View>
        </Dialog>
      </Show>
      <Show when={open() === "mail"}>
        <Dialog id="mail" open onClose={close} title={t("mail.title")} size="sm" showClose confirmLabel={t("mail.deliver")} onConfirm={() => order(VERB.deliver, null, 0)}>
          <Text class="text-sm">{(ledger()?.crop ?? "") === "" ? t("mail.none") : t("mail.order", { count: ledger()!.count, name: t(`goods.${ledger()!.crop}`), reward: ledger()!.reward })}</Text>
          <Text class="text-xs opacity-80">{t("mail.shipped", { shipped: ledger()?.shipped ?? 0, count: ledger()?.count ?? 0 })}</Text>
        </Dialog>
      </Show>
    </SafeFrame>
  );
}
