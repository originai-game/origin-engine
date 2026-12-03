import { For, Icon, Show, Text, View, formatDuration, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./status-grid.en.strings.ts";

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
// A debuff's edge by its type, as a theme role.
const EDGES: Record<string, string> = {
  magic: packClass("StatusGrid", "edge", "magic"),
  curse: packClass("StatusGrid", "edge", "curse"),
  poison: packClass("StatusGrid", "edge", "poison"),
  disease: packClass("StatusGrid", "edge", "disease"),
  bleed: packClass("StatusGrid", "edge", "bleed"),
};

function effectTime(remaining: number): string {
  return remaining < 10 ? t("component.status-grid.seconds", { value: formatNumber(remaining, { decimals: 1 }) }) : formatDuration(remaining);
}

function EffectTile(props: { effect: StatusGridEffect; debuff: boolean }) {
  const remaining = () => props.effect.remaining ?? 0;
  const duration = () => props.effect.duration ?? 0;
  const stacks = () => props.effect.stacks ?? 0;
  const edge = () => (props.debuff ? EDGES[props.effect.type ?? ""] ?? packClass("StatusGrid", "edge", "debuff") : packClass("StatusGrid", "edge", "buff"));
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
        class={`relative size-md overflow-hidden rounded-control bg-well/90 shadow-raise ${packClass("StatusGrid", "tile")} flex-col items-center justify-center ${edge()}`}
      >
        <Icon class={`size-icon-lg ${packClass("StatusGrid", "icon")}`} name={props.effect.icon} />
        <Show when={duration() > 0 && remaining() < duration()}>
          <View class={`absolute inset-0 pointer-events-none opacity-sweep ${packClass("StatusGrid", "sweep")}`} wipe={Math.min(Math.max(1 - remaining() / duration(), 0), 1)} />
        </Show>
        <Show when={stacks() > 1}>
          <Text class={`absolute end-0 bottom-0 px-0.5 rounded-tl-control ${packClass("StatusGrid", "badge")} bg-stage text-stage-fg text-2xs font-bold tabular-nums leading-flat pointer-events-none`}>
            {t("component.status-grid.stacks", { count: stacks() })}
          </Text>
        </Show>
      </View>
      <Show when={remaining() > 0}>
        <Text class={`px-1 rounded-control ${packClass("StatusGrid", "badge")} bg-stage/90 text-2xs font-bold tabular-nums leading-flat text-shadow-lift whitespace-nowrap ${props.effect.expiring ? "text-fx-gold" : "text-stage-fg"}`}>
          {effectTime(remaining())}
        </Text>
      </Show>
    </View>
  );
}

/**
 * Frameless floating buff & debuff status tiles directly over the scene:
 * buffs and debuffs in clean rows, type-coloured rims, corner-pinned stack
 * counts, and crisp outlined timers beneath each tile. Read only.
 */
export function StatusGrid(props: StatusGridProps) {
  const buffs = () => props.buffs ?? [];
  const debuffs = () => props.debuffs ?? [];
  return (
    <View class={`flex-col items-start min-w-0 max-w-sm gap-y-2 ${props.class ?? ""}`}>
      <View class="flex-row flex-wrap items-start max-w-full gap-x-2 gap-y-2" role="list" label={t("component.status-grid.buffs")}>
        <For each={buffs()} key={(e) => e.id}>
          {(e) => <EffectTile effect={e()} debuff={false} />}
        </For>
        <Show when={(props.more ?? 0) > 0}>
          <View class="flex-col items-center gap-y-0.5 min-w-md">
            <View class={`relative size-md overflow-hidden rounded-control ${packClass("StatusGrid", "more")} bg-stage/90 border-hairline border-stage-border shadow-raise flex-row items-center justify-center`}>
              <Text class={`text-xs font-bold text-shadow-lift whitespace-nowrap ${packClass("StatusGrid", "more-count")} text-stage-fg`}>{`+${formatNumber(props.more ?? 0)}`}</Text>
            </View>
          </View>
        </Show>
      </View>
      <Show when={debuffs().length > 0}>
        <View class="flex-row flex-wrap items-start max-w-full gap-x-2 gap-y-2" role="list" label={t("component.status-grid.debuffs")}>
          <For each={debuffs()} key={(e) => e.id}>
            {(e) => <EffectTile effect={e()} debuff={true} />}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<StatusGridProps>> = {
  default: {"more":2,"buffs":[{"id":"haste","icon":"bolt","name":"Haste","stacks":0,"remaining":12,"duration":30,"expiring":false},{"id":"shield","icon":"shield","name":"Barrier","stacks":3,"remaining":4.2,"duration":10,"expiring":true},{"id":"regen","icon":"heart","name":"Regrowth","stacks":0,"remaining":0,"duration":0,"expiring":false}],"debuffs":[{"id":"burn","icon":"fire","name":"Burning","stacks":2,"remaining":6,"duration":8,"expiring":false,"type":"magic"},{"id":"venom","icon":"drop","name":"Venom","stacks":0,"remaining":18,"duration":20,"expiring":false,"type":"poison"}]},
};
