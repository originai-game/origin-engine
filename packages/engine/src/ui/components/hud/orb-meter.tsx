import { Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import "./orb-meter.en.strings.ts";

export interface OrbMeterProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The value, in max's units; the liquid stands to value / max, held to 0..1. */
  value: number;
  /** Its maximum. Default 1; 0 or less leaves the orb empty. */
  max?: number;
  /** Its liquid's colour: health (the default) or mana; any other value reads as health. */
  kind?: string;
  /** Show the value, as a grouped number, in the middle. Default false. */
  showValue?: boolean;
  /** A caption under it; empty is none. */
  label?: string;
  /** What a screen reader calls it; empty is the label, else Health or Mana by `kind`. */
  name?: string;
}

/**
 * A health or mana pool as a round orb that fills to `value` of `max`,
 * with the figure in the middle and an optional caption under it.
 * A glass vessel in a bezel, over the scene: a bezel with its light and
 * shade, a socket, a dark well in its liquid's hue with the liquid
 * standing to the value, a surface line, a gleam blob riding the surface
 * and the figure in the middle. The style's SVG waves, glare arcs and
 * ornament have no TSX surface: the liquid is a flat fill with a surface
 * line, the glare a white blob, the ornament dropped (the default pack
 * draws none).
 *
 * Also known as: health orb, mana orb, health globe, mana globe, life orb, resource orb.
 */
export function OrbMeter(props: OrbMeterProps) {
  const max = () => Math.max(props.max ?? 1, 0);
  const share = () => (max() <= 0 ? 0 : Math.min(Math.max(props.value, 0) / max(), 1));
  return (
    <View
      class={`group/orb flex-col items-center max-w-full gap-y-0.5 ${props.class ?? ""}`}
      role="meter"
      label={(props.name ?? "") !== "" ? props.name : (props.label ?? "") !== "" ? props.label : t((props.kind ?? "") === "mana" ? "component.orb-meter.mana" : "component.orb-meter.health")}
      valueMin={0}
      valueMax={max()}
      valueNow={Math.min(Math.max(props.value, 0), max())}
      data-mana={(props.kind ?? "") === "mana"}
    >
      <View class={`relative ${packClass("Orb", "box")}`}>
        <View class={`absolute inset-0 ${packClass("Orb", "rim")}`}>
          <View class={`absolute inset-0 ${packClass("OrbMeter", "sheen")}`} />
          <View class={`absolute inset-0 ${packClass("OrbMeter", "shade")}`} />
        </View>
        <View class={`absolute inset-xs ${packClass("OrbMeter", "well")}`} />
        <View class={`absolute ${packClass("Orb", "well")} ${(props.kind ?? "") === "mana" ? packClass("Orb", "well", "mana") : ""}`}>
          <View class={`absolute inset-x-0 bottom-0 ${packClass("Orb", "fill")} ${(props.kind ?? "") === "mana" ? packClass("Orb", "fill", "mana") : ""}`} style={{ height: `${share() * 100}%` }} />
          <View class={`absolute left-13/100 size-73/100 ${packClass("Orb", "glass")}`} style={{ top: `${Math.max(0, Math.min(1, 1.049 - share())) * 100}%` }} />
          <View class={`absolute inset-0 ${packClass("OrbMeter", "depth")}`} />
        </View>
        <View class={`absolute inset-sm ${packClass("OrbMeter", "rim")} pointer-events-none`}/>
        <Show when={props.showValue}>
          <View class="absolute inset-0 flex-row items-center justify-center">
            <Text class={`whitespace-nowrap ${packClass("Orb", "value")}`}>{formatNumber(props.value)}</Text>
          </View>
        </Show>
      </View>
      <Show when={props.label}>
        <Text class={`whitespace-nowrap ${packClass("Orb", "label")}`}>{props.label}</Text>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<OrbMeterProps>> = {
  default: {"value":340,"max":500,"kind":"health","showValue":true,"label":"Life","name":""},
  mana: {"value":220,"max":400,"kind":"mana","showValue":true,"label":"Arcana","name":""},
  empty: {"value":0,"max":500,"kind":"health","showValue":false,"label":"","name":""},
  full: {"value":500,"max":500,"kind":"health","showValue":true,"label":"Life","name":""},
};
