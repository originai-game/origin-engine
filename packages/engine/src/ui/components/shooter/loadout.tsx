import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import "./shooter.en.strings.ts";

export interface LoadoutCategory {
  /** The category's key, named by each slot's category; primary, secondary, melee and utility have kit labels. */
  id: string;
  /** The category's heading as the game words it. An empty label takes the kit's string for the id (shooter.loadout.category.<id>). */
  label?: string;
}

export interface LoadoutWeaponStat {
  /** The stat's key. */
  id: string;
  /** The stat's name (Damage), before its bar. */
  label: string;
  /** The stat now, 0 to max; fills the bar. */
  value: number;
  /** The bar's scale. Default 100. */
  max?: number;
  /** The figure shown (42 dmg); absent shows the value (an empty string shows nothing). */
  display?: string;
  /** The equipped weapon's value in the same slot, as the game gives it: the bar shows the gain or loss against it. Absent shows none. */
  compare?: number;
  /** The difference as the game words it (+8, −12); empty hides it, as does a compare equal to the value. */
  deltaText?: string;
}

export interface LoadoutAttachment {
  /** The point's key, reported back with attachment. */
  id: string;
  /** The attachment point's name (Optic, Barrel, Magazine). */
  slot: string;
  /** What is fitted; empty is an empty point (a plus). */
  name?: string;
  /** An icon of the style's atlas for what is fitted (default gear). */
  icon?: string;
  /** The point is not available yet: a lock, and it cannot be pressed. A locked weapon locks all its points. */
  locked?: boolean;
}

export interface LoadoutSlot {
  /** The weapon's key, reported back with select, attachment and equip. */
  id: string;
  /** A category's id; a slot whose category is not listed is not shown. */
  category: string;
  /** What it is. */
  name: string;
  /** Its art (og.load.texture; 0 shows the icon large). */
  image?: Texture | 0;
  /** An icon of the style's atlas (default sword; a lock while locked). */
  icon?: string;
  /** common, uncommon, rare, epic, legendary or mythic: its rim and glow, and a rarity tag on the weapon in view; any other word rims as common, empty shows no tag. */
  rarity?: string;
  /** A short line under the name (ammunition, class). */
  detail?: string;
  /** Its stats, compared by the game against the equipped one: a bar each on the weapon in view. */
  stats?: ReadonlyArray<LoadoutWeaponStat>;
  /** Its attachment points; empty hides them. */
  attachments?: ReadonlyArray<LoadoutAttachment>;
  /** It is carried now: an Equipped tag, and Equip reads Equipped and is disabled. */
  equipped?: boolean;
  /** It cannot be chosen yet (veiled, its art a lock, shown with its cost); Equip is disabled. */
  locked?: boolean;
  /** Its cost text, with a coin on the card's corner; empty is none. */
  cost?: string;
}

export interface LoadoutProps {
  /** Classes after its own on the page's root (a placement, a size). */
  class?: string;
  /** The page's heading; empty takes the kit's (Loadout). */
  title?: string;
  /** Buy-phase credits as the game words them; empty hides the wallet. */
  credits?: string;
  /** A second economy line (Min next round: 2,400), in the wallet; empty hides it. */
  minNextRound?: string;
  /** The slot groups in order, each a heading over the slots whose category is its id. */
  categories?: ReadonlyArray<LoadoutCategory>;
  /** What can be carried; empty shows a No items note. */
  slots?: ReadonlyArray<LoadoutSlot>;
  /** The weapon in view (its card selected, its details beside the cards); empty: none, and no Equip button. */
  selected?: string;
  /** Equip is offered for the weapon in view (false: disabled; the game decides affordability). Default true. */
  canEquip?: boolean;
  /** Choose a weapon: fires when the player presses a card that is not locked, with its key. */
  onSelect?: (e: UiEvent, id: string) => void;
  /** Choose one of the weapon in view's attachment points: fires with the weapon's key and the point's key. */
  onAttachment?: (e: UiEvent, weapon: string, id: string) => void;
  /** Equip: fires on the Equip button or the details action, with the selected weapon's key, only while equipping is allowed. */
  onEquip?: (e: UiEvent, id: string) => void;
  /** Back: fires on the Back button or the back action. */
  onBack?: (e: UiEvent) => void;
}

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);
const rarity = (r: string | undefined) => (RARITIES.has(r ?? "") ? (r as string) : "common");
const pct = (v: number, max: number) => `${Math.min(Math.max(v / Math.max(max, 1e-9), 0), 1) * 100}%`;
const KEY = `@Layout.content pointer-coarse:hidden ${packClass("Loadout", "key")}`;

