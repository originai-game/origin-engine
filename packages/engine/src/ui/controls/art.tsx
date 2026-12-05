import type { Texture } from "@origingame/engine";
import { Image } from "@origingame/engine/ui";

export interface ArtProps {
  /** The slot's kind of generated art (keyArt, logo, levelThumb, bust …); the art tools fill slots by kind. */
  kind: string;
  /** The loaded texture; 0 is none yet. */
  src: Texture | 0;
  /** Classes after its own (`object-cover`): its size and placement. */
  class?: string | undefined;
  /** What a screen reader says for the picture; none when absent. */
  label?: string | undefined;
}

/**
 * Shows the player a piece of the game's generated art (key art, a logo, a level thumbnail), given its slot's kind and the loaded texture.
 * An image that covers its box, cropped about its centre.
 *
 * Also known as: image, picture, key art, splash art, thumbnail, illustration, cover art.
 */
export function Art(props: ArtProps) {
  return <Image src={props.src} label={props.label} data-art={props.kind} class={`object-cover ${props.class ?? ""}`} />;
}
