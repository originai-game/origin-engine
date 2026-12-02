// The UI gallery's icon sheet: the engine's game icon set (templates/styles/shared/icons/game.ts)
// at the sizes games draw it, on the theme's surface and on its dark stage. Not a component: the gallery
// copies it into its project with the set's names (./names.ts, written from game-names.ts).
import { Icon, Text, View, packClass } from "@origingame/engine/ui";
import { INK, TONED } from "./names";

export interface IconSheetProps {
  /** Which icons: the toned (hero) ones, the ink ones, or a few of both at every size. */
  set: "toned" | "ink" | "ramp";
  /** The sizes drawn, in px, each a band of the set on each of the plates. */
  sizes: number[];
  /** The plates each band is drawn on: the theme's surface, its dark stage. */
  plates: Array<"surface" | "stage">;
}

const SIZE: Record<number, string> = { 16: "size-icon-sm", 24: "size-icon-lg", 32: "size-icon-xl", 48: "size-icon-art", 64: "size-icon-display" };
const RAMP = ["coin", "gem", "energy", "attack", "home"];

function Band(props: { names: string[]; size: number; stage: boolean }) {
  return (
    <View class={`${props.stage ? "bg-stage text-stage-fg" : "bg-surface text-fg"} rounded-panel p-2 flex flex-row flex-wrap gap-2`}>
      {props.names.map((name) => <Icon class={SIZE[props.size] ?? "size-icon-xl"} name={name} />)}
    </View>
  );
}

export function IconSheet(props: IconSheetProps) {
  const names = props.set === "toned" ? TONED : props.set === "ink" ? INK : RAMP;
  return (
    <View class="flex flex-col gap-2">
      {props.sizes.map((size) => (
        <View class="flex flex-col gap-1">
          <Text class={`self-start text-xs text-fg rounded-control ${packClass("Plate", "frame", "tag")}`}>{`${props.set} · ${size} px`}</Text>
          {props.plates.map((plate) => <Band names={names} size={size} stage={plate === "stage"} />)}
        </View>
      ))}
    </View>
  );
}

export const fixtures: Record<string, IconSheetProps> = {
  toned48: { set: "toned", sizes: [48], plates: ["surface", "stage"] },
  toned32and24: { set: "toned", sizes: [32, 24], plates: ["surface", "stage"] },
  ramp: { set: "ramp", sizes: [16, 24, 32, 48, 64], plates: ["surface", "stage"] },
  ink32: { set: "ink", sizes: [32], plates: ["surface"] },
  ink32stage: { set: "ink", sizes: [32], plates: ["stage"] },
  ink24: { set: "ink", sizes: [24], plates: ["surface", "stage"] },
};