function Art(props: { slot: LoadoutSlot; iconClass: string }) {
  return (
    <Show when={(props.slot.image ?? 0) != 0} fallback={<Icon class={props.iconClass} name={props.slot.locked ? "lock" : (props.slot.icon || "sword")} />}>
      <Image class="absolute inset-0 size-full object-contain" src={props.slot.image ?? 0} />
    </Show>
  );
}

/**
 * The player's weapons to carry: each by category with its cost and rarity,
 * the one in view's stats against the equipped one and its attachments; the
 * player equips one. A shooter's loadout: the wallet up top, the weapons as
 * cards grouped by category (big weapon art on a rarity-rimmed card, name,
 * ammunition line, cost, Equipped tag, a locked card veiled), and beside
 * them the weapon in view large: its art, rarity, stat bars showing the
 * game's gain or loss against the equipped weapon, its attachment slots, and
 * a big gold Equip (also the details action, X or pad Y). The game owns
 * prices, stats and comparisons.
 *
 * Also known as: armory, weapon select, buy menu, gunsmith, arsenal, class setup.
 */
export function Loadout(props: LoadoutProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("shooter.loadout.title");
  const slots = () => props.slots ?? [];
  const selected = () => slots().find((s) => s.id == props.selected);
  const categoryLabel = (c: LoadoutCategory) => (c.label ?? "") != "" ? c.label : t(`shooter.loadout.category.${c.id}`);
  const canEquip = () => (props.canEquip ?? true) && selected() !== undefined && !selected()?.locked && !selected()?.equipped;
  const equip = (e: UiEvent) => { if (canEquip()) props.onEquip?.(e, props.selected ?? ""); };
  return (
    <View class={`@container/loadout-body w-full h-full max-w-full flex-col gap-y-4 ${packClass("Loadout", "root")} ${props.class ?? ""}`} role="group" label={heading()} onAction={{ details: equip }}>
      <View class="@Layout.content flex-row flex-wrap items-center justify-between gap-3 w-full">
        <Text role="heading" level={2} class={`@Layout.text truncate ${packClass("Loadout", "heading")}`}>{heading()}</Text>
        <Show when={(props.credits ?? "") !== ""}>
          <View class={`@Layout.content flex-row items-center gap-x-3 ${packClass("Loadout", "wallet")}`} role="status" label={t("shooter.loadout.credits")}>
            <Icon class={`size-icon-xl ${packClass("Loadout", "cost-icon")}`} name="coin" />
            <Text class={`${packClass("Loadout", "credits")} ${packClass("Count", "roll")}`}>{props.credits}</Text>
            <Show when={(props.minNextRound ?? "") !== ""}>
              <Text class={packClass("Loadout", "floor")}>{props.minNextRound}</Text>
            </Show>
          </View>
        </Show>
      </View>
      <View class="@Layout.fill flex-row items-stretch gap-5 min-h-0 w-full @max-reflow/loadout-body:flex-col @max-reflow/loadout-body:gap-3">
        <Scroll class={`@Layout.fill min-w-0 ${packClass("Loadout", "list")}`} contentClass="w-full flex-col gap-y-4 p-1 pb-4">
          <Show when={slots().length > 0} fallback={<EmptyState icon="shield" title={t("shooter.loadout.empty")} />}>
            <For each={props.categories ?? []} key={(c) => c.id}>
              {(c) => (
                <View class="flex-col gap-y-2 w-full" role="group" label={categoryLabel(c())}>
                  <Text role="heading" level={3} class={packClass("Loadout", "category")}>{categoryLabel(c())}</Text>
                  <View class={`@Layout.grid grid-cols-fill-tile gap-3 ${packClass("List", "cascade")}`} role="listbox" label={categoryLabel(c())}>
                    <For each={slots().filter((s) => s.category == c().id)} key={(s) => s.id}>
                      {(s) => (
                        <View
                          class={`group/item relative flex-col overflow-hidden min-w-0 ${packClass("Loadout", "card")} ${packClass("Card", "rarity", rarity(s().rarity))} ${s().id == props.selected ? packClass("Loadout", "card", "selected") : ""} ${s().locked ? packClass("State", "locked") : ""} ${packClass("List", "item")}`}
                          role="option"
                          label={s().name}
                          description={[s().detail ?? "", s().equipped ? t("shooter.loadout.equipped") : "", s().locked ? t("shooter.loadout.locked") : "", s().cost ?? ""].filter((x) => x !== "").join(" · ")}
                          selected={s().id == props.selected}
                          disabled={s().locked}
                          onPress={(e) => props.onSelect?.(e, s().id)}
                          data-locked={s().locked === true}
                        >
                          <View class={`relative w-full aspect-5/2 flex-row items-center justify-center overflow-hidden ${packClass("Loadout", "art", rarity(s().rarity))}`}>
                            <Art slot={s()} iconClass={`size-icon-display ${packClass("Loadout", "icon")}`} />
                            <Show when={s().equipped}>
                              <Text class={`absolute top-xs start-xs ${packClass("Loadout", "equipped")}`}>{t("shooter.loadout.equipped")}</Text>
                            </Show>
                            <Show when={(s().cost ?? "") != ""}>
                              <View class={`absolute bottom-xs end-xs flex-row items-center gap-x-1 ${packClass("Loadout", "price")}`}>
                                <Icon class={`size-icon-sm ${packClass("Loadout", "cost-icon")}`} name="coin" />
                                <Text class={`whitespace-nowrap ${packClass("Loadout", "cost")}`}>{s().cost}</Text>
                              </View>
                            </Show>
                          </View>
                          <View class={`flex-col gap-y-0.5 px-2.5 py-2 w-full ${packClass("Loadout", "plate")}`}>
                            <Text class={`w-full truncate ${packClass("Loadout", "name")}`}>{s().name}</Text>
                            <Text class={`w-full truncate ${packClass("Loadout", "detail")}`}>{s().detail}</Text>
                          </View>
                        </View>
                      )}
                    </For>
                  </View>
                </View>
              )}
            </For>
          </Show>
        </Scroll>
        <View class="w-pane-sm max-w-full flex-col justify-end gap-y-4 min-h-0 @max-reflow/loadout-body:w-full">
          <Show when={selected()} keyed>
            {(w) => (
              <View class={`@Layout.fill w-full flex-col gap-3 min-h-0 ${packClass("Loadout", "inspector")}`} role="region" label={t("shooter.loadout.stats")}>
                <View class={`relative w-full aspect-3/1 flex-row items-center justify-center overflow-hidden ${packClass("Loadout", "hero", rarity(w().rarity))}`} cue="pop" cueKey={w().id}>
                  <Art slot={w()} iconClass={`size-xxl ${packClass("Loadout", "icon")}`} />
                  <Show when={(w().rarity ?? "") !== ""}>
                    <Text class={`absolute top-sm end-sm ${packClass("Loadout", "rarity", rarity(w().rarity))}`}>{t(`shooter.loadout.rarity.${rarity(w().rarity)}`)}</Text>
                  </Show>
                </View>
                <View class="flex-col w-full">
                  <Text class={`w-full line-clamp-2 overflow-hidden ${packClass("Loadout", "hero-name")}`}>{w().name}</Text>
                  <Show when={(w().detail ?? "") !== ""}>
                    <Text class={`w-full truncate ${packClass("Loadout", "detail")}`}>{w().detail}</Text>
                  </Show>
                </View>
                <Scroll class={`@Layout.fill w-full ${packClass("Loadout", "list")}`} contentClass="w-full flex-col gap-3">
                  <View class="flex-col gap-y-2.5 w-full" role="list" label={t("shooter.loadout.stats")}>
                    <For each={w().stats ?? []} key={(st) => st.id}>
                      {(st) => {
                        const max = () => st().max ?? 100;
                        const other = () => st().compare ?? st().value;
                        const up = () => st().value > other();
                        const low = () => Math.min(st().value, other());
                        const high = () => Math.max(st().value, other());
                        return (
                          <View class="flex-row items-center gap-3 w-full" role="listitem" label={st().label} description={[st().display ?? String(st().value), st().deltaText ?? ""].filter((x) => x !== "").join(" ")}>
                            <Text class={`@Layout.content w-3xl truncate ${packClass("Loadout", "stat-label")}`}>{st().label}</Text>
                            <View class={`@Layout.fill relative h-meter-lg overflow-hidden ${packClass("Loadout", "track")}`} aria-hidden="true">
                              <View class={`absolute inset-y-0 start-0 transition-[width] duration-base ${packClass("Loadout", "fill")}`} style={{ width: pct(low(), max()) }} />
                              <Show when={other() !== st().value}>
                                <View class={`absolute inset-y-0 transition-[width] duration-base ${packClass("Loadout", "gain", up() ? "up" : "down")}`} style={{ left: pct(low(), max()), width: pct(high() - low(), max()) }} />
                              </Show>
                            </View>
                            <View class="@Layout.content w-xxl flex-row items-baseline justify-end gap-1.5">
                              <Text class={packClass("Loadout", "stat-value")}>{st().display ?? String(st().value)}</Text>
                              <Show when={(st().deltaText ?? "") !== "" && other() !== st().value}>
                                <Text class={packClass("Loadout", "delta", up() ? "up" : "down")} cue="pop" cueKey={`${w().id}:${st().deltaText}`}>{st().deltaText}</Text>
                              </Show>
                            </View>
                          </View>
                        );
                      }}
                    </For>
                  </View>
                  <Show when={(w().attachments ?? []).length > 0}>
                    <Text class={packClass("Loadout", "section")}>{t("shooter.loadout.attachments")}</Text>
                    <Toolbar class="grid grid-cols-4 gap-2 w-full" label={t("shooter.loadout.attachments")}>
                      <For each={w().attachments ?? []} key={(a) => a.id}>
                        {(a) => (
                          <Button
                            variant="ghost"
                            class={`flex-col items-center gap-y-1 p-1.5 min-w-0 ${packClass("Tile", "frame")} ${(a().name ?? "") === "" ? packClass("Loadout", "socket", "empty") : ""}`}
                            label={a().slot}
                            description={(a().name ?? "") !== "" ? a().name : t("shooter.loadout.emptySlot")}
                            disabled={a().locked || w().locked}
                            onPress={(e) => props.onAttachment?.(e, w().id, a().id)}
                          >
                            <Icon class={`size-icon-xl ${packClass("Loadout", "socket-icon")}`} name={a().locked ? "lock" : (a().name ?? "") !== "" ? (a().icon || "gear") : "plus"} />
                            <Text class={`w-full text-center truncate ${packClass("Loadout", "socket-slot")}`}>{a().slot}</Text>
                          </Button>
                        )}
                      </For>
                    </Toolbar>
                  </Show>
                </Scroll>
              </View>
            )}
          </Show>
        <Toolbar class="@Layout.content self-end flex-row flex-wrap justify-end gap-3 max-w-full @max-reflow/loadout-body:self-stretch" label={heading()}>
          <Button size="lg" variant="ghost" class="min-h-header @max-reflow/loadout-body:@Layout.action" label={t("shooter.loadout.back")} onPress={(e) => props.onBack?.(e)} onAction={{ back: (e) => props.onBack?.(e) }}>
            <Text class={KEY} glyph="back" />
            <Text>{t("shooter.loadout.back")}</Text>
          </Button>
          <Show when={selected()}>
            <Button size="lg" variant="primary" class="min-w-6xl min-h-header @max-reflow/loadout-body:@Layout.action" label={selected()?.equipped ? t("shooter.loadout.equipped") : t("shooter.loadout.equip")} disabled={!canEquip()} onPress={equip}>
              <Text class={KEY} glyph="details" />
              <Text class={packClass("Loadout", "equip")}>{selected()?.equipped ? t("shooter.loadout.equipped") : t("shooter.loadout.equip")}</Text>
            </Button>
          </Show>
        </Toolbar>
        </View>
      </View>
    </View>
  );
}

