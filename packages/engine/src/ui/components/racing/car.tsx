import { For, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel, HudPlate } from "../hud/hud-plate";

export interface RacingCarProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The tyres in the game's order (front left, front right, rear left, rear right), keyed rows of { id, label, text, state }: label and text as the game words them (FL, 92); state good, worn or bad, a green, gold or red ink on the tag (any other word, no ink). Two to a line. Empty hides the tyres. */
  tyres?: ReadonlyArray<{ id: string; label: string; text: string; state: string }>;
  /** The fuel left as a 0..1 fraction (above 1 shows full); negative hides the fuel. Default -1. */
  fuel?: number;
  /** The fuel as the game words it (18 L · 4 laps), after the bar; empty for none. */
  fuelText: string;
  /** The fuel is low: the bar turns to danger with a Fuel low word (data-low). */
  fuelLow: boolean;
  /** The team calls the car in: a Box this lap tag stands under the readout (data-pit). */
  pit: boolean;
}

/**
 * The player's car condition: each tyre's wear, the fuel left and whether
 * the team calls them into the pits, from `tyres`, `fuel` and `pit`. At the
 * bottom left: the tyres as tags two to a line,
 * each worded and inked by its wear, the fuel as a thin bar with the
 * game's words after it (danger and Fuel low when it runs low), and Box
 * this lap when the team calls the car in. Read only.
 *
 * Also known as: tyre wear, tire wear, fuel gauge, car damage, pit call, car status.
 */
export function RacingCar(props: RacingCarProps) {
  const slot = useDockedHudSlot();
  return (
    <View class={`@container/car-body @Layout.content group/car flex-col w-full max-w-pane-sm items-start ${packClass("RacingCar", "root")} ${props.class ?? ""}`} role="group" label={t("racing.car.name")} data-pit={props.pit} data-low={props.fuelLow} data-compact={slot?.().compact}>
      <HudPlate variant="tactical" accent={props.fuelLow ? "start" : "none"} tone="danger" class="items-start gap-y-1.5 max-w-full group-data-compact/car:gap-y-0.75">
      <Show when={(props.tyres ?? []).length}>
        <HudLabel class={`max-w-full ${packClass("RacingCar", "caption")}`}>{t("racing.car.tyres")}</HudLabel>
        <View class={`@Layout.grid grid-cols-2 gap-1.25 max-w-full group-data-compact/car:gap-0.75`} role="list" label={t("racing.car.tyres")}>
          <For each={props.tyres ?? []} key={(y) => y.id}>
            {(y) => (
              <Text
                class={`@Layout.text whitespace-nowrap overflow-hidden ${packClass("Chip", "frame")} ${packClass("RacingCar", "tyre")}`}
                role="listitem"
                data-good={y().state === "good"}
                data-worn={y().state === "worn"}
                data-bad={y().state === "bad"}
              >{`${y().label} ${y().text}`}</Text>
            )}
          </For>
        </View>
      </Show>
      <Show when={(props.fuel ?? -1) >= 0}>
        <View
          class={`flex-row items-center gap-x-2 max-w-full @Layout.text`}
          role="meter"
          label={props.fuelLow ? t("racing.car.fuelLow") : t("racing.car.fuel")}
          valueMin={0}
          valueMax={100}
          valueNow={(props.fuel ?? 0) >= 1 ? 100 : (props.fuel ?? 0) * 100}
          valueText={props.fuelText}
        >
          <Text class={`@Layout.content whitespace-nowrap ${packClass("Hud", "label")} ${packClass("RacingCar", "fuel-caption")}`}>
            {props.fuelLow ? t("racing.car.fuelLow") : t("racing.car.fuel")}
          </Text>
          <View class={`@Layout.text relative w-4xl h-meter-lg max-w-full overflow-hidden ${packClass("RacingCar", "fuel-track")}`}>
            <View class={`absolute left-0 top-0 h-full ${packClass("RacingCar", "fuel-fill")}`} style={{ width: `${Math.min(props.fuel ?? 0, 1) * 100}%` }} />
          </View>
          <Show when={props.fuelText !== ""}>
            <Text class={`@Layout.text ${packClass("RacingCar", "fuel")} whitespace-nowrap overflow-hidden`}>{props.fuelText}</Text>
          </Show>
        </View>
      </Show>
      <Show when={props.pit}>
        <View class={`max-w-full @Layout.text py-0 px-2 ${packClass("RacingCar", "pit")}`} role="status">
          <Text class={`${packClass("RacingCar", "pit-label")} whitespace-nowrap overflow-hidden`}>{t("racing.car.pit")}</Text>
        </View>
      </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingCarProps>> = {
  default: { "tyres": [{ "id": "fl", "label": "FL", "text": "92", "state": "good" }, { "id": "fr", "label": "FR", "text": "90", "state": "good" }, { "id": "rl", "label": "RL", "text": "71", "state": "worn" }, { "id": "rr", "label": "RR", "text": "48", "state": "bad" }], "fuel": -1, "fuelText": "", "fuelLow": false, "pit": false },
  fuel: { "tyres": [{ "id": "fl", "label": "FL", "text": "88", "state": "good" }, { "id": "fr", "label": "FR", "text": "86", "state": "good" }, { "id": "rl", "label": "RL", "text": "80", "state": "good" }, { "id": "rr", "label": "RR", "text": "79", "state": "good" }], "fuel": 0.62, "fuelText": "38 L · 7 laps", "fuelLow": false, "pit": false },
  fuelLow: { "tyres": [{ "id": "fl", "label": "FL", "text": "64", "state": "worn" }, { "id": "fr", "label": "FR", "text": "61", "state": "worn" }, { "id": "rl", "label": "RL", "text": "33", "state": "bad" }, { "id": "rr", "label": "RR", "text": "29", "state": "bad" }], "fuel": 0.08, "fuelText": "4 L · 1 lap", "fuelLow": true, "pit": true },
  overflow: { "tyres": [{ "id": "fl", "label": "Front left", "text": "100 % · 104 °C", "state": "good" }, { "id": "fr", "label": "Front right", "text": "100 % · 104 °C", "state": "good" }, { "id": "rl", "label": "Rear left", "text": "3 % · 141 °C", "state": "bad" }, { "id": "rr", "label": "Rear right", "text": "0 % · puncture", "state": "bad" }], "fuel": 3, "fuelText": "112.5 litres · 23 laps at this pace", "fuelLow": true, "pit": true },
};
