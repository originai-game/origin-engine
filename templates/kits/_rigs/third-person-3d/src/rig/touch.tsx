import { TouchControls } from "@origingame/engine/ui/components";
import type { TouchAction } from "@origingame/engine/ui/components/hud/touch-controls.tsx";
import { shellConfig } from "../shell-config.ts";

export function RigTouchControls(props: { actions: readonly TouchAction[]; disabled?: boolean }) {
  return (
    <TouchControls
      id="kit-touch"
      move="kit.move"
      look="kit.look"
      lookPad={true}
      floatingStick={true}
      actions={props.actions}
      always={shellConfig.input === "touch"}
      disabled={props.disabled ?? false}
    />
  );
}
