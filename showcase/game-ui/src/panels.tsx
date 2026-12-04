// The satchel and Sable's stall: full-screen panels over the village, which
// waits under the veil while one is open (the kit pauses the camera and the
// guardian). Every figure comes from the kit's store; the panels only show it.
import type { World } from "@origingame/engine";
import { Show, View, createSignal, formatNumber, mount, t, useStore } from "@origingame/engine/ui";
import { Backdrop } from "@origingame/engine/ui/controls/backdrop.tsx";
import { InventoryPanel, Shop, type InventoryItem } from "@origingame/engine/ui/components";
import { OFFERS } from "./catalogue.ts";
import type { rpgHud, RpgBagItem } from "./hud-state.ts";
import { sendRpgUi } from "./kit.ts";

const CATEGORY: Record<string, string> = { weapon: "gear", charm: "gear", shield: "gear", consumable: "use", tool: "tool" };
const SLOT: Record<string, string> = { weapon: "weapon", shield: "offhand", charm: "trinket" };

/** The item card's words and figures for one stack of the satchel. */
function card(item: RpgBagItem, attack: number, maxHealth: number): NonNullable<InventoryItem["card"]> {
  const stat = (id: string, icon: string, label: string, value: string) => ({ id, icon, label, value, delta: "", trend: "none", current: "" });
  const lead = item.kind === "weapon"
    ? [stat("attack", "sword", t("village.stat.attack"), `+${item.attackBonus}`)]
    : item.kind === "charm" || item.kind === "shield"
      ? [stat("health", "heart", t("village.stat.health"), `+${item.healthBonus}`)]
      : item.kind === "consumable"
        ? [stat("heal", "heart", t("village.stat.heal"), t("village.stat.healValue", { seconds: Math.round(item.healTicks / 60) }))]
        : [];
  const gear = item.kind in SLOT;
  return {
    kind: `${t(`village.rarity.${item.rarity}`)} · ${t(`village.kind.${item.kind}`)}`,
    line: gear ? `${t("village.stat.attack")} ${attack} · ${t("village.stat.health")} ${maxHealth}` : "",
    lead,
    stats: [],
    lore: t(`village.lore.${item.row}`),
    primary: item.kind === "consumable" ? t("village.use") : gear ? t(item.equipped ? "village.unequip" : "village.equip") : t("village.use"),
    secondary: "",
    canPrimary: item.kind !== "tool",
    canSecondary: false,
    reason: item.kind === "tool" ? t("village.cannotUse") : "",
  };
}

export function mountPanels(world: World, store: ReturnType<typeof rpgHud>) {
  mount(world, () => {
    const state = useStore(store);
    const shopTab = createSignal("supplies");
    const shopPick = createSignal("elixir");
    const items = () => state().bagItems.map((item): InventoryItem => ({
      ...item,
      name: t(item.nameKey),
      category: CATEGORY[item.kind] ?? "tool",
      card: card(item, state().attack, state().maxHealth),
    }));
    const tabs = () => {
      const all = items();
      return [
        { id: "all", label: t("village.bag.all"), count: all.length },
        ...["gear", "use", "tool"].map((id) => ({ id, label: t(`village.bag.${id}`), count: all.filter((i) => i.category === id).length })),
      ];
    };
    const loadout = () => Object.entries(SLOT).map(([kind, slot]) => {
      const worn = state().bagItems.find((i) => i.kind === kind && i.equipped);
      return { id: slot, slotLabel: t(`village.slot.${slot}`), ...(worn ? { itemId: worn.id, icon: worn.icon, name: t(worn.nameKey), rarity: worn.rarity } : {}) };
    });
    const used = () => state().bagItems.length;
    const shopTabs = () => (["supplies", "gear", "rare"] as const).map((id) => ({ id, label: t(`village.shop.${id}`), count: OFFERS.filter((o) => o.tab === id).length }));
    const offers = () => OFFERS.filter((o) => o.tab === shopTab()).map((o) => {
      const row = state().stock[o.row];
      return {
        id: o.row,
        name: t(row?.nameKey ?? ""),
        icon: row?.icon ?? "star",
        detail: t(`village.lore.${o.row}`),
        rarity: row?.rarity ?? "common",
        badge: o.badge === "" ? "" : t(`village.shop.${o.badge}`),
        badgeTone: o.badge === "new" ? "success" : "",
        featured: o.featured,
        soldOut: (row?.count ?? 0) === 0,
        owned: false,
        affordable: state().gold >= o.price,
      };
    });
    const prices = () => OFFERS.filter((o) => o.tab === shopTab()).map((o) => ({
      id: `${o.row}-gold`, offer: o.row, icon: "coin", label: t("village.gold"),
      amount: formatNumber(o.price), was: o.was ? formatNumber(o.was) : "", short: state().gold < o.price,
    }));
    return <View class="absolute inset-0">
      <Show when={state().bagOpen}>
        <View class="absolute inset-0" modal onAction={{ back: () => sendRpgUi(world, "toggle-bag") }}>
          <Backdrop art={0} over veil="full" />
          <View class="absolute inset-0 p-safe-lg">
            <InventoryPanel
              title={t("village.bag.title")}
              kicker={t("village.bag.kicker")}
              tabs={tabs()}
              items={items()}
              loadout={loadout()}
              capacity={t("village.bag.capacity", { used: used(), total: 24 })}
              load={used() / 24}
              gold={formatNumber(state().gold)}
              onEquip={(_, key) => { if (key) sendRpgUi(world, "use-item", key); }}
            />
          </View>
        </View>
      </Show>
      <Show when={state().shopOpen}>
        <View class="absolute inset-0" modal onAction={{ back: () => sendRpgUi(world, "close-shop") }}>
          <Backdrop art={0} over veil="full" />
          <View class="absolute inset-0 p-safe-lg">
            <Shop
              title={t("village.shop.title")}
              kicker={t("village.shop.kicker")}
              refresh={t("village.shop.refresh")}
              wallet={[{ id: "gold", icon: "coin", label: t("village.gold"), amount: formatNumber(state().gold) }]}
              tabs={shopTabs()}
              tab={shopTab()}
              offers={offers()}
              prices={prices()}
              purchases={state().bought.seq > 0 ? [{ id: String(state().bought.seq), offer: state().bought.row }] : []}
              selected={shopPick()}
              error=""
              onChoosetab={(_, key) => { if (key) { shopTab.set(key); shopPick.set(OFFERS.find((o) => o.tab === key)?.row ?? ""); } }}
              onTabNext={() => step(1)}
              onTabPrev={() => step(-1)}
              onInspect={(_, key) => { if (key) shopPick.set(key); }}
              onBuy={(_, key) => { if (key) { shopPick.set(key); sendRpgUi(world, "buy", key); } }}
            />
          </View>
        </View>
      </Show>
    </View>;

    function step(by: number) {
      const ids = ["supplies", "gear", "rare"];
      const next = ids[(ids.indexOf(shopTab()) + by + ids.length) % ids.length]!;
      shopTab.set(next);
      shopPick.set(OFFERS.find((o) => o.tab === next)?.row ?? "");
    }
  }, {}, { layer: "modal" });
}