const ATTACH: LoadoutAttachment[] = [
  { id: "optic", slot: "Optic", name: "Holo 2×", icon: "eye" },
  { id: "barrel", slot: "Barrel", name: "Compensator", icon: "bolt" },
  { id: "mag", slot: "Magazine", name: "" },
  { id: "stock", slot: "Stock", locked: true },
];
const SLOTS: LoadoutSlot[] = [
  { id: "strider", category: "primary", name: "Strider AR", icon: "sword", rarity: "rare", detail: "Assault rifle · 25 / 75", equipped: true, cost: "2,900", stats: [{ id: "dmg", label: "Damage", value: 76 }, { id: "rof", label: "Fire rate", value: 68 }, { id: "rng", label: "Range", value: 80 }, { id: "ctl", label: "Control", value: 64 }], attachments: ATTACH },
  { id: "halcyon", category: "primary", name: "Halcyon", icon: "sword", rarity: "epic", detail: "Carbine · 30 / 90", cost: "3,100", stats: [
    { id: "dmg", label: "Damage", value: 68, compare: 76, deltaText: "−8" },
    { id: "rof", label: "Fire rate", value: 84, compare: 68, deltaText: "+16" },
    { id: "rng", label: "Range", value: 74, compare: 80, deltaText: "−6" },
    { id: "ctl", label: "Control", value: 82, compare: 64, deltaText: "+18" },
  ], attachments: ATTACH.map((a) => a.id == "optic" ? { ...a, name: "" } : a) },
  { id: "vanta", category: "primary", name: "Vanta Mk IV", icon: "fire", rarity: "legendary", detail: "Battle rifle · 20 / 60", cost: "4,200", stats: [{ id: "dmg", label: "Damage", value: 90 }] },
  { id: "pike", category: "primary", name: "Pike .50", icon: "skull", rarity: "mythic", detail: "Sniper · 5 / 10", locked: true, cost: "4,700" },
  { id: "wren", category: "secondary", name: "Wren Pistol", icon: "bolt", rarity: "common", detail: "Sidearm · 15 / 45", equipped: true, cost: "500" },
  { id: "hornet", category: "secondary", name: "Hornet SMG", icon: "bolt", rarity: "uncommon", detail: "SMG · 32 / 96", cost: "1,250" },
  { id: "knife", category: "melee", name: "Field Knife", icon: "sword", rarity: "common", detail: "Melee", equipped: true },
  { id: "frag", category: "utility", name: "Frag Grenade", icon: "bomb", rarity: "uncommon", detail: "Throwable · ×2", cost: "300" },
];
const CATS: LoadoutCategory[] = [{ id: "primary" }, { id: "secondary" }, { id: "melee" }, { id: "utility" }];

