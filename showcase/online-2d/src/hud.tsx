// The farm's HUD: both farmers' purses and bags side by side, the day, the
// room, the platform's notices as toasts, the merchant's shop and the
// order board as dialogs that open on this player's screen when their seat
// uses the stall or the mailbox, and the touch stick and buttons. Orders
// the panels give go into the game as og.input.intent (src/input.ts's
// Order), then to every peer as one-tick orders.
import { og, type TableRow, type World } from "@origingame/engine";
import { For, Image, Show, Text, View, createEffect, createMemo, createSignal, createToastQueue, t, useClock, useRead, useResource, useStore, useViewport, useWorld } from "@origingame/engine/ui";
import { Confirm, Currency, InventoryGrid, ItemDetail, ItemRow, KeyHints, MenuGroup, MenuPage, SafeFrame, Toaster, TouchPause, VirtualJoystick } from "@origingame/engine/ui/controls";
import { workAhead } from "./crops.ts";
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

function purses(world: World) {
  return [0, 1].flatMap((seat) => {
    const f = farmerOf(world, seat);
    if (f === null || !world.has(f, og.Container)) return [];
    const seeds = contents(world, f).filter((s) => goodOf(world, s.item).days > 0);
    const can = toolOf(world, seat, "can");
    const water = can === null ? null : must(world.get(can, og.Ability));
    return {
      seat,
      coins: coins(world, f),
      seeds: seeds.reduce((n, s) => n + s.count, 0),
      next: seeds.length ? goodOf(world, good(world, goodOf(world, seeds[0]!.item).grows)).art : "",
      pours: water?.charges ?? 0,
      capacity: water?.maxCharges ?? 0,
      away: must(world.get(f, Farmer)).away === 1,
    };
  });
}

// Literal asset IDs let the cook include the shop textures alongside the field's flipbook.
const cropImages: Readonly<Record<string, string>> = {
  parsnip_2: "base/ui/parsnip_2",
  wheat_a: "base/ui/wheat_a",
  tomato: "base/ui/tomato",
  cauliflower: "base/ui/cauliflower",
  sunflower: "base/ui/sunflower",
  pumpkin: "base/ui/pumpkin",
};

