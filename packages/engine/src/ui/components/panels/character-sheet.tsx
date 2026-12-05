import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Viewport3D } from "../../controls/viewport-3d";
import { GameTile } from "../base/game-tile";
import { ItemDelta } from "./item-card";
import "./character-sheet.en.strings.ts";

/** One equipment slot on the paperdoll. */
export interface PaperdollSlot {
  /** Stable key, passed to the slot callbacks; without `emptyIcon` its words (weapon, shield, helm, armor, glove, boot, ring, amulet…) pick the empty slot's silhouette. */
  id: string;
  /** Slot label (e.g. "Weapon", "Shield", "Helm", "Armor"). */
  label: string;
  /** Column placement flanking the character stage: `"left"` or `"right"`. */
  side: "left" | "right";
  /** Silhouette atlas icon shown faintly when the slot is empty; default guessed from `id` (star when nothing matches). */
  emptyIcon?: string;
  /** Currently equipped item; omitted or undefined renders an empty recessed slot. */
  item?: {
    /** The item's id. */
    id: string;
    /** Item name: the tile's label and the selected-slot panel's heading. */
    name: string;
    /** Atlas icon shown when there is no `texture`. */
    icon: string;
    /** Item art drawn in place of the icon; absent or 0 shows the icon. */
    texture?: Texture | 0;
    /** Rarity frame: common, uncommon, rare, epic, legendary or mythic; unknown is common. */
    rarity: string;
    /** Item level as the game words it (iLvl 60), a figure at the end of the selected slot's well; omitted hides it. */
    level?: string;
    /** One-line stat summary in the selected slot's well (clamped to 2 lines); omitted hides it. */
    summary?: string;
  };
}

/** One attribute row in the summary. */
export interface CharacterStat {
  /** Stable key. */
  id: string;
  /** Attribute name (Max Health, Crit Chance). */
  label: string;
  /** The value as the game formats it (3,420, 34%). */
  value: string;
  /** Atlas icon before the label; omitted shows none. */
  icon?: string;
  /** Optional bonus value from gear (e.g. `"+42"`): a triangle and the figure, green when it starts with +, red with − or -. */
  bonus?: string;
  /** Optional fill percentage (0..100, clamped) for a meter under the row; omitted shows no meter. */
  bar?: number;
  /** Colour of the figure and meter: neutral (default), gold, accent, success or danger. */
  tone?: "neutral" | "gold" | "accent" | "success" | "danger";
}

/** One equipment set bonus. */
export interface CharacterSetBonus {
  /** Stable key. */
  id: string;
  /** The set's name. */
  name: string;
  /** Pieces worn as the game words it (2 / 4), a figure at the end of its row. */
  pieces: string;
  /** What the bonus does, one sentence. */
  effect: string;
  /** In effect: its diamond and name are gilt; false mutes them. */
  active: boolean;
}

export interface CharacterSheetProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Character name. */
  name: string;
  /** Character class, archetype, or title (e.g. "Dawnblade Vanguard"). */
  subtitle?: string;
  /** Character level, in the band's kicker after the subtitle and before the XP meter. */
  level: number;
  /** Overall gear / combat power score (e.g. "2,840"), in a well at the band's end; omitted or empty hides it. */
  power?: string;
  /** Progress to the next level, a 0..1 fraction (clamped): the meter in the foot band; omitted hides the foot. */
  xpProgress?: number;
  /** Optional XP readout after the XP meter (e.g. "4,200 / 6,000 XP"); only shown with `xpProgress`. */
  xpText?: string;
  /** Character portrait or render-target texture on the centre stage; 0 or omitted shows the `crestIcon` on a pedestal. Ignored when `viewport` is given. */
  portrait?: Texture | 0;
  /** Crest icon in the band's emblem and on the stage when `portrait` is 0 (default `"shield"`; empty is also `"shield"`). */
  crestIcon?: string;
  /** Optional custom 3D turntable / CameraView render slot replacing the portrait stage (and with it `onRotate`). */
  viewport?: (() => UiChild) | undefined;
  /** Paperdoll equipment slots flanking the center stage, each on its `side`; the stage shows filled / total. */
  slots: ReadonlyArray<PaperdollSlot>;
  /** Controlled selected slot id; omitted, the sheet tracks it itself, starting at the first filled slot (else the first slot). */
  selectedSlot?: string;
  /** Live combat & attribute stats shown on the summary panel, in order. */
  stats: ReadonlyArray<CharacterStat>;
  /** Optional equipment set bonuses, active or not; omitted or empty hides the section. */
  setBonuses?: ReadonlyArray<CharacterSetBonus>;
  /** A slot tile pressed: the event and the slot's id. */
  onSelectSlot?: (e: UiEvent, slotId: string) => void;
  /** The selected slot's Swap button pressed (shown for empty slots too), or the `details` action (X, pad Y) anywhere on the sheet while a slot is selected: the event and the slot's id. */
  onSwapSlot?: (e: UiEvent, slotId: string) => void;
  /** The selected slot's Unequip button pressed (only shown when it holds an item): the event and the slot's id. */
  onUnequipSlot?: (e: UiEvent, slotId: string) => void;
  /** The built-in stage turned by drag, arrow keys or the rotate action: the event and which way, `"left"` or `"right"`; fires on each step. Not fired with `viewport`. */
  onRotate?: (e: UiEvent, direction: "left" | "right") => void;
}

