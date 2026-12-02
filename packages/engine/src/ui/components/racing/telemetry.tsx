import { For, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudCounter, HudLabel, HudPlate } from "../hud/hud-plate";

/** The rev strip's light segments, left to right. */
const SEGMENTS = Array.from({ length: 24 }, (_, i) => i);

export interface RacingTelemetryProps {
  class?: string;
  /** The speed as the game measures it, already in its units (a whole number reads best). */
  speed: number;
  /** The speed's unit as the game words it (km/h, mph); shown under the figure and read with it. */
  units: string;
  /** The gear as the game names it: R, N, 1 to 8; on a tag in the HUD's accent; empty hides it. */
  gear: string;
  /** The gearbox's mode as the game words it (Auto, Manual), beside the gear; empty hides it. */
  mode: string;
  /** Engine speed now: the rev arc's length. */
  rpm: number;
  /** The top of the rev range, the arc's end. Default 1. */
  rpmMax?: number;
  /** The engine speed where the red zone starts, marked on the arc (lit, with data-redline on the frame, once the revs reach it); 0 is none. */
  redline: number;
  /** The dial's figures, keyed rows of { id, value, label }: value an engine speed on the arc, label its figure as the game words it (2 for 2,000 rpm); a figure at or past the redline is red. A tick stands by each. Empty draws none. A phone shows the ticks alone. */
  scale?: ReadonlyArray<{ id: string; value: number; label: string }>;
  /** The share of the shift lights lit, 0 to 1, as the game decides it (seven cells, green to amber to red); negative hides the lights. Default -1. */
  lights?: number;
  /** The game's shift cue: the Shift word stands beside the gear in place of the mode, and the frame takes data-shift. */
  shift: boolean;
}

/**
 * The speed and revs at the bottom right on a glass plate lit down its end
 * (HudPlate tactical): the revs as a leaning strip of light segments, white
 * up to the engine speed and red past the redline, the dial's figures
 * under it at their engine speeds, the shift lights over it (seven cells,
 * green to amber to red), then the speed huge and slanted in the game's
 * units beside the gear on a lit badge with the gearbox's mode (or Shift).
 * The game decides every figure, the lights and the shift cue; read only.
 */
