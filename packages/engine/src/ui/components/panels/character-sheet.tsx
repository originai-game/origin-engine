import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Progress } from "../../controls/progress";
import { Viewport3D } from "../../controls/viewport-3d";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { GameTile } from "../base/game-tile";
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
    /** Item level as the game words it (iLvl 60), a badge in the selected-slot panel; omitted hides it. */
    level?: string;
    /** One-line stat summary in the selected-slot panel (clamped to 2 lines); omitted hides it. */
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
  /** Optional bonus value from gear (e.g. `"+42"`). */
  bonus?: string;
  /** Optional fill percentage (0..100, clamped) to render a compact stat bar; omitted shows no bar. */
  bar?: number;
  /** Colour of the value and bar: neutral (default), gold, accent, success or danger. */
  tone?: "neutral" | "gold" | "accent" | "success" | "danger";
}

/** One equipment set bonus. */
export interface CharacterSetBonus {
  /** Stable key. */
  id: string;
  /** The set's name. */
  name: string;
  /** Pieces worn as the game words it (2 / 4), shown as a badge. */
  pieces: string;
  /** What the bonus does, one sentence. */
  effect: string;
  /** In effect: the name and badge are lit; false dims them. */
  active: boolean;
}

export interface CharacterSheetProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Character name. */
  name: string;
  /** Character class, archetype, or title (e.g. "Dawnblade Vanguard"). */
  subtitle?: string;
  /** Character level, shown as a level badge beside the name. */
  level: number;
  /** Overall gear / combat power score (e.g. "2,840"); omitted or empty hides the badge. */
  power?: string;
  /** Progress to the next level, a 0..1 fraction (clamped); omitted hides the XP bar. */
  xpProgress?: number;
  /** Optional XP readout string over the XP bar (e.g. "4,200 / 6,000 XP"); only shown with `xpProgress`. */
  xpText?: string;
  /** Character portrait or render-target texture on the centre stage; 0 or omitted shows the `crestIcon` on a pedestal. Ignored when `viewport` is given. */
  portrait?: Texture | 0;
  /** Crest icon beside the name and on the stage when `portrait` is 0 (default `"shield"`; empty is also `"shield"`). */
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

function statToneClass(tone: CharacterStat["tone"]): string {
  if (tone === "gold") return "text-gold";
  if (tone === "accent") return "text-accent";
  if (tone === "success") return "text-success";
  if (tone === "danger") return "text-danger";
  return "text-fg";
}