/** The shop's lines: seeds to buy, and the local farmer's crops to sell. */
function wares(world: World) {
  const me = farmerOf(world, must(world.resource(og.Lockstep)).localPlayer);
  const held = me === null || !world.has(me, og.Container) ? [] : contents(world, me);
  return {
    seeds: must(og.table.rows(world, GOODS)).flatMap((row) => {
      const g = goodOf(world, row);
      if (g.price <= 0) return [];
      const crop = goodOf(world, good(world, g.grows));
      const count = held.reduce((n, s) => n + (s.name === g.name ? s.count : 0), 0);
      return { row, id: g.grows, name: g.name, price: g.price, count, days: g.days, worth: crop.worth, image: cropImages[crop.art] };
    }),
    crops: held.flatMap((s) => {
      const g = goodOf(world, s.item);
      return g.worth > 0 ? [{ row: s.item, name: s.name, worth: g.worth, count: s.count, art: g.art }] : [];
    }),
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
  const task = useRead((w) => workAhead(w, must(w.resource(og.Lockstep)).localPlayer)?.action);
  const workLabel = () => t(`farm.hint.${task() ?? "work"}`);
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

  const viewport = useViewport();
  const narrow = () => viewport().width < 900;
  const selected = createSignal("");
  const stock = createMemo(() => (goods()?.seeds ?? []).map((s) => ({ ...s, name: t(s.name), description: t("shop.grow", { days: s.days, worth: s.worth }) })));
  const current = createMemo(() => {
    const crop = goods()?.crops.find((c) => c.name === selected());
    if (crop) return { id: crop.name, name: t(crop.name), image: cropImages[crop.art], count: crop.count, description: t("shop.sell", { name: t(crop.name), worth: crop.worth }) };
    return stock().find((s) => s.id === selected()) ?? stock()[0];
  });
  const coinsNow = () => both()?.find((p) => p.seat === local())?.coins ?? 0;
  const time = () => Math.floor((day()?.hour ?? 0) * 60);
  const posted = () => ledger()?.day === day()?.day && !!ledger()?.crop;
  const wanted = () => posted() && ledger()!.shipped < ledger()!.count;

  return (
    <SafeFrame class="pointer-events-none">
      <View class="absolute top-3 start-3 flex-col items-start gap-y-1">
        <View class="flex-row items-stretch bg-shade border-2 border-shade rounded-control">
          <View class="flex-col items-center justify-center gap-y-1 px-2.5 py-1.5 min-w-[4.5rem] shrink-0 bg-accent">
            <Text class="text-sm text-trim font-bold text-accent-fg whitespace-nowrap">{t("farm.day", { day: day()?.day ?? 1 })}</Text>
            <Text class="text-xs text-trim font-mono text-accent-fg whitespace-nowrap">{Math.floor(time() / 60)}:{String(time() % 60).padStart(2, "0")}</Text>
          </View>
          <View class="flex-col">
            <For each={both() ?? []} key={(p) => p.seat}>
              {(p) => (
                <View role="group" agentId={`purse-${p().seat}`} label={p().seat === local() ? t("farm.you") : t("farm.seat", { seat: p().seat + 1 })}
                  class={`flex-row items-center gap-x-3 px-2 h-10 bg-layer-2 border border-accent/60 ${p().away ? "opacity-60" : ""}`}>
                  <Show when={(both()?.length ?? 0) > 1}>
                    <Text class="w-16 flex-none text-xs text-trim font-bold text-accent-ink">{p().seat === local() ? t("farm.you") : t("farm.seat", { seat: p().seat + 1 })}{p().away ? ` · ${t("farm.away")}` : ""}</Text>
                  </Show>
                  <Currency amount={p().coins} label={t("goods.coin")} />
                  <View role="status" label={t("farm.seeds", { seeds: p().seeds })} class="flex-row items-center gap-x-1">
                    <Show when={p().next} fallback={<Text class="text-xs text-fg">{t("shop.seeds")}</Text>}>
                      <Image src={cropImages[p().next]} class="size-8 object-contain pixelated" />
                    </Show>
                    <Text class="font-mono text-lg text-trim text-fg-strong">{p().seeds}</Text>
                  </View>
                  <View class="flex-col gap-y-1">
                    <Text class="text-xs text-trim text-[#90ddff]">{t("farm.pours", { pours: p().pours })}</Text>
                    <View class="flex-row gap-x-0.5">
                      <For each={Array.from({ length: p().capacity }, (_, i) => i)} key={(i) => i}>
                        {(i) => <View class={`h-2 w-1.5 ${i() < p().pours ? "bg-[#67cafa] border-t-2 border-[#bcefff]" : "bg-shade"}`} />}
                      </For>
                    </View>
                  </View>
                </View>
              )}
            </For>
          </View>
        </View>
        <Show when={room()?.running}>
          <Text class="text-xs bg-shade/85 px-2 text-fg">{t("farm.room", { peers: room()?.peers ?? 0 })}</Text>
        </Show>
      </View>
      <Toaster queue={toasts} position="bottom-start" label={t("toast.notice")} />
      <Show when={touch()} fallback={
        <KeyHints class="absolute bottom-4 end-4 bg-shade/85 rounded-control px-3 py-2" hints={[
          { action: "work", label: workLabel() },
          { action: "use", label: t("farm.hint.use") },
          { action: "session.pause", label: t("farm.pause") },
        ]} />
      }>
        <TouchPause class="absolute top-3 end-3" label={t("farm.pause")} />
        <View class="absolute bottom-12 start-8 pointer-events-auto">
          <VirtualJoystick id="stick" action="rig.move" size="md" floating label={t("farm.hint.move")} />
        </View>
        <View class="absolute bottom-14 end-8 flex-row gap-x-3 pointer-events-auto">
          <VirtualJoystick id="touch-use" action="use" kind="button" size="sm" label={t("farm.hint.use")} />
          <VirtualJoystick id="touch-work" action="work" kind="button" size="sm" label={workLabel()} />
        </View>
      </Show>
      <MenuPage
        id="shop"
        open={open() === "shop"}
        onClose={close}
        title={t("shop.title")}
        bodyClass={narrow() ? "" : "max-w-[55%]"}
        kicker={t("farm.day", { day: day()?.day ?? 1 })}
        status={() => <Currency amount={coinsNow()} label={t("goods.coin")} size="lg" />}
        aside={() => (
          <View class={`flex-col gap-y-3 ${narrow() ? "" : "ps-4 border-s-2 border-accent/30"}`}>
            <Show when={current()}>
              <View class="pixelated">
                <ItemDetail item={current()!} compact={narrow()} description={current()!.description} />
              </View>
            </Show>
            <Text class="text-xs font-semibold tracking-[0.15em] uppercase text-trim text-fg-soft">{t("shop.stock")}</Text>
            <InventoryGrid id="bag" label={t("shop.stock")} items={stock()} selected={current()?.id} onSelect={(id) => selected.set(id)} class={`${narrow() ? "" : "max-w-44 gap-3"} pixelated`} />
            <Show when={!narrow()}>
              <Text class="text-xs font-semibold tracking-[0.22em] uppercase text-trim text-accent-ink">{t("shop.keeper")}</Text>
              <Text class="text-sm leading-relaxed text-fg-muted">{shop()?.line || t("shop.greeting")}</Text>
            </Show>
          </View>
        )}
      >
        <MenuGroup label={t("shop.seeds")}>
          <For each={stock()} key={(s) => s.id}>
            {(s, i) => (
              <ItemRow id={`buy-${i()}`} name={s().name} label={t("shop.buy", { name: s().name, price: s().price })}
                image={s().image} line={t("shop.owned", { count: s().count })} verb={t("shop.verb.buy")} price={s().price} unaffordable={coinsNow() < s().price}
                socketClass="border border-accent/40 bg-accent/10 rounded-control pixelated" class={current()?.id === s().id ? "bg-accent/15" : ""}
                onFocus={() => selected.set(s().id)} onPointerEnter={() => selected.set(s().id)} onPress={() => { selected.set(s().id); order(VERB.buy, s().row, 1); }} />
            )}
          </For>
        </MenuGroup>
        <Show when={(goods()?.crops ?? []).length > 0}>
          <MenuGroup label={t("shop.harvest")}>
            {(goods()?.crops ?? []).map((c, i) => (
              <ItemRow id={`sell-${i}`} name={t(c.name)} label={t("shop.sell", { name: t(c.name), worth: c.worth })} image={cropImages[c.art]} count={c.count} verb={t("shop.verb.sell")} price={c.worth * c.count}
                socketClass="border border-accent/40 bg-accent/10 rounded-control pixelated"
                onFocus={() => selected.set(c.name)} onPointerEnter={() => selected.set(c.name)} onPress={() => order(VERB.sell, c.row, c.count)} />
            ))}
          </MenuGroup>
        </Show>
        <ItemRow id="pack" name={t("shop.pack")} icon="gift" verb={t("shop.verb.store")} onPress={() => og.platform.purchase(world, { product: "seed-pack", quantity: 1 })} />
        <Show when={narrow()}>
          <Text class="text-sm text-fg-muted">{shop()?.line || t("shop.greeting")}</Text>
        </Show>
      </MenuPage>
      <Confirm
        id="mail"
        open={open() === "mail" && wanted()}
        question={wanted() ? t("mail.order", { count: ledger()!.count, name: t(`goods.${ledger()!.crop}`), reward: ledger()!.reward }) : t("mail.none")}
        detail={t("mail.shipped", { shipped: ledger()?.shipped ?? 0, count: ledger()?.count ?? 0 })}
        confirmLabel={t("mail.deliver")}
        cancelLabel={t("mail.leave")}
        onConfirm={() => { order(VERB.deliver, null, 0); close(); }}
        onCancel={close}
      />
      <MenuPage id="board" open={open() === "mail" && !wanted()} title={t("mail.title")} onClose={close}>
        <Text class="text-fg">{posted() ? t("toast.filled") : t("mail.none")}</Text>
      </MenuPage>
    </SafeFrame>
  );
}
