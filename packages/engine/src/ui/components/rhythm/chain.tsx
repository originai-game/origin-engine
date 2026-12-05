import { For, Show, View, t, packClass } from "@origingame/engine/ui";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudCounter, HudLabel, HudPlate } from "../hud/hud-plate";

export interface RhythmChainProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The score multiplier as the game words it (×4); empty hides the chain. */
  multiplier: string;
  /** How many of the steps to the next multiplier are lit, a count; 0 or less lights none. */
  step: number;
  /** The count of steps to the next multiplier; 0 or less hides the strip (at its top multiplier). Default 8. */
  steps?: number;
  /** Changes when the multiplier rises: the plate pops again (a new multiplier pops it too). */
  hit: number;
}

/**
 * The player's score multiplier and how close they are to the next one,
 * from `multiplier`, `step` and `steps`. A lit plate with the multiplier,
 * and beside it the steps to the next one as leaning pips. The game counts
 * both; read only.
 *
 * Also known as: multiplier, score multiplier, combo multiplier, streak meter, chain meter, groove meter.
 */
export function RhythmChain(props: RhythmChainProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`group/chain @container/chain-body @Layout.content w-full max-w-pane-md flex-row flex-wrap items-center gap-3 data-compact:gap-1 ${props.class ?? ""}`} role="group" label={t("rhythm.chain.name", { multiplier: props.multiplier })} data-compact={slot?.().compact}>
      <Show when={props.multiplier !== ""}>
        <Show when={`${props.multiplier}·${props.hit}`} keyed>
          {() => (
          <HudPlate variant="ribbon" accent="start" class={`items-baseline gap-x-2 ${packClass("RhythmChain", "plate")}`}>
            <HudLabel>{t("rhythm.chain.label")}</HudLabel>
            <HudCounter class={`pe-0.5 ${packClass("RhythmChain", "count")}`}>
              {props.multiplier}
            </HudCounter>
          </HudPlate>
          )}
        </Show>
        <Show when={(props.steps ?? 8) > 0}>
          <View
            class={`flex-row flex-wrap items-center max-w-full gap-1 ${packClass("RhythmChain", "meter")}`}
            role="meter"
            label={t("rhythm.chain.steps")}
            valueMin={0}
            valueMax={props.steps ?? 8}
            valueNow={props.step < 0 ? 0 : props.step > (props.steps ?? 8) ? (props.steps ?? 8) : props.step}
          >
            <For each={Array.from({ length: props.steps ?? 8 }, (_, i) => i)}>
              {(i) => <View class={`w-md h-meter-thick group-data-compact/chain:w-sm group-data-compact/chain:h-meter-lg ${i() < props.step ? packClass("RhythmChain", "fill") : packClass("RhythmChain", "track")}`} />}
            </For>
          </View>
        </Show>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmChainProps>> = {
  default: {"multiplier":"×4","step":6,"steps":8,"hit":1},
  empty: {"multiplier":"×1","step":0,"steps":8,"hit":0},
  top: {"multiplier":"×8","step":0,"steps":0,"hit":3},
  overflow: {"multiplier":"×128.75","step":19,"steps":20,"hit":4},
};