export function RacingTelemetry(props: RacingTelemetryProps) {
  const slot = useDockedHudSlot();
  const max = () => props.rpmMax ?? 1;
  const at = (v: number) => (max() > 0 ? (v <= 0 ? 0 : v >= max() ? 1 : v / max()) : 0);
  const redFrom = () => (props.redline > 0 && max() > 0 && props.redline < max() ? at(props.redline) : 2);
  return (
    <View
      class={`@container/telemetry-body @Layout.content group/tel flex-row justify-end w-pane-xs max-w-full text-fg ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("racing.telemetry.name")}
      data-shift={props.shift}
      data-redline={props.redline > 0 && props.rpm >= props.redline}
    >
      <HudPlate variant="tactical" accent="end" tone={props.shift ? "danger" : "accent"} class="w-full gap-y-1.5">
        <Show when={(props.lights ?? -1) >= 0}>
          <View
            class="flex-row items-center justify-center gap-x-1 w-full"
            role="meter"
            label={t("racing.telemetry.lights")}
            valueMin={0}
            valueMax={100}
            valueNow={(props.lights ?? 0) >= 1 ? 100 : (props.lights ?? 0) * 100}
          >
            <For each={[0, 1, 2, 3, 4, 5, 6]}>
              {(i) => {
                const lit = () => Math.min(Math.max(props.lights ?? 0, 0), 1) >= (i() + 1) / 7 - 0.04;
                const tone = i() < 3 ? "data-lit:bg-boon data-lit:shadow-glow-sm data-lit:shadow-boon" : i() < 5 ? "data-lit:bg-gold data-lit:shadow-glow-sm data-lit:shadow-gold" : "data-lit:bg-foe data-lit:shadow-glow-sm data-lit:shadow-foe";
                return <View class={`size-dot-lg rounded-full bg-track group-data-shift/tel:animate-pulse ${tone}`} data-lit={lit()} />;
              }}
            </For>
          </View>
        </Show>
        <View
          class="flex-col gap-y-0.5 w-full"
          role="meter"
          label={t("racing.telemetry.rpm")}
          valueMin={0}
          valueMax={max()}
          valueNow={props.rpm}
          valueText={t("racing.telemetry.rpmValue", { rpm: props.rpm })}
        >
          <View class="flex-row items-stretch gap-x-0.5 w-full h-meter-lg -skew-x-22 @max-reflow/telemetry-body:h-meter group-data-compact/tel:h-meter">
            <For each={SEGMENTS}>
              {(i) => {
                const lit = () => (i() + 0.5) / SEGMENTS.length <= at(props.rpm);
                const red = () => i() / SEGMENTS.length >= redFrom();
                return (
                  <View
                    class={`@Layout.fill h-full ${lit() ? (red() ? "bg-foe shadow-glow-sm shadow-foe" : "bg-linear-to-b from-fg to-fg-muted") : red() ? "bg-foe/30" : "bg-track"}`}
                  />
                );
              }}
            </For>
          </View>
          <Show when={(props.scale ?? []).length}>
            <View class="relative w-full h-icon-xs">
              <For each={props.scale ?? []} key={(s) => s.id}>
                {(s) => {
                  const red = () => props.redline > 0 && s().value >= props.redline;
                  return (
                    <View class="absolute top-0 flex-col items-center -translate-x-1/2" style={{ left: `${at(s().value) * 100}%` }} data-red={red()}>
                      <View class="w-line h-dot bg-fg-muted data-red:bg-foe" data-red={red()} />
                      <Text class="text-2xs leading-none font-bold tabular-nums whitespace-nowrap text-fg-muted data-red:text-foe-ink @max-reflow/telemetry-body:hidden" data-red={red()}>
                        {s().label}
                      </Text>
                    </View>
                  );
                }}
              </For>
            </View>
          </Show>
        </View>
        <View class="flex-row items-end justify-end gap-x-3 w-full @Layout.text">
          <View
            class="@Layout.text flex-col items-end"
            role="group"
            label={t("racing.telemetry.speed", { speed: props.speed, units: props.units })}
          >
            <HudCounter class="pe-2 text-8xl italic @max-reflow/telemetry-body:text-5xl group-data-compact/tel:text-5xl">{formatNumber(props.speed)}</HudCounter>
            <HudLabel class="max-w-full overflow-hidden pe-2">{props.units}</HudLabel>
          </View>
          <Show when={props.gear !== "" || props.mode !== "" || props.shift}>
            <View class="@Layout.content flex-col items-center gap-y-1 pb-0.5">
              <Show when={props.gear !== ""}>
                <Text
                  class="@Layout.content min-w-control-sm py-0.5 px-2 text-center font-display text-display-sm leading-none font-bold tabular-nums whitespace-nowrap text-hud-accent-fg bg-linear-to-b from-hud-accent-hi to-hud-accent rounded-control shadow-glow-sm shadow-hud-accent group-data-shift/tel:from-danger-hi group-data-shift/tel:to-danger group-data-shift/tel:shadow-danger @max-reflow/telemetry-body:text-title"
                  role="image"
                  label={t("racing.telemetry.gearValue", { gear: props.gear })}
                >
                  {props.gear}
                </Text>
              </Show>
              <Show when={props.shift} fallback={
                <Show when={props.mode !== ""}>
                  <HudLabel class="max-w-xxl overflow-hidden">{props.mode}</HudLabel>
                </Show>
              }>
                <Text role="status" class={`whitespace-nowrap ${packClass("Hud", "label")} text-foe-ink animate-pulse`}>{t("racing.telemetry.shift")}</Text>
              </Show>
            </View>
          </Show>
        </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RacingTelemetryProps>> = {
  default: { "speed": 247, "units": "km/h", "gear": "5", "mode": "Auto", "rpm": 6900, "rpmMax": 10500, "redline": 8500, "lights": 0.857, "shift": false, "scale": [{ "id": "0", "value": 0, "label": "0" }, { "id": "2", "value": 2000, "label": "2" }, { "id": "4", "value": 4000, "label": "4" }, { "id": "6", "value": 6000, "label": "6" }, { "id": "8", "value": 8000, "label": "8" }, { "id": "10", "value": 10000, "label": "10" }] },
  redline: { "speed": 288, "units": "km/h", "gear": "6", "mode": "Manual", "rpm": 9800, "rpmMax": 10500, "redline": 8500, "lights": 1, "shift": true, "scale": [{ "id": "0", "value": 0, "label": "0" }, { "id": "2", "value": 2000, "label": "2" }, { "id": "4", "value": 4000, "label": "4" }, { "id": "6", "value": 6000, "label": "6" }, { "id": "8", "value": 8000, "label": "8" }, { "id": "10", "value": 10000, "label": "10" }] },
  pit: { "speed": 60, "units": "km/h", "gear": "2", "mode": "Limiter", "rpm": 3100, "rpmMax": 10500, "redline": 8500, "lights": 0, "shift": false, "scale": [{ "id": "0", "value": 0, "label": "0" }, { "id": "2", "value": 2000, "label": "2" }, { "id": "4", "value": 4000, "label": "4" }, { "id": "6", "value": 6000, "label": "6" }, { "id": "8", "value": 8000, "label": "8" }, { "id": "10", "value": 10000, "label": "10" }] },
  reverse: { "speed": 12, "units": "mph", "gear": "R", "mode": "", "rpm": 2300, "rpmMax": 8000, "redline": 7000, "lights": -1, "shift": false, "scale": [] },
  idle: { "speed": 0, "units": "km/h", "gear": "N", "mode": "Auto", "rpm": 900, "rpmMax": 9000, "redline": 0, "lights": 0, "shift": false, "scale": [{ "id": "0", "value": 0, "label": "0" }, { "id": "3", "value": 3000, "label": "3" }, { "id": "6", "value": 6000, "label": "6" }, { "id": "9", "value": 9000, "label": "9" }] },
  overflow: { "speed": 1408, "units": "Kilometer pro Stunde", "gear": "10", "mode": "Sequenziell mit Wippen", "rpm": 18500, "rpmMax": 18000, "redline": 15000, "lights": 1, "shift": true, "scale": [{ "id": "0", "value": 0, "label": "0" }, { "id": "6", "value": 6000, "label": "6000" }, { "id": "12", "value": 12000, "label": "12000" }, { "id": "18", "value": 18000, "label": "18000" }] },
};
