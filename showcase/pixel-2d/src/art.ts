// The look's art contract as the game reads it (og.ArtPixels, og.ArtCamera,
// og.ArtLine, og.ArtPalette): every size in texels, the view's
// height, the camera's projection, a drawn line's width and the grain of
// the rubble come from the records content/look.ts sets, never from numbers
// of the game's own.
import { og, type World } from "@origingame/engine";
import { must as read } from "./state.ts";

/** Texels a metre: one logical pixel of every sprite covers 1 / texels metres. */
export function texels(world: World): number {
  return read(world.resource(og.ArtPixels)).unit;
}

/** The view's height in metres: the look's logical rows at its texels a metre. */
export function viewHeight(world: World): number {
  const px = read(world.resource(og.ArtPixels));
  return px.logicalHeight / px.unit;
}

/** Whether the look's camera is orthographic. */
export function orthographic(world: World): boolean {
  return read(world.resource(og.ArtCamera)).projection === "orthographic";
}

/** The look's line width in metres (one logical pixel at width 1), for what the game draws as a line (vines). */
export function lineWidth(world: World): number {
  return Math.max(1, read(world.resource(og.ArtLine)).width) / texels(world);
}

/** How much a ground cell's brightness may vary: one shade of the look's hue ramp. */
export function grain(world: World): number {
  const steps = read(world.resource(og.ArtPalette)).rampSteps;
  return steps > 0 ? 1 / steps : 0.2;
}
