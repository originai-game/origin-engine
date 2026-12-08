import type { Entity } from "@origingame/engine";
import { View, type HostProps, type UiChild } from "@origingame/engine/ui";

export interface WorldAnchorProps extends Omit<HostProps, "anchor" | "lift"> {
  /** World entity or `[x, y, z]` world-space point to project from. */
  target: Entity | readonly [number, number, number] | null | undefined;
  /** World-space offset added to `target` (e.g. `[0, 2.2, 0]` above a head). */
  offset?: readonly [number, number, number] | undefined;
  /** Child UI elements rendered inside this control. */
  children?: UiChild;
}

/**
 * Projects its children from a 3D/2D world entity or coordinate onto the UI
 * surface, with optional depth occlusion (`occlude`), edge clamping (`clamp`),
 * distance scaling (`scaleAt`), and decluttering (`declutter`).
 */
export function WorldAnchor(props: WorldAnchorProps): UiChild {
  const { target, offset, class: cls, children, ...rest } = props;
  return (
    <View
      {...rest}
      anchor={target}
      lift={offset}
      class={`pointer-events-none ${cls ?? ""}`}
    >
      {children}
    </View>
  );
}
