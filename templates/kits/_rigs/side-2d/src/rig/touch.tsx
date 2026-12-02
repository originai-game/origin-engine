import { TouchControls } from "@origingame/engine/ui/components";
import type { TouchAction } from "@origingame/engine/ui/components/hud/touch-controls.tsx";
import { shellConfig } from "../shell-config.ts";

export interface RigTouchControlsProps {
  readonly actions: readonly TouchAction[];
  readonly disabled?: boolean;
  /** Accepted for cross-rig prop parity; side-2d uses a D-pad without a right stick. */
  readonly aimStick?: boolean;
}

export function RigTouchControls(props: RigTouchControlsProps) {
  return (
    <TouchControls
      id="kit-touch"
      move="kit.move"
      pad={true}
      actions={props.actions}
      always={shellConfig.input === "touch"}
      disabled={props.disabled ?? false}
    />
  );
}
