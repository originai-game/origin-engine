import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, View, packClass } from "@origingame/engine/ui";

export interface HudPortraitProps {
  /** A head-and-shoulders texture (og.load.texture); 0 draws the person glyph. */
  portrait?: Texture | 0;
  /** Out of the fight: the art shows dimmed (on data-dimmed). */
  dimmed?: boolean;
  /** Extra classes for the root, to size it (NSH style). */
  class?: string;
}

/**
 * A character's face on the HUD: their portrait art, or a person glyph
 * when there is none, dimmed when they are out of the fight. A block a
 * plate is built from: the art (or the glyph) inset in a lit edge. Its
 * side is the HUD portrait size; a
 * plate sets it on the place it gives the portrait. Read only. The style's
 * octagon and its greying filter have no TSX surface: the edge is a
 * rounded one and the dimmed art shows dimmed.
 *
 * Also known as: avatar, character portrait, face icon, unit portrait, hero portrait, player picture.
 */
export function HudPortrait(props: HudPortraitProps) {
  return (
    <View class={`relative size-portrait max-w-full aspect-square ${packClass("HudPortrait", "frame")} ${props.class ?? ""}`} data-dimmed={props.dimmed}>
      <Show when={props.portrait} fallback={
        <View class={`absolute inset-xs ${packClass("HudPortrait", "ground")} flex-row items-center justify-center overflow-hidden`}>
          <Icon class={`size-1/2 ${packClass("HudPortrait", "icon")}`} name="person" />
        </View>
      }>
        <Image class={`absolute inset-xs ${packClass("HudPortrait", "image")}`} src={props.portrait ?? 0} />
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<HudPortraitProps>> = {
  default: {"portrait":0,"dimmed":false},
  dimmed: {"portrait":0,"dimmed":true},
};