export const fixtures: Record<string, Partial<LoadoutProps>> = {
  default: { title: "", credits: "4,350", minNextRound: "Min next round: 2,400", selected: "halcyon", canEquip: true, categories: CATS, slots: SLOTS },
  equipped: { credits: "4,350", selected: "strider", categories: CATS, slots: SLOTS },
  short: { credits: "1,100", minNextRound: "Min next round: 2,400", selected: "vanta", canEquip: false, categories: CATS, slots: SLOTS },
  none: { credits: "", selected: "", categories: CATS.slice(0, 2), slots: SLOTS.filter((s) => s.category == "primary" || s.category == "secondary") },
  empty: { categories: [], slots: [], selected: "" },
  overflow: { title: "Loadout · Championship Series · Grand Final · Round 24 buy phase", credits: "123,456,789", minNextRound: "Minimum to buy next round: 2,400 credits", selected: "long", categories: CATS, slots: [...SLOTS, { id: "long", category: "primary", name: "Meridian Hyperion Heavy Designated Marksman Rifle Evoluzione", icon: "crown", rarity: "legendary", detail: "Designated marksman rifle · 10 / 40 · Armour piercing", cost: "12,900", stats: [{ id: "dmg", label: "Damage against armoured targets at long range", value: 99, compare: 76, deltaText: "+23" }], attachments: ATTACH }] },
};
