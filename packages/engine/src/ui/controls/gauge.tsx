import { Image, Show, Text, View, formatNumber, usePart, type UiChild } from "@origingame/engine/ui";

/** Props accepted by `Gauge`. */
export interface GaugeProps {
  /** What the dial reads now (a speed, revs, a pressure). */
  value: number;
  /** The value at the arc's end. */
  max: number;
  /** The unit under the figure (`km/h`). */
  unit?: string | undefined;
  /** From this value on the arc reads in the danger colour (a rev limit); the stretch past it is marked on the dial. */
  redline?: number | undefined;
  /** The arc's sweep in degrees, open at the bottom (default `270`). */
  sweep?: number | undefined;
  /** The arc's thickness in CSS pixels (default `6`). */
  thickness?: number | undefined;
  /** A small second figure in the dial's opening (a gear, a fuel count). */
  detail?: string | undefined;
  /** What the second figure is, under it (`t("hud.gear")`). */
  detailLabel?: string | undefined;
  /** Its name for screen readers and probes (`t("hud.speed")`). */
  label?: string | undefined;
  /** Spoken reading when a custom centre displays something other than the arc's value. */
  valueText?: string | undefined;
  /** Writes the figure, in place of the rounded value in the locale's digits. */
  format?: ((value: number) => string) | undefined;
  /** Draws the dark disc behind the dial that keeps it readable over a bright scene (default `true`). */
  plate?: boolean | undefined;
  /** The skin's part it is drawn with (default `gauge`): its class and frame are behind the dial; its pieces are `face`, `track`, `redline`, `fill`, `over` (the fill past the red line), `value`, `unit`, `detail`, `detail-label` and `needle` (a picture as large as the dial, its pointer straight up and its pivot in the middle: it turns to the value). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the dial (its diameter is `size-36`). */
  class?: string | undefined;
  /** In place of the figure and the unit: the dial's own centre. */
  children?: UiChild;
}

/**
 * A dial: an arc that fills with a value, the figure and its unit in the
 * middle, and a second small figure in the arc's opening. It is a car's
 * speedometer or rev counter, a boost or heat gauge, an altimeter. The arc
 * is drawn on the GPU (`wipe`), so it turns with the value every frame at
 * no layout cost.
 *
 * ```tsx
 * <Gauge class="absolute bottom-hud-6 end-hud-6" value={kmh()} max={260} unit="km/h"
 *   detail={gear()} detailLabel={t("hud.gear")} label={t("hud.speed")} />
 * ```
 *
 * Also known as: gauge, dial, speedometer, speedo, tachometer, rev counter, radial meter, arc meter, boost gauge
 */
export function Gauge(props: GaugeProps): UiChild {
  const look = usePart("gauge", () => props.part);
  const max = () => (Number.isFinite(props.max) && props.max > 0 ? props.max : 1);
  const share = () => (Number.isFinite(props.value) ? Math.min(1, Math.max(0, props.value / max())) : 0);
  const sweep = () => Math.min(360, Math.max(30, props.sweep ?? 270));
  const turn = () => sweep() / 360;
  // The clock angle the arc starts at: 12 o'clock is 0 and it runs clockwise, so the opening sits at the bottom.
  const start = () => ((180 + (360 - sweep()) / 2) * Math.PI) / 180;
  const pointer = () => ((share() - 0.5) * sweep() * Math.PI) / 180;
  const thickness = () => (Number.isFinite(props.thickness) && (props.thickness ?? 0) > 0 ? props.thickness! : 6);
  const limit = () => (props.redline === undefined ? 1 : Math.min(1, Math.max(0, props.redline / max())));
  const over = () => props.redline !== undefined && share() >= limit();
  const figure = () => (props.format ? props.format(props.value) : formatNumber(Math.round(Number.isFinite(props.value) ? props.value : 0)));
  const ring = "absolute inset-0 rounded-full pointer-events-none";
  // Read once, so the centre's nodes are made once.
  const centre = props.children;
  const own = centre !== undefined && centre !== null && centre !== false;
  return (
    <View
      role="meter"
      frame={look().frame}
      feedback={look().feedback}
      label={props.label}
      valueText={props.valueText ?? `${figure()}${props.unit ? ` ${props.unit}` : ""}`}
      valueMin={0}
      valueMax={max()}
      valueNow={share() * max()}
      class={`relative flex-none flex items-center justify-center size-36 pointer-events-none ${look().class} ${props.class ?? ""}`}
    >
      <Show when={props.plate !== false}>
        <View class={`absolute inset-0 ${look().piece("face")}`} />
      </Show>
      <View wipe={turn()} wipeStart={start()} wipeRound class={`${ring} ${look().piece("track")}`} style={{ borderWidth: `${thickness()}px` }} />
      <Show when={props.redline !== undefined && limit() < 1}>
        <View
          wipe={(1 - limit()) * turn()}
          wipeStart={start() + limit() * turn() * 2 * Math.PI}
          wipeRound
          class={`${ring} ${look().piece("redline")}`}
          style={{ borderWidth: `${thickness()}px` }}
        />
      </Show>
      <Show when={share() > 0}>
        <View
          wipe={share() * turn()}
          wipeStart={start()}
          wipeRound
          class={`${ring} ${look().piece(over() ? "over" : "fill")}`}
          style={{ borderWidth: `${thickness()}px` }}
        />
      </Show>
      <Show when={!own} fallback={<View class="relative flex items-center justify-center">{centre}</View>}>
        <View class="relative flex-col items-center gap-y-1.5">
          <Text class={`text-trim ${look().piece("value")}`}>{figure()}</Text>
          <Show when={props.unit}>
            <Text class={`text-trim ${look().piece("unit")}`}>{props.unit}</Text>
          </Show>
        </View>
      </Show>
      <Show when={props.detail !== undefined && props.detail !== ""}>
        <View class="absolute bottom-0 inset-x-0 flex-col items-center gap-y-1">
          <Text class={`text-trim ${look().piece("detail")}`}>{props.detail}</Text>
          <Show when={props.detailLabel}>
            <Text class={`text-trim ${look().piece("detail-label")}`}>{props.detailLabel}</Text>
          </Show>
        </View>
      </Show>
      <Show when={look().image("needle")}>
        <View class="absolute inset-0 pointer-events-none" rotateRad={pointer()}>
          <Image hidden src={look().image("needle")!} class={`size-full object-contain ${look().piece("needle")}`} />
        </View>
      </Show>
    </View>
  );
}