const toneOf = (tone: CharacterStat["tone"]) => (tone === "gold" || tone === "accent" || tone === "success" || tone === "danger" ? tone : undefined);
const clampPct = (v: number | undefined) => Math.max(0, Math.min(100, v ?? 0));
const trendOf = (text: string) => (/^[+]/.test(text) ? "up" : /^[-−–]/.test(text) ? "down" : "none");

function defaultSlotIcon(slotId: string): string {
  const id = slotId.toLowerCase();
  if (id.includes("weapon") || id.includes("sword")) return "sword";
  if (id.includes("shield") || id.includes("offhand")) return "shield";
  if (id.includes("helm") || id.includes("head")) return "crown";
  if (id.includes("armor") || id.includes("chest")) return "armor";
  if (id.includes("glove") || id.includes("hand")) return "attack";
  if (id.includes("boot") || id.includes("feet")) return "speed";
  if (id.includes("ring")) return "gem";
  if (id.includes("amulet") || id.includes("neck")) return "sparkles";
  return "star";
}

/**
 * The player character's sheet: name, level, XP and power, the gear in each
 * equipment slot, their attributes and set bonuses, with swap and unequip on
 * the selected slot. One window: the crest, the name, and the class and level
 * as a kicker on the band, the power in a well at its end; in the body the
 * paperdoll (equipment slots in two columns around a portrait well holding a
 * live `Viewport3D` turntable over a lit pedestal, filled / total in its
 * corner) beside a ruled list of attributes (icon, name, figure, the gear's
 * bonus as a triangle and a figure, an optional meter), the set bonuses (a
 * gilt diamond and name while in effect, pieces as a figure) and the selected
 * slot in a well with Swap (the details action, X or pad Y) and Unequip. The
 * XP meter and its figures sit in the foot band.
 *
 * Also known as: paperdoll, equipment screen, gear screen, character screen, stats screen, hero panel, loadout.
 */