function statBarFillClass(tone: CharacterStat["tone"]): string {
  if (tone === "gold") return "bg-gold";
  if (tone === "accent") return "bg-accent";
  if (tone === "success") return "bg-success";
  if (tone === "danger") return "bg-danger";
  return "bg-fg-muted";
}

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
 * the selected slot. Equipment paperdoll slots flank a live `Viewport3D`
 * character turntable stage with a lit pedestal backdrop, paired with the
 * attribute summary, set bonuses and the selected slot's quick-actions.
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

  return (
    <View
      class={`@container/character-sheet @Layout.fill w-full flex-col gap-md p-md ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.name || t("rpg.sheet.title")}
      onAction={selectedSlot() ? { details: (e) => props.onSwapSlot?.(e, selectedSlot()!.id) } : undefined}
    >
      <View class="flex-row flex-wrap items-center justify-between gap-md border-b border-border-muted pb-sm px-xs">
        <View class="flex-row items-center gap-md">
          <View class="size-control-lg rounded-card bg-accent text-accent-fg items-center justify-center shadow-glow-sm">
            <Icon class="size-icon-lg" name={props.crestIcon || "shield"} />
          </View>
          <View class="flex-col gap-0">
            <View class="flex-row flex-wrap items-baseline gap-sm">
              <Text class="font-display text-xl font-bold text-fg leading-tight">{props.name}</Text>
              <Badge tone="gold" variant="soft">
                <Text class="tabular-nums whitespace-nowrap">
                  {t("rpg.sheet.level", { level: formatNumber(props.level) })}
                </Text>
              </Badge>
            </View>
            <Show when={props.subtitle}>
              <Text class="text-sm font-semibold text-fg-muted">
                {props.subtitle}
              </Text>
            </Show>
          </View>
        </View>

        <View class="flex-row flex-wrap items-center gap-md">
          <Show when={props.xpProgress !== undefined}>
            <View class="w-4xl gap-xxs">
              <Show when={props.xpText}>
                <Text class="text-sm font-semibold tabular-nums text-fg-muted text-end">
                  {props.xpText}
                </Text>
              </Show>
              <Progress size="sm" value={xpPercent()} label={props.xpText || props.name} />
            </View>
          </Show>
          <Show when={props.power}>
            <Badge tone="gold" variant="solid" class="px-md py-xs">
              <Icon class="size-icon-xs" name="sword" />
              <Text class="font-bold tabular-nums whitespace-nowrap">
                {t("rpg.sheet.power", { power: props.power! })}
              </Text>
            </Badge>
          </Show>
        </View>
      </View>

      <AdaptiveSplit
        at="md"
        proportion="wide-start"
        class="@Layout.fill"
        gridClass="gap-lg"
        start={() => (
          <View
            class="flex-row items-stretch justify-center gap-md @Layout.fill w-full"
            role="group"
            label={t("rpg.sheet.equipment")}
          >
            <View class="flex-col justify-between gap-sm @Layout.content">
              <For each={leftSlots()} key={(slot) => slot.id}>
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

            <Show
              when={props.viewport}
              fallback={
                <Viewport3D
                  class="@Layout.fill w-full min-h-5xl bg-linear-to-b from-stage-raised via-stage-surface to-stage-raised inset-ring-hairline inset-ring-border shadow-sunk"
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
                      <View class="absolute inset-0 bg-radial from-gold/22 via-accent/10 via-45% to-transparent pointer-events-none" />
                      <View class="relative w-full flex-row items-center justify-between gap-xs">
                        <Badge tone="gold" variant="solid">
                          <Icon class="size-icon-xxs" name="shield" />
                          <Text class="tabular-nums whitespace-nowrap">
                            {`${props.slots.filter((s) => Boolean(s.item)).length} / ${props.slots.length}`}
                          </Text>
                        </Badge>
                      </View>
                      <View class="relative w-5xl h-lg mb-xl items-center justify-center">
                        <View class="absolute inset-0 rounded-full bg-radial from-gold/45 via-gold/15 to-transparent" />
                        <View class="w-4xl h-md rounded-full inset-ring-regular inset-ring-gold/50 shadow-glow-sm shadow-gold/30" />
                      </View>
                    </View>
                  )}
                />
              }
            >
              <View class="relative @Layout.fill min-h-5xl rounded-panel overflow-hidden border border-border">
                {props.viewport?.()}
              </View>
            </Show>

            <View class="flex-col justify-between gap-sm @Layout.content">
              <For each={rightSlots()} key={(slot) => slot.id}>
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
          </View>
        )}
        end={() => (
          <View class="flex-col @Layout.fill gap-md">
            <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-md pe-xs">
              <View class={`flex-col gap-sm p-md rounded-card ${packClass("Well", "frame")}`}>
                <Text class="font-display text-lg font-bold text-gold">
                  {t("rpg.sheet.attributes")}
                </Text>
                <View class="flex-col gap-sm">
                  <For each={props.stats} key={(s) => s.id}>
                    {(s) => (
                      <View class="flex-col gap-xs">
                        <View class="flex-row items-center justify-between gap-sm">
                          <View class="flex-row items-center gap-xs @Layout.text">
                            <Show when={s().icon}>
                              <Icon class="size-icon-xs text-fg-muted @Layout.content" name={s().icon!} />
                            </Show>
                            <Text class="text-sm text-fg-muted truncate">{s().label}</Text>
                          </View>
                          <View class="flex-row items-baseline gap-xs @Layout.content">
                            <Text class={`text-sm font-bold tabular-nums whitespace-nowrap ${statToneClass(s().tone)}`}>
                              {s().value}
                            </Text>
                            <Show when={s().bonus}>
                              <Text class="text-sm font-semibold tabular-nums text-success whitespace-nowrap">
                                {s().bonus}
                              </Text>
                            </Show>
                          </View>
                        </View>
                        <Show when={s().bar !== undefined}>
                          <View
                            class="relative w-full h-meter rounded-capsule border border-border overflow-hidden"
                            role="meter"
                            label={s().label}
                            valueMin={0}
                            valueMax={100}
                            valueNow={Math.max(0, Math.min(100, s().bar ?? 0))}
                          >
                            <View
                              class={`h-full rounded-capsule ${statBarFillClass(s().tone)}`}
                              style={{ width: `${Math.max(0, Math.min(100, s().bar ?? 0))}%` }}
                            />
                          </View>
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </View>

              <Show when={(props.setBonuses ?? []).length > 0}>
                <View class={`flex-col gap-sm p-md rounded-card ${packClass("Well", "frame")}`}>
                  <Text class="font-display text-lg font-bold text-gold">
                    {t("rpg.sheet.setBonuses")}
                  </Text>
                  <For each={props.setBonuses ?? []} key={(b) => b.id}>
                    {(b) => (
                      <View class="flex-col gap-xxs">
                        <View class="flex-row items-center justify-between gap-xs">
                          <Text class={`text-sm font-bold ${b().active ? "text-gold" : "text-fg-muted"}`}>
                            {b().name}
                          </Text>
                          <Badge tone={b().active ? "gold" : "neutral"} variant="soft">
                            <Text class="tabular-nums whitespace-nowrap">{b().pieces}</Text>
                          </Badge>
                        </View>
                        <Text class="text-sm text-fg-muted">{b().effect}</Text>
                      </View>
                    )}
                  </For>
                </View>
              </Show>
            </Scroll>

            <Show when={selectedSlot()}>
              {(slot) => (
                <View class={`flex-col gap-sm p-md rounded-card border border-border ${packClass("Plate", "frame", "tight")}`}>
                  <View class="flex-row items-center justify-between gap-sm">
                    <View class="flex-col gap-xxs @Layout.text">
                      <Text class="font-display text-lg font-bold text-gold">
                        {slot().label}
                      </Text>
                      <Text class="text-base font-bold text-fg truncate">
                        {slot().item ? slot().item!.name : t("rpg.sheet.emptySlot")}
                      </Text>
                      <Show when={slot().item?.summary}>
                        <Text class="text-sm text-fg-muted line-clamp-2">{slot().item!.summary}</Text>
                      </Show>
                    </View>
                    <Show when={slot().item?.level}>
                      <Badge tone="gold" variant="soft">
                        <Text class="tabular-nums whitespace-nowrap">{slot().item!.level}</Text>
                      </Badge>
                    </Show>
                  </View>

                  <View class="flex-row items-center gap-sm">
                    <Button
                      variant="primary"
                      size="sm"
                      class="@Layout.fill justify-center"
                      onPress={(e) => props.onSwapSlot?.(e, slot().id)}
                    >
                      <Text>{t("rpg.sheet.swap")}</Text>
                    </Button>
                    <Show when={slot().item}>
                      <Button
                        variant="outline"
                        size="sm"
                        class="@Layout.fill justify-center"
                        onPress={(e) => props.onUnequipSlot?.(e, slot().id)}
                      >
                        <Text>{t("rpg.sheet.unequip")}</Text>
                      </Button>
                    </Show>
                  </View>
                </View>
              )}
            </Show>
          </View>
        )}
      />
    </View>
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
