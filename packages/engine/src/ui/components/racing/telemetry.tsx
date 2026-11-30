import { For, Show, Text, View, formatNumber, t } from "@origingame/engine/ui";
import "./racing.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";

/** The rev arc's start: the lower left, −135° from up, sweeping clockwise over the top. */
const REV_START = -(3 * Math.PI) / 4;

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
 * The tachometer at the bottom right: the revs as a white arc round a dark
 * glass face with the red zone at its end, the dial's figures inside the
 * arc, and on the face the shift lights, the speed in the game's units and
 * the gear on a lit tag with the gearbox's mode. The game decides every
 * figure, the lights and the shift cue; read only.
 */
export function RacingTelemetry(props: RacingTelemetryProps) {
  const slot = useDockedHudSlot();
  const max = () => props.rpmMax ?? 1;
  const at = (v: number) => (max() > 0 ? (v <= 0 ? 0 : v >= max() ? 1 : v / max()) : 0);
  const revFrac = () => (max() > 0 ? (props.rpm >= max() ? 0.75 : props.rpm <= 0 ? 0 : (0.75 * props.rpm) / max()) : 0);
  const angle = (v: number) => (at(v) * 270 - 135) * (Math.PI / 180);
  return (
    <View
      class={`@container/telemetry-body @Layout.content group/tel w-full max-w-xs text-fg ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("racing.telemetry.name")}
      data-shift={props.shift}
      data-redline={props.redline > 0 && props.rpm >= props.redline}
    >
      <View
        class={`relative w-full aspect-square max-w-full`}
        role="meter"
        label={t("racing.telemetry.rpm")}
        valueMin={0}
        valueMax={max()}
        valueNow={props.rpm}
        valueText={t("racing.telemetry.rpmValue", { rpm: props.rpm })}
      >
        {/* The dial (svg arcs in the svelte): the well ring, then the revs as a nine-ring wipe from the lower left clockwise over the top (the arc spans 270°, so the wipe is the rev share of 0.75), then the red zone as a second nine-ring over its own span. */}
        <View class="absolute inset-0 rounded-full bg-glass" />
        <View class="absolute inset-0 rounded-full border-dial border-rim" />
        <View class="absolute inset-0 nine-ring bg-fg" wipe={revFrac()} wipeStart={REV_START} />
        <Show when={props.redline > 0 && max() > 0 && props.redline < max()}>
          <View
            class="absolute inset-0 nine-ring bg-critical opacity-dim group-data-redline/tel:opacity-100"
            wipe={0.75 - 0.75 * at(props.redline)}
            wipeStart={REV_START + 1.5 * Math.PI * at(props.redline)}
          />
        </Show>
        <For each={props.scale ?? []} key={(s) => s.id}>
          {(s) => {
            const a = () => angle(s().value);
            const deg = () => at(s().value) * 270 - 135;
            const red = () => props.redline > 0 && s().value >= props.redline;
            return (
              <>
                <View
                  class={`absolute w-line-thick h-meter bg-fg data-red:bg-foe @max-reflow/telemetry-body:h-meter-thin`}
                  style={{ left: `${50 + Math.sin(a()) * 40.5}%`, top: `${50 - Math.cos(a()) * 40.5}%`, transform: `translate(-50%,-50%) rotate(${deg()}deg)` }}
                  data-red={red()}
                />
                <Text
                  class={`absolute text-xs leading-none font-bold tabular-nums whitespace-nowrap text-fg data-red:text-foe-ink`}
                  style={{ left: `${50 + Math.sin(a()) * 35}%`, top: `${50 - Math.cos(a()) * 35}%`, transform: "translate(-50%,-50%)" }}
                  data-red={red()}
                >
                  {s().label}
                </Text>
              </>
            );
          }}
        </For>
        <View
          class={`absolute inset-0 m-auto w-3/5 aspect-square flex-col items-center justify-center gap-y-0.75 p-1.5 rounded-full bg-glass shadow-overlay inset-shadow-lit @max-reflow/telemetry-body:gap-y-0.25 @max-reflow/telemetry-body:p-0.75`}
          role="group"
          label={t("racing.telemetry.speed", { speed: props.speed, units: props.units })}
        >
          <Show when={(props.lights ?? -1) >= 0}>
            <View
              class={`flex-row items-center gap-x-0.75 w-1/2 h-meter mb-0.5 @max-reflow/telemetry-body:h-meter-thin`}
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
                  return <View class={`@Layout.fill h-full rounded-capsule bg-track ${tone}`} data-lit={lit()} />;
                }}
              </For>
            </View>
          </Show>
          <Text class={`text-8xl leading-flat font-bold tabular-nums whitespace-nowrap text-fg @max-reflow/telemetry-body:text-5xl @max-reflow/telemetry-body:leading-none group-data-compact/tel:text-5xl`}>{formatNumber(props.speed)}</Text>
          <Text class={`max-w-full @Layout.text text-xs font-semibold tracking-label uppercase whitespace-nowrap overflow-hidden text-fg-muted @max-reflow/telemetry-body:tracking-normal @max-reflow/telemetry-body:leading-none`}>{props.units}</Text>
          <Show when={props.gear !== "" || props.mode !== "" || props.shift}>
            <View class={`flex-row flex-wrap items-center justify-center gap-x-2 max-w-full @Layout.text mt-1 @max-reflow/telemetry-body:mt-0.5 @max-reflow/telemetry-body:gap-x-1.25`}>
              <Show when={props.gear !== ""}>
                <Text
                  class={`@Layout.content py-0 px-2 text-base leading-tight font-bold tabular-nums whitespace-nowrap text-hud-accent-fg bg-hud-accent rounded-control @max-reflow/telemetry-body:text-caption`}
                  role="image"
                  label={t("racing.telemetry.gearValue", { gear: props.gear })}
                >
                  {props.gear}
                </Text>
              </Show>
              <Show when={props.shift} fallback={
                <Show when={props.mode !== ""}>
                  <Text class={`max-w-full @Layout.text text-xs font-semibold tracking-label uppercase whitespace-nowrap overflow-hidden text-fg-muted @max-reflow/telemetry-body:tracking-normal @max-reflow/telemetry-body:leading-none`}>{props.mode}</Text>
                </Show>
              }>
                <Text class={`max-w-full @Layout.text text-xs font-semibold tracking-label uppercase whitespace-nowrap overflow-hidden text-foe-ink @max-reflow/telemetry-body:tracking-normal @max-reflow/telemetry-body:leading-none`} role="status">{t("racing.telemetry.shift")}</Text>
              </Show>
            </View>
          </Show>
        </View>
      </View>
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
