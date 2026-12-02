import { TouchControls } from "@origingame/engine/ui/components";
import type { TouchAction } from "@origingame/engine/ui/components/hud/touch-controls.tsx";
import { shellConfig } from "../shell-config.ts";

export interface RigTouchControlsProps {
  readonly actions: readonly TouchAction[];
  readonly disabled?: boolean;
  /** Mount the right-side floating aim stick (opt-in for twin-stick kits like shooter; default false). */
  readonly aimStick?: boolean;
}

export function RigTouchControls(props: RigTouchControlsProps) {
  return (
    <TouchControls
      id="kit-touch"
      move="kit.move"
      look={props.aimStick ? "kit.look" : ""}
      actions={props.actions}
      always={shellConfig.input === "touch"}
      disabled={props.disabled ?? false}
    />
  );
}
