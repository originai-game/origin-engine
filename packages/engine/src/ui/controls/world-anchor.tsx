import type { Entity } from "@origingame/engine";
import { View, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface WorldAnchorProps extends Omit<HostProps, "anchor" | "lift"> {
  /** World entity or `[x, y, z]` world-space point to project from. */
  target: Entity | readonly [number, number, number] | null | undefined;
  /** World-space offset added to `target` (e.g. `[0, 2.2, 0]` above a head). */
  offset?: readonly [number, number, number] | undefined;
  /** Keeps the world point `target` had when the node was first seen instead of following it: a damage number stays where the hit landed, and still shows when the hit killed its entity. */
  anchorPin?: boolean | undefined;
  /** `edge` keeps it on screen when its point is off screen or behind the camera, 24 px inside the edge toward the point (a waypoint marker), with `data-clamped` and `data-edge-*` set for styling. It also keeps off what the touch controls draw. */
  clamp?: "none" | "edge" | undefined;
  /** Turns it (or an arrow child of an edge-clamped anchor) toward the off-screen point: `true` for an icon drawn pointing up, or the icon's own angle in degrees. */
  edgeRotate?: boolean | number | undefined;
  /** Behind a drawn mesh: `fade` draws it at 0.35 opacity, `hide` hides it, `depth` and `depth-fade` clip or dim it per pixel against the scene's depth. */
  occlusion?: "none" | "fade" | "hide" | "depth" | "depth-fade" | undefined;
  /** Over another anchored element: `stack` tries above, then below within the safe area. `hide` hides it. Higher `priority`, then the nearer, keeps its place. */
  declutter?: "none" | "stack" | "hide" | undefined;
  /** Which of two decluttering anchors keeps its place: higher first (0). */
  priority?: number | undefined;
  /** The distance in world units at which it draws at its own size, growing nearer and shrinking farther (between `scaleMin` 0.5 and `scaleMax` 1.5); 0 keeps one size. */
  scaleAt?: number | undefined;
  /** Hidden farther than this along the view axis, in world units; 0 never hides it. */
  maxDistance?: number | undefined;
  /** Child UI elements rendered inside this control. */
  children?: UiChild;
}

/**
 * Draws its children over a point of the world: an entity or an `[x, y, z]`
 * position, in 3D or 2D, followed every frame. It takes every prop of a
 * `View` besides; the ones for a world anchor are listed here.
 * For clickable unit markers, put a `Pressable` inside a sized anchor with
 * `declutter="stack"`. The engine projects the hit target along with the art.
 *
 * It moves to the nearest free place beside a HUD piece marked
 * `data-anchor-obstacle` (`<Plate part="boss" data-anchor-obstacle>`), and is
 * hidden only where there is none. With `clamp="edge"` a phone's sticks and
 * buttons are kept clear of in the same way, unmarked.
 *
 * ```tsx
 * <WorldAnchor target={enemy} offset={[0, 2.2, 0]} occlusion="fade" declutter="stack">
 *   <Progress value={hp()} max={maxHp()} part="progress-danger" size="sm" class="w-24" />
 * </WorldAnchor>
 * ```
 *
 * Also known as: name tag, nameplate, clickable unit marker, squad selection, overlapping labels, world label, label over entity, name above unit, damage number, floating damage text, speech bubble, world marker, waypoint marker, objective marker, health bar over enemy, lock-on reticle, world space ui
 */
export function WorldAnchor(props: WorldAnchorProps): UiChild {
  return (
    <View
      {...(props as HostProps)}
      anchor={props.target}
      lift={props.offset}
      class={`group/anchor pointer-events-none ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  );
}
