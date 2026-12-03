import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { IconButton } from "../../controls/icon-button";
import { Progress } from "../../controls/progress";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { GameTile } from "../base/game-tile";
import "./character-sheet.en.strings.ts";

export interface PaperdollSlot {
  id: string;
  /** Slot label (e.g. "Weapon", "Shield", "Helm", "Armor"). */
  label: string;
  /** Column placement flanking the character stage: `"left"` or `"right"`. */
  side: "left" | "right";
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

/**
 * Commercial RPG Character Sheet: equipment paperdoll slots flanking a
 * dramatic character portrait / 3D turntable stage, paired with a live combat
 * attribute summary, set bonuses, and selected slot quick-actions.
 */
export function CharacterSheet(props: CharacterSheetProps) {
  const localSlot = createSignal(props.selectedSlot ?? props.slots.find((s) => s.item)?.id ?? props.slots[0]?.id ?? "");
  const yawAngle = createSignal(0);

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
            <Text class="font-display text-lg font-bold tabular-nums">{formatNumber(props.level)}</Text>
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
              <Text class="text-xs font-semibold uppercase tracking-kicker text-fg-muted">
                {props.subtitle}
              </Text>
            </Show>
          </View>
        </View>

        <View class="flex-row flex-wrap items-center gap-md">
          <Show when={props.xpProgress !== undefined}>
            <View class="w-4xl gap-xxs">
              <Show when={props.xpText}>
                <Text class="text-2xs font-semibold tabular-nums text-fg-muted text-end">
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

            <View
              class="relative @Layout.fill min-h-5xl rounded-panel overflow-hidden bg-stage border border-stage-border flex-col items-center justify-between p-md"
              label={t("rpg.sheet.turntable")}
            >
              <View class="absolute inset-0 bg-radial from-stage-raised/80 via-stage/40 to-stage pointer-events-none" />
              <View class="relative w-full flex-row items-center justify-between gap-xs">
                <Badge tone="neutral" variant="soft">
                  <Text class="text-2xs uppercase tracking-kicker whitespace-nowrap">
                    {props.subtitle || t("rpg.sheet.title")}
                  </Text>
                </Badge>
                <Show when={yawAngle() !== 0}>
                  <Text class="text-2xs font-bold tabular-nums text-stage-muted">
                    {`${yawAngle()}°`}
                  </Text>
                </Show>
              </View>

              <View class="relative @Layout.fill w-full items-center justify-center py-md">
                <Show
                  when={props.viewport}
                  fallback={
                    <Show
                      when={(props.portrait ?? 0) !== 0}
                      fallback={
                        <View class="flex-col items-center justify-center gap-md">
                          <View class="size-4xl rounded-capsule bg-stage-surface border border-gold/50 shadow-glow items-center justify-center">
                            <Icon class="size-icon-display text-gold" name={props.crestIcon || "shield"} />
                          </View>
                          <View class="w-3xl h-dot rounded-capsule bg-gold/25" />
                        </View>
                      }
                    >
                      <Image class="size-full max-h-5xl object-contain" src={props.portrait} />
                    </Show>
                  }
                >
                  {props.viewport?.()}
                </Show>
              </View>

              <View class="relative flex-row items-center justify-center gap-md w-full">
                <IconButton
                  variant="outline"
                  size="sm"
                  icon="chevronLeft"
                  label={t("rpg.sheet.rotateLeft")}
                  onPress={(e) => {
                    yawAngle.set((yawAngle() - 45 + 360) % 360);
                    props.onRotate?.(e, "left");
                  }}
                />
                <View class="w-xl h-line bg-stage-border" />
                <IconButton
                  variant="outline"
                  size="sm"
                  icon="chevronRight"
                  label={t("rpg.sheet.rotateRight")}
                  onPress={(e) => {
                    yawAngle.set((yawAngle() + 45) % 360);
                    props.onRotate?.(e, "right");
                  }}
                />
              </View>
            </View>

            <View class="flex-col justify-between gap-sm @Layout.content">
              <For each={rightSlots()} key={(slot) => slot.id}>
                {(slot) => (
                  <GameTile
                    size="md"
                    empty={!slot().item}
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
                <Text class="text-xs font-bold uppercase tracking-kicker text-fg-subtle">
                  {t("rpg.sheet.attributes")}
                </Text>
                <View class="flex-col gap-sm">
                  <For each={props.stats} key={(s) => s.id}>
                    {(s) => (
                      <View class="flex-col gap-xxs">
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
                              <Text class="text-xs font-semibold tabular-nums text-success whitespace-nowrap">
                                {s().bonus}
                              </Text>
                            </Show>
                          </View>
                        </View>
                        <Show when={s().bar !== undefined}>
                          <Progress size="sm" value={s().bar ?? 0} label={s().label} />
                        </Show>
                      </View>
                    )}
                  </For>
                </View>
              </View>

              <Show when={(props.setBonuses ?? []).length > 0}>
                <View class={`flex-col gap-sm p-md rounded-card ${packClass("Well", "frame")}`}>
                  <Text class="text-xs font-bold uppercase tracking-kicker text-fg-subtle">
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
                        <Text class="text-caption text-fg-muted">{b().effect}</Text>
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
                      <Text class="text-2xs font-bold uppercase tracking-kicker text-fg-subtle">
                        {slot().label}
                      </Text>
                      <Text class="text-base font-bold text-fg truncate">
                        {slot().item ? slot().item!.name : t("rpg.sheet.emptySlot")}
                      </Text>
                      <Show when={slot().item?.summary}>
                        <Text class="text-xs text-fg-muted line-clamp-2">{slot().item!.summary}</Text>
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
