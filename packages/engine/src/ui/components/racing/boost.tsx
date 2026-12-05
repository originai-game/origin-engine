import type { Texture } from "@origingame/engine";
import { For, Image, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudPlate } from "../hud/hud-plate";

export interface RacingBoostProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The meter's name as the game words it (Nitro, ERS, Boost); empty or absent takes the kit's (Boost). */
  label?: string;
  /** The meter's picture (og.load.texture) in a cut tile before it; 0 hides it. */
  icon: Texture | 0;
  /** The input that fires it as the game names it (Shift), on a key cap after the label; empty for none; hidden under a touch screen. */
  key: string;
  /** What is left now, in the same unit as max; 0 or less shows an empty bar, max or more a full one. */
  value: number;
  /** The most there can be, in the game's unit. Default 1; 0 or less shows an empty bar. */
  max?: number;
  /** The count of cells the bar is cut into, rounded down; 1 or less draws one bar. Default 5. */
  cells?: number;
  /** It is firing now: the fill glows (data-firing). */
  firing: boolean;
}

/**
 * How much boost (nitro, ERS) the player has left from `value` and `max`,
 * the key that fires it, and whether it is firing now. Beside the
 * tachometer: its picture in a cut tile, the name with the key, and a
 * leaning bar cut into cells, glowing while it fires. The game owns the
 * store and when it fires; read only.
 *
 * Also known as: nitro meter, nos gauge, ers meter, turbo bar, boost gauge, energy meter.
 */
export function RacingBoost(props: RacingBoostProps) {
  const slot = useDockedHudSlot();
  const label = () => ((props.label ?? "") !== "" ? (props.label ?? "") : t("racing.boost.name"));
  const frac = () => {
    const max = props.max ?? 1;
    return max <= 0 || props.value <= 0 ? 0 : props.value >= max ? 1 : props.value / max;
  };
  return (
    <View
      class={`@container/boost-body @Layout.content group/boost flex-row w-full max-w-pane-sm ${packClass("RacingBoost", "root")} ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="meter"
      label={label()}
      valueMin={0}
      valueMax={(props.max ?? 1) > 0 ? (props.max ?? 1) : 1}
      valueNow={Math.max(props.value, 0)}
      data-firing={props.firing}
    >
      <HudPlate variant="tactical" row accent={props.firing ? "glow" : "start"} tone="ally" class="w-full items-center gap-x-2.5 group-data-compact/boost:gap-x-1.5">
      <Show when={props.icon}>
        <Image src={props.icon} class={`size-icon-xxl @Layout.content ${packClass("RacingBoost", "image")} group-data-compact/boost:size-icon-lg`} />
      </Show>
      <View class={`@Layout.fill flex-col gap-y-1.25`}>
        <View class="flex-row items-center gap-x-2 @Layout.text">
          <Text class={`@Layout.text whitespace-nowrap overflow-hidden ${packClass("Hud", "label")} ${packClass("RacingBoost", "label")}`}>{label()}</Text>
          <Show when={(props.key ?? "") !== ""}>
            <Text class={` min-w-xs max-w-3/5 pointer-coarse:hidden ${packClass("RacingBoost", "key")} text-center whitespace-nowrap overflow-hidden py-0 px-1`}>{props.key}</Text>
          </Show>
        </View>
        <View class={`relative w-full h-meter-thick overflow-hidden ${packClass("RacingBoost", "track")} group-data-compact/boost:h-meter-lg`}>
          <View class={`absolute left-0 top-0 h-full ${packClass("RacingBoost", "fill")}`} style={{ width: `${frac() * 100}%` }} />
          {/* The cell cuts (a repeating-gradient mask in the svelte): one separator per cell. */}
          <For each={Array.from({ length: Math.max(1, Math.floor(props.cells ?? 5)) - 1 })}>
            {(_, i) => (
              <View
                class={`absolute h-full w-indicator ${packClass("RacingBoost", "cell")} pointer-events-none`}
                style={{ left: `${((i() + 1) / Math.max(1, Math.floor(props.cells ?? 5))) * 100}%` }}
              />
            )}
          </For>
        </View>
      </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingBoostProps>> = {
  default: { "label": "Nitro", "icon": 0, "key": "Shift", "value": 60, "max": 100, "cells": 5, "firing": false },
  firing: { "label": "Nitro", "icon": 0, "key": "Shift", "value": 92, "max": 100, "cells": 5, "firing": true },
  empty: { "label": "ERS", "icon": 0, "key": "", "value": 0, "max": 100, "cells": 1, "firing": false },
  overflow: { "label": "Energy Recovery System Deployment", "icon": 0, "key": "Left Shoulder + Right Trigger", "value": 250, "max": 100, "cells": 40, "firing": true },
};