export function CharacterSheet(props: CharacterSheetProps) {
  const localSlot = createSignal(props.selectedSlot ?? props.slots.find((s) => s.item)?.id ?? props.slots[0]?.id ?? "");

  const activeSlotId = () => props.selectedSlot ?? localSlot();
  const leftSlots = createMemo(() => props.slots.filter((s) => s.side === "left"));
  const rightSlots = createMemo(() => props.slots.filter((s) => s.side === "right"));
  const selectedSlot = createMemo(() => props.slots.find((s) => s.id === activeSlotId()));

  const xpPercent = () => Math.round(Math.max(0, Math.min(1, props.xpProgress ?? 0)) * 100);
  const level = () => t("rpg.sheet.level", { level: formatNumber(props.level) });

  const column = (slots: () => ReadonlyArray<PaperdollSlot>) => (
    <View class="flex-col justify-between gap-sm @Layout.content">
      <For each={slots()} key={(slot) => slot.id}>
        {(slot) => (
          <GameTile
            size="md"
            empty={!slot().item}
            emptyIcon={slot().emptyIcon ?? defaultSlotIcon(slot().id)}
            icon={slot().item?.icon}
            image={slot().item?.texture}
            name={slot().item?.name || slot().label}
            caption={slot().label}
            rarity={slot().item?.rarity}
            equipped={Boolean(slot().item)}
            selected={slot().id === activeSlotId()}
            onPress={(e) => {
              localSlot.set(slot().id);
              props.onSelectSlot?.(e, slot().id);
            }}
          />
        )}
      </For>
    </View>
  );

  return (
    <Panel
      onAction={selectedSlot() ? { details: (e) => props.onSwapSlot?.(e, selectedSlot()!.id) } : undefined}
      variant="tight"
      icon={props.crestIcon || "shield"}
      title={props.name}
      subtitle={[props.subtitle ?? "", level()].filter((x) => x !== "").join(" · ")}
      label={props.name || t("rpg.sheet.title")}
      class={`@Layout.fill w-full ${props.class ?? ""}`}
      headerActions={props.power ? () => (
        <View class={`@Layout.content ${packClass("CharacterSheet", "power")}`} role="status" label={t("rpg.sheet.power", { power: props.power! })}>
          <Icon class={`size-icon-lg ${packClass("CharacterSheet", "power-icon")}`} name="sword" />
          <Text class={`whitespace-nowrap ${packClass("CharacterSheet", "power-figure")}`}>{props.power}</Text>
        </View>
      ) : undefined}
      footer={props.xpProgress !== undefined ? () => (
        <View class="flex-row items-center gap-sm w-full">
          <Text class={`@Layout.content whitespace-nowrap ${packClass("CharacterSheet", "xp-label")}`}>{level()}</Text>
          <View
            class={`@Layout.content w-5xl max-w-full relative h-meter overflow-hidden ${packClass("CharacterSheet", "xp-track")}`}
            role="meter"
            label={props.xpText || props.name}
            valueMin={0}
            valueMax={100}
            valueNow={xpPercent()}
          >
            <View class={`absolute inset-y-0 start-0 ${packClass("CharacterSheet", "xp-fill")}`} style={{ width: `${xpPercent()}%` }} />
          </View>
          <Show when={props.xpText}>
            <Text class={`@Layout.text truncate ${packClass("CharacterSheet", "xp")}`}>{props.xpText}</Text>
          </Show>
        </View>
      ) : undefined}
    >
      <View class="@container/character-sheet @Layout.fill w-full min-h-0">
        <View class="@Layout.fill w-full min-h-0 flex-row gap-lg @max-xxl/character-sheet:flex-col @max-xxl/character-sheet:gap-md">
          <View class="@Layout.fill min-w-0 min-h-0 flex-col @max-xxl/character-sheet:h-1/2 @max-xxl/character-sheet:flex-none">
          <View class="flex-row items-stretch justify-center gap-md @Layout.fill w-full" role="group" label={t("rpg.sheet.equipment")}>
            {column(leftSlots)}
            <Show
              when={props.viewport}
              fallback={
                <Viewport3D
                  class={`@Layout.fill w-full min-h-5xl ${packClass("CharacterSheet", "stage")}`}
                  texture={props.portrait ?? 0}
                  placeholderIcon={props.crestIcon || "shield"}
                  label={t("rpg.sheet.turntable")}
                  vignette={false}
                  onOrbit={(st, ev) => {
                    if (ev && st.deltaYaw !== 0) {
                      props.onRotate?.(ev, st.deltaYaw < 0 ? "left" : "right");
                    }
                  }}
                  overlay={() => (
                    <View class="size-full flex-col justify-between items-center pointer-events-none">
                      <View class={`absolute inset-0 pointer-events-none ${packClass("CharacterSheet", "halo")}`} />
                      <View class="relative w-full flex-row items-center gap-xs p-sm">
                        <Icon class={`size-icon-sm ${packClass("CharacterSheet", "count-icon")}`} name="shield" />
                        <Text class={`whitespace-nowrap ${packClass("CharacterSheet", "count")}`}>
                          {`${props.slots.filter((s) => Boolean(s.item)).length} / ${props.slots.length}`}
                        </Text>
                      </View>
                      <View class="relative w-5xl h-lg mb-xl items-center justify-center">
                        <View class={`absolute inset-0 ${packClass("CharacterSheet", "pedestal-glow")}`} />
                        <View class={`w-4xl h-md ${packClass("CharacterSheet", "pedestal")}`} />
                      </View>
                    </View>
                  )}
                />
              }
            >
              <View class={`relative @Layout.fill min-h-5xl overflow-hidden ${packClass("CharacterSheet", "stage")}`}>
                {props.viewport?.()}
              </View>
            </Show>
            {column(rightSlots)}
          </View>
          </View>
          <View class="w-2/5 min-w-0 min-h-0 flex-col @max-xxl/character-sheet:w-full @max-xxl/character-sheet:@Layout.fill">
          <View class="flex-col @Layout.fill gap-md min-h-0">
            <Scroll class="@Layout.fill w-full min-h-0 mask-scroll-y" contentClass="w-full gap-md pe-xs">
              <View class="flex-col w-full gap-xs">
                <Text class={packClass("CharacterSheet", "section")}>{t("rpg.sheet.attributes")}</Text>
                <View class="flex-col w-full" role="list" label={t("rpg.sheet.attributes")}>
                  <For each={props.stats} key={(s) => s.id}>
                    {(s) => (
                      <View class="flex-col w-full gap-xxs py-xs" role="listitem" label={s().label} description={[s().value, s().bonus ?? ""].filter((x) => x !== "").join(" ")}>
                        <View class="flex-row items-center w-full gap-sm">
                          <Show when={s().icon}>
                            <Icon class={`@Layout.content size-icon ${packClass("CharacterSheet", "stat-icon")}`} name={s().icon!} />
                          </Show>
                          <Text class={`@Layout.fill truncate ${packClass("CharacterSheet", "stat-name")}`}>{s().label}</Text>
                          <Text class={`@Layout.content whitespace-nowrap text-end ${packClass("CharacterSheet", "stat-value", toneOf(s().tone))}`}>{s().value}</Text>
                          <View class="@Layout.content flex-row justify-end w-xl">
                            <Show when={s().bonus}>
                              <ItemDelta text={s().bonus!} trend={trendOf(s().bonus!)} />
                            </Show>
                          </View>
                        </View>
                        <Show when={s().bar !== undefined}>
                          <View class={`relative w-full h-meter-thin overflow-hidden ${packClass("CharacterSheet", "track")}`} role="meter" label={s().label} valueMin={0} valueMax={100} valueNow={clampPct(s().bar)}>
                            <View class={`absolute inset-y-0 start-0 ${packClass("CharacterSheet", "fill", toneOf(s().tone))}`} style={{ width: `${clampPct(s().bar)}%` }} />
                          </View>
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </View>

              <Show when={(props.setBonuses ?? []).length > 0}>
                <View class={`w-full ${packClass("CharacterSheet", "rule")}`} role="separator" />
                <View class="flex-col w-full gap-sm">
                  <Text class={packClass("CharacterSheet", "section")}>{t("rpg.sheet.setBonuses")}</Text>
                  <For each={props.setBonuses ?? []} key={(b) => b.id}>
                    {(b) => (
                      <View class="flex-col w-full gap-xxs">
                        <View class="flex-row items-center w-full gap-sm">
                          <View class={`@Layout.content size-dot ${packClass("CharacterSheet", "set-mark")}`} data-active={b().active} />
                          <Text class={`@Layout.fill truncate ${packClass("CharacterSheet", "set-name")}`} data-active={b().active}>{b().name}</Text>
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("CharacterSheet", "set-pieces")}`} data-active={b().active}>{b().pieces}</Text>
                        </View>
                        <Text class={`w-full ps-md ${packClass("CharacterSheet", "set-effect")}`}>{b().effect}</Text>
                      </View>
                    )}
                  </For>
                </View>
              </Show>
            </Scroll>

            <Show when={selectedSlot()}>
              {(slot) => (
                <View class={`@Layout.content flex-col w-full gap-sm p-md ${packClass("CharacterSheet", "slot")}`} role="region" label={slot().label}>
                  <View class="flex-row items-start w-full gap-sm">
                    <View class="flex-col gap-xxs @Layout.fill min-w-0">
                      <Text class={packClass("CharacterSheet", "slot-label")}>{slot().label}</Text>
                      <Text class={`truncate ${packClass("CharacterSheet", "slot-name")}`} data-empty={!slot().item}>
                        {slot().item ? slot().item!.name : t("rpg.sheet.emptySlot")}
                      </Text>
                      <Show when={slot().item?.summary}>
                        <Text class={`line-clamp-2 ${packClass("CharacterSheet", "slot-summary")}`}>{slot().item!.summary}</Text>
                      </Show>
                    </View>
                    <Show when={slot().item?.level}>
                      <Text class={`@Layout.content whitespace-nowrap ${packClass("CharacterSheet", "slot-level")}`}>{slot().item!.level}</Text>
                    </Show>
                  </View>
                  <View class="flex-row items-center w-full gap-sm">
                    <Button variant="primary" size="md" action="details" class="@Layout.fill justify-center" onPress={(e) => props.onSwapSlot?.(e, slot().id)}>
                      <Text>{t("rpg.sheet.swap")}</Text>
                    </Button>
                    <Show when={slot().item}>
                      <Button size="md" class="@Layout.fill justify-center" onPress={(e) => props.onUnequipSlot?.(e, slot().id)}>
                        <Text>{t("rpg.sheet.unequip")}</Text>
                      </Button>
                    </Show>
                  </View>
                </View>
              )}
            </Show>
          </View>
          </View>
        </View>
      </View>
    </Panel>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<CharacterSheetProps>> = {
  default: {
    name: "Kaelen Ashford",
    subtitle: "Dawnblade Vanguard",
    level: 24,
    power: "2,840",
    xpProgress: 0.7,
    xpText: "4,200 / 6,000 XP",
    portrait: 0,
    crestIcon: "crown",
    selectedSlot: "weapon",
    slots: [
      { id: "weapon", label: "Weapon", side: "left", item: { id: "blade", name: "Emberwake Blade", icon: "sword", rarity: "legendary", level: "iLvl 60", summary: "248 Attack · +14% Crit · +62 Fire DMG" } },
      { id: "offhand", label: "Shield", side: "left", item: { id: "shield", name: "Warden Shield", icon: "shield", rarity: "epic", level: "iLvl 56", summary: "184 Defense · 42% Block Value" } },
      { id: "helm", label: "Helm", side: "left", item: { id: "helm", name: "Sun Crown", icon: "crown", rarity: "rare", level: "iLvl 52", summary: "+24 Intellect · +12% Fire Resist" } },
      { id: "armor", label: "Armor", side: "left", item: { id: "chest", name: "Ashen Plate", icon: "shield", rarity: "epic", level: "iLvl 58", summary: "310 Defense · +420 Max HP" } },
      { id: "gloves", label: "Gloves", side: "right", item: { id: "gloves", name: "Cinder Grips", icon: "fire", rarity: "rare", level: "iLvl 50", summary: "+8% Attack Speed" } },
      { id: "boots", label: "Boots", side: "right", item: { id: "boots", name: "Gale Greaves", icon: "bolt", rarity: "uncommon", level: "iLvl 48", summary: "+12% Move Speed" } },
      { id: "ring", label: "Ring", side: "right", item: { id: "ring", name: "Moonlit Band", icon: "gem", rarity: "legendary", level: "iLvl 60", summary: "+16% Crit DMG · +12 Mana Regen" } },
      { id: "amulet", label: "Amulet", side: "right" },
    ],
    stats: [
      { id: "hp", label: "Max Health", value: "3,420", bonus: "+420", icon: "heart", bar: 86, tone: "success" },
      { id: "atk", label: "Attack Power", value: "612", bonus: "+248", icon: "sword", bar: 78, tone: "gold" },
      { id: "def", label: "Armor Defense", value: "494", bonus: "+184", icon: "shield", bar: 68, tone: "accent" },
      { id: "crit", label: "Crit Chance", value: "34%", bonus: "+14%", icon: "star", tone: "gold" },
      { id: "cdmg", label: "Crit Damage", value: "188%", bonus: "+38%", icon: "fire", tone: "gold" },
      { id: "spd", label: "Move Speed", value: "112%", bonus: "+12%", icon: "bolt", tone: "neutral" },
    ],
    setBonuses: [
      { id: "ember", name: "Emberwatch Vanguard", pieces: "2 / 4", effect: "+15% Fire Damage and ignite bursts on critical hits.", active: true },
      { id: "ward", name: "Lighthouse Bastion", pieces: "1 / 2", effect: "Blocking restores 6% Max Health.", active: false },
    ],
    onSelectSlot: press,
    onSwapSlot: press,
    onUnequipSlot: press,
    onRotate: press,
  },
};

export const actions = { details: "Swap equipment" } as const;
