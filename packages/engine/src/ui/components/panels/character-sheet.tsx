import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Progress } from "../../controls/progress";
import { Viewport3D } from "../../controls/viewport-3d";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { GameTile } from "../base/game-tile";
import "./character-sheet.en.strings.ts";

export interface PaperdollSlot {
  id: string;
  /** Slot label (e.g. "Weapon", "Shield", "Helm", "Armor"). */
  label: string;
  /** Column placement flanking the character stage: `"left"` or `"right"`. */
  side: "left" | "right";
  /** Optional silhouette atlas icon displayed faintly when the slot is empty. */
  emptyIcon?: string;
  /** Currently equipped item; omitted or undefined renders an empty recessed slot. */
  item?: {
    id: string;
    name: string;
    icon: string;
    texture?: Texture | 0;
    rarity: string;
    level?: string;
    summary?: string;
  };
}

export interface CharacterStat {
  id: string;
  label: string;
  value: string;
  icon?: string;
  /** Optional bonus value from gear (e.g. `"+42"`). */
  bonus?: string;
  /** Optional fill percentage (0..100) to render a compact stat bar. */
  bar?: number;
  tone?: "neutral" | "gold" | "accent" | "success" | "danger";
}

export interface CharacterSetBonus {
  id: string;
  name: string;
  pieces: string;
  effect: string;
  active: boolean;
}

export interface CharacterSheetProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Character name. */
  name: string;
  /** Character class, archetype, or title (e.g. "Dawnblade Vanguard"). */
  subtitle?: string;
  /** Character level. */
  level: number;
  /** Overall gear / combat power score (e.g. "2,840"). */
  power?: string;
  /** Progress to next level (0..1). */
  xpProgress?: number;
  /** Optional XP readout string (e.g. "4,200 / 6,000 XP"). */
  xpText?: string;
  /** Character portrait texture (og.load.texture); 0 shows class crest fallback. */
  portrait?: Texture | 0;
  /** Fallback crest icon when `portrait` is 0 (default `"shield"`). */
  crestIcon?: string;
  /** Optional custom 3D turntable / CameraView render slot replacing the portrait stage. */
  viewport?: (() => UiChild) | undefined;
  /** Paperdoll equipment slots flanking the center stage. */
  slots: ReadonlyArray<PaperdollSlot>;
  /** Controlled selected slot id. */
  selectedSlot?: string;
  /** Live combat & attribute stats shown on the summary panel. */
  stats: ReadonlyArray<CharacterStat>;
  /** Optional active equipment set bonuses. */
  setBonuses?: ReadonlyArray<CharacterSetBonus>;
  onSelectSlot?: (e: UiEvent, slotId: string) => void;
  onSwapSlot?: (e: UiEvent, slotId: string) => void;
  onUnequipSlot?: (e: UiEvent, slotId: string) => void;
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
 * Commercial RPG Character Sheet: equipment paperdoll slots flanking a
 * live `Viewport3D` character turntable stage with warm lit pedestal backdrop,
 * paired with a live combat attribute summary, set bonuses, and selected slot
 * quick-actions.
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
                            class="relative w-full h-meter rounded-capsule bg-surface-sunk border border-border overflow-hidden"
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
