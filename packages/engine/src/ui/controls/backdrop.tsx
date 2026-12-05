import type { Texture } from "@origingame/engine";
import { Particles, Show, View, packClass } from "@origingame/engine/ui";
import { Art } from "./art";

export interface BackdropProps {
  /** What it stands on. A texture: the key art (og.load.texture, or the project's art slot). 0: the pack's own ground (Screen.backdrop), lit, breathing and with the pack's ambience drifting over it. "scene": the running scene itself, graded for the words in front (Screen.scene), as a console game's menu stands over its world. */
  art: Texture | 0 | "scene";
  /** The shade over it, for the words in front: `side` down the leading third (a main menu), `foot` along the foot (loading), `full` over all of it (pause, game over), `none` (the default). */
  veil?: "none" | "side" | "foot" | "full" | undefined;
  /** It stands over the running game, not a picture of its own: with `art` 0, only the veil is drawn (no ground, no vignette) and the game shows through it. Default false. */
  over?: boolean | undefined;
  /** Classes after its own. */
  class?: string | undefined;
}

/**
 * The full-screen background behind a menu, loading or pause screen: the running scene, the game's key art or the pack's own ground, shaded for the words in front.
 * What a full-screen built-in stands on: the running scene under the
 * pack's grade, the key art cropped to the screen and slowly moving, or,
 * with neither, the pack's designed ground (Screen.backdrop with its glow,
 * its ambience and its vignette), never a flat colour or a still one; then
 * the veil its words need. Over the running game (a pause menu) it draws
 * the veil alone.
 *
 * Also known as: background, menu background, title background, screen backdrop, wallpaper, overlay, dim.
 */
export function Backdrop(props: BackdropProps) {
  const veil = () => props.veil ?? "none";
  const scene = () => props.art === "scene";
  return (
    <View class={`@container/backdrop absolute inset-0 pointer-events-none overflow-hidden ${props.class ?? ""}`}>
      <Show when={props.art === 0 && !props.over}>
        <View class={`absolute inset-0 ${packClass("Screen", "backdrop")}`} />
        <View class={`absolute inset-0 ${packClass("Screen", "texture")}`} />
        <View class={`absolute inset-0 ${packClass("Screen", "glow")}`} />
        <Particles class={`absolute inset-0 ${packClass("Screen", "ambience")}`} seed={7} />
      </Show>
      <Show when={scene()}>
        <View class={`absolute inset-0 ${packClass("Screen", "scene")}`} />
      </Show>
      <Show when={props.art !== 0 && !scene()}>
        <Art class={`absolute inset-0 size-full object-cover ${packClass("Screen", "art")}`} kind="keyArt" src={props.art as Texture} />
      </Show>
      <Show when={!props.over || props.art !== 0}>
        <View class={`absolute inset-0 ${packClass("Screen", "vignette")}`} />
      </Show>
      <Show when={veil() === "side"}>
        <View class={`absolute inset-y-0 start-0 w-3/4 @max-reflow/backdrop:w-full portrait:w-full ${packClass("Screen", "veil", "side")}`} />
      </Show>
      <Show when={veil() === "foot"}>
        <View class={`absolute inset-x-0 bottom-0 h-3/5 @max-reflow/backdrop:h-3/4 ${packClass("Screen", "veil", "foot")}`} />
      </Show>
      <Show when={veil() === "full"}>
        <View class={`absolute inset-0 ${packClass("Screen", "veil", "full")}`} />
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<BackdropProps>> = {
  default: { art: 0, veil: "none" },
  side: { art: 0, veil: "side" },
  scene: { art: "scene", veil: "side" },
};
