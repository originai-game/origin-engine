import { TouchControls } from "@origingame/engine/ui/components";
import type { TouchAction } from "@origingame/engine/ui/components/hud/touch-controls.tsx";
import { shellConfig } from "../shell-config.ts";

export interface RigTouchControlsProps {
  readonly actions: readonly TouchAction[];
  readonly disabled?: boolean;
  /** Mount the right-side look drag pad (default true in 3D; set false for fixed-camera 3D kits). */
  readonly aimStick?: boolean;
}

export function RigTouchControls(props: RigTouchControlsProps) {
  const showLook = props.aimStick ?? true;
  return (
    <TouchControls
      id="kit-touch"
      move="kit.move"
      look={showLook ? "kit.look" : ""}
      lookPad={showLook}
      actions={props.actions}
      always={shellConfig.input === "touch"}
      disabled={props.disabled ?? false}
    />
  );
}
