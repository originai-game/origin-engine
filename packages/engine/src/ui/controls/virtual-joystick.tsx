import { og } from "@origingame/engine";
import {
  Show,
  Text,
  TouchPrimitive,
  View,
  useRead,
  type UiChild,
} from "@origingame/engine/ui";
import { PAUSE_ACTION } from "../layout/screen-stack";

/** Native touch input mode for `VirtualJoystick`. */
export type VirtualJoystickKind = "stick" | "pad" | "button";

/** Preset diameter size for `VirtualJoystick`. */
export type VirtualJoystickSize = "sm" | "md" | "lg";

const RING_SIZE: Record<VirtualJoystickSize, string> = {
  sm: "size-24",
  md: "size-32",
  lg: "size-40",
};

const KNOB_SIZE: Record<VirtualJoystickSize, string> = {
  sm: "size-10",
  md: "size-12",
  lg: "size-14",
};

/** Props accepted by `VirtualJoystick`. */
export interface VirtualJoystickProps {
  /** Input action name driven by this touch control (e.g. `"move"`). */
  action: string;
  /** Native touch zone mode (`"stick"`, `"pad"`, or `"button"`; default `"stick"`). */
  kind?: VirtualJoystickKind | undefined;
  /** Optional two-axis aim action driven when dragging from `kind="button"`. */
  aim?: string | undefined;
  /** Dead-zone ratio `0..0.95` before deflection registers (default `0.15`). */
  deadZone?: number | undefined;
  /** Centers a `stick` zone where the finger lands rather than at rest center. */
  floating?: boolean | undefined;
  /** Disables the touch zone and clears any active semantic input. */
  disabled?: boolean | undefined;
  /** Preset diameter token (`"sm"`, `"md"`, `"lg"`). Overridable via `class`. */
  size?: VirtualJoystickSize | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label. A button without custom children also draws this text, defaulting to the action name. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the outer touch zone container. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to the visual outer ring. */
  ringClass?: string | undefined;
  /** Additional Tailwind classes applied to the native finger-tracked `knob` element. */
  knobClass?: string | undefined;
  /** Optional custom content rendered inside the knob or button surface. */
  children?: any;
}

/**
 * Native touch joystick, directional pad, or aimed action button backed by `TouchPrimitive` and hardware-tracked `knob`.
 * `<VirtualJoystick kind="button" action="use" label={t("hint.use")} />` drives the same action as the keyboard. Pass an icon as children to replace the caption.
 *
 * Also known as: touch joystick, touch controls, mobile stick, thumbstick, touch button, d-pad
 */
export function VirtualJoystick(props: VirtualJoystickProps): UiChild {
  const kind = () => props.kind ?? "stick";
  const size = () => props.size ?? "md";

  return (
    <TouchPrimitive.Root
      id={props.id}
      label={props.label ?? props.action}
      kind={kind()}
      action={props.action}
      aim={props.aim}
      deadZone={props.deadZone}
      floating={props.floating}
      disabled={props.disabled}
      class={`relative flex items-center justify-center rounded-full pointer-events-auto select-none disabled:opacity-35 ${RING_SIZE[size()]} ${props.class ?? ""}`}
    >
      <View
        class={`absolute inset-0 rounded-full bg-layer-1/55 border border-tint/20 surface-rim shadow-sunk pointer-events-none ${props.ringClass ?? ""}`}
      />
      <Show
        when={kind() !== "button"}
        fallback={
          <View class={`relative flex items-center justify-center pointer-events-none ${props.knobClass ?? ""}`}>
            {props.children ?? <Text class="text-sm font-bold text-fg-strong text-center text-shadow-md">{props.label ?? props.action}</Text>}
          </View>
        }
      >
        <View
          knob
          class={`relative flex items-center justify-center rounded-full bg-accent/85 border border-tint/70 surface-rim shadow-raise pointer-events-none ${KNOB_SIZE[size()]} ${props.knobClass ?? ""}`}
        >
          {props.children}
        </View>
      </Show>
    </TouchPrimitive.Root>
  );
}

export interface TouchPauseProps {
  /** Accessible name in the player's language. */
  label: string;
  /** Position in the game's HUD, inline by default. */
  class?: string | undefined;
  /** Content shown instead on keyboard or gamepad, such as `KeyHints`. */
  fallback?: UiChild;
}

/**
 * Place once in the HUD of the screen named by `defineScreenStack`'s `pause.from`.
 * When touch is the last device used, the button drives `session.pause` like Escape or Start.
 * `<TouchPause class="absolute top-4 end-4" label={t("game.pause")} />`
 */
export function TouchPause(props: TouchPauseProps): UiChild {
  const touch = useRead((world) => og.input.device(world) === "touch");
  return (
    <Show when={touch()} fallback={props.fallback}>
      <VirtualJoystick id="touch-pause" action={PAUSE_ACTION} kind="button" label={props.label} class={`size-14 ${props.class ?? ""}`}>
        <View class="flex-row gap-x-1.5 pointer-events-none">
          <View class="w-1.5 h-5 rounded-sm bg-fg-strong" />
          <View class="w-1.5 h-5 rounded-sm bg-fg-strong" />
        </View>
      </VirtualJoystick>
    </Show>
  );
}
