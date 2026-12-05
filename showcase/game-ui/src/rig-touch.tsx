import { og, type RigView } from "@origingame/engine";
import { TouchControls } from "@origingame/engine/ui/components";
import type { TouchAction } from "@origingame/engine/ui/components/hud/touch-controls.tsx";
import { shellConfig } from "./shell-config.ts";

export interface RigTouchControlsProps {
  /** The hero's view (src/kit-config.ts's kitView): which sticks it gets. */
  readonly view: RigView;
  readonly actions: readonly TouchAction[];
  readonly disabled?: boolean;
  /** The right-hand look stick: in 3D a drag pad that turns the camera (default on; off for a fixed camera), in top-down-2d and isometric-2.5d a floating aim stick (default off; on for twin-stick aim). side-2d has a d-pad and none. */
  readonly aimStick?: boolean;
}

/** The engine's TouchControls on og.rig's actions (`rig.move`, `rig.look`), laid out for the view. */
export function RigTouchControls(props: RigTouchControlsProps) {
  const always = shellConfig.input === "touch";
  const disabled = props.disabled ?? false;
  if (props.view === "side-2d") {
    return <TouchControls id="kit-touch" move="rig.move" pad={true} actions={props.actions} always={always} disabled={disabled} />;
  }
  if (og.rig.info(props.view).form === "3d") {
    const showLook = props.aimStick ?? true;
    return (
      <TouchControls
        id="kit-touch"
        move="rig.move"
        look={showLook ? "rig.look" : ""}
        lookPad={showLook}
        actions={props.actions}
        always={always}
        disabled={disabled}
      />
    );
  }
  return (
    <TouchControls
      id="kit-touch"
      move="rig.move"
      look={props.aimStick ? "rig.look" : ""}
      actions={props.actions}
      always={always}
      disabled={disabled}
    />
  );
}
