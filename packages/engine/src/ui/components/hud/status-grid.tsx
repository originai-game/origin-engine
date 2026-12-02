import { For, Icon, Show, Text, View, formatDuration, formatNumber, t } from "@origingame/engine/ui";
import "./status-grid.en.strings.ts";
import { HudPlate } from "./hud-plate";

export interface StatusGridEffect {
  id: string;
  /** An icon of the atlas. */
  icon: string;
  /** What a reader calls it (Haste). */
  name: string;
  /** How many are stacked; 1 is plain. */
  stacks?: number;
  /** Seconds left (0 lasts until removed). */
  remaining?: number;
  /** Seconds it runs (0 lasts until removed; past it, an extended effect, sweeps nothing). */
  duration?: number;
  /** In its last five seconds. */
  expiring?: boolean;
  /** magic, curse, poison, disease or bleed (debuffs only). */
  type?: string;
}

export interface StatusGridProps {
  class?: string;
  /** The buffs, in the game's order. */
  buffs?: ReadonlyArray<StatusGridEffect>;
  /** The debuffs, in their own row and bordered by type. */
  debuffs?: ReadonlyArray<StatusGridEffect>;
  /** Effects past the shown ones, folded into a +n tile (0: none). */
  more?: number;
}

/**
 * The effects on the hero, drawn over the scene: their icons in tiles,
 * buffs and debuffs in their own rows, a debuff rimmed by its type, each
 * with its stacks and the time left, expiring ones pulsing and a tile's
 * time sweeping as it runs out. The style wipes the time round the tile
 * (an SVG ring); here it is the pack's tile sweep, the time already run
 * darkened clockwise. The type notch is dropped (the rim carries the
 * type).
 */
// A debuff's edge by its type: theme roles, paired per scheme by the pack.
const EDGES: Record<string, string> = {
  magic: "inset-ring-info",
  curse: "inset-ring-epic",
  poison: "inset-ring-success",
  disease: "inset-ring-warn",
  bleed: "inset-ring-danger",
};

function effectTime(remaining: number): string {
  return remaining < 10 ? t("component.status-grid.seconds", { value: formatNumber(remaining, { decimals: 1 }) }) : formatDuration(remaining);
}

function EffectTile(props: { effect: StatusGridEffect; debuff: boolean }) {
  const remaining = () => props.effect.remaining ?? 0;
  const duration = () => props.effect.duration ?? 0;
  const stacks = () => props.effect.stacks ?? 0;
  const edge = () => (props.debuff ? EDGES[props.effect.type ?? ""] ?? "inset-ring-danger" : "inset-ring-border-strong");
  return (
    <View
      class="group/statusgrid flex-col items-center gap-y-0.5 min-w-md"
      label={props.effect.name}
      data-expiring={props.effect.expiring === true}
      data-type-magic={props.effect.type === "magic"}
      data-type-curse={props.effect.type === "curse"}
      data-type-poison={props.effect.type === "poison"}
      data-type-disease={props.effect.type === "disease"}
      data-type-bleed={props.effect.type === "bleed"}
    >
      <View
        class={`relative size-md overflow-hidden rounded-control bg-linear-to-b from-raised-lo to-surface ring ring-shade-deep flex-col items-center justify-center inset-ring-hairline ${edge()}`}
      >
        <Icon class="size-icon-lg text-fg text-shadow-tag group-data-expiring/statusgrid:animate-pulse" name={props.effect.icon} />
        <Show when={duration() > 0 && remaining() < duration()}>
          <View class="absolute inset-0 nine-tile bg-shade-deep" wipe={Math.min(Math.max(1 - remaining() / duration(), 0), 1)} />
        </Show>
      </View>
      <Show when={stacks() > 1 || remaining() > 0}>
        <View class="flex-row items-center gap-x-1">
          <Show when={stacks() > 1}>
            <Text class="bg-raised-pressed inset-ring-hairline inset-ring-border rounded-control px-1 text-xs font-bold tabular-nums whitespace-nowrap text-fg text-shadow-lift">
              {t("component.status-grid.stacks", { count: stacks() })}
            </Text>
          </Show>
          <Show when={remaining() > 0}>
            <Text class="bg-raised-pressed inset-ring-hairline inset-ring-border rounded-control px-1 text-xs font-bold tabular-nums whitespace-nowrap text-fg text-shadow-lift">
              {effectTime(remaining())}
            </Text>
          </Show>
        </View>
      </Show>
    </View>
  );
}

/**
 * Buffs and debuffs as a grid of tiles on a light tactical HUD plate
 * (HudPlate), the debuffs in their own row
 * bordered by type, and the effects past the shown ones folded into a +n
 * tile. Read only.
 */
export function StatusGrid(props: StatusGridProps) {
  const buffs = () => props.buffs ?? [];
  const debuffs = () => props.debuffs ?? [];
  return (
    <HudPlate variant="tactical" compact class={`min-w-0 max-w-sm gap-y-2 ${props.class ?? ""}`}>
      <View class="flex-row flex-wrap items-start max-w-full gap-x-3 gap-y-3" role="list" label={t("component.status-grid.buffs")}>
        <For each={buffs()} key={(e) => e.id}>
          {(e) => <EffectTile effect={e()} debuff={false} />}
        </For>
        <Show when={(props.more ?? 0) > 0}>
          <View class="flex-col items-center gap-y-0.5 min-w-md">
            <View class="relative size-md overflow-hidden rounded-control bg-linear-to-b from-raised-lo to-surface ring ring-shade-deep inset-ring-hairline inset-ring-border-strong flex-row items-center justify-center">
              <Text class="text-reading font-bold tabular-nums whitespace-nowrap text-fg text-shadow-lift">{`+${formatNumber(props.more ?? 0)}`}</Text>
            </View>
          </View>
        </Show>
      </View>
      <Show when={debuffs().length > 0}>
        <View class="flex-row flex-wrap items-start max-w-full gap-x-3 gap-y-3" role="list" label={t("component.status-grid.debuffs")}>
          <For each={debuffs()} key={(e) => e.id}>
            {(e) => <EffectTile effect={e()} debuff={true} />}
          </For>
        </View>
      </Show>
    </HudPlate>
  );
}

export const fixtures: Record<string, Partial<StatusGridProps>> = {
  default: {"more":2,"buffs":[{"id":"haste","icon":"bolt","name":"Haste","stacks":0,"remaining":12,"duration":30,"expiring":false},{"id":"shield","icon":"shield","name":"Barrier","stacks":3,"remaining":4.2,"duration":10,"expiring":true},{"id":"regen","icon":"heart","name":"Regrowth","stacks":0,"remaining":0,"duration":0,"expiring":false}],"debuffs":[{"id":"burn","icon":"fire","name":"Burning","stacks":2,"remaining":6,"duration":8,"expiring":false,"type":"magic"},{"id":"venom","icon":"drop","name":"Venom","stacks":0,"remaining":18,"duration":20,"expiring":false,"type":"poison"}]},
};
