import { og } from "@origingame/engine";
import {
  Show,
  Text,
  TouchPrimitive,
  View,
  useRead,
  useViewport,
  type UiChild,
  usePart,
  Image,
} from "@origingame/engine/ui";
import { PAUSE_ACTION } from "../layout/screen-stack";
import { StateFrames } from "./plate";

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
  /** For a `kind="button"` on a one-axis action: what it gives while held, 1 (the default) or -1 for the other way. Two of them steer. */
  value?: number | undefined;
  /** Dead-zone ratio `0..0.95` before deflection registers (default `0.15`). */
  deadZone?: number | undefined;
  /** Centers a `stick` zone where the finger lands rather than at rest center. */
  floating?: boolean | undefined;
  /** Disables the touch zone and clears any active semantic input. */
  disabled?: boolean | undefined;
  /** Its diameter: `sm` 96 px, `md` 128 (the default), `lg` 160, with a knob of 40, 48 or 56. A size in `class` replaces the control's, one in the piece `knob` the knob's. */
  size?: VirtualJoystickSize | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label. A button without custom children also draws this text, defaulting to the action name. */
  label?: string | undefined;
  /** The skin's part it is drawn with (default `stick`, `touch-button` for a button): its class and frame are the ring, its piece `whole` the control, `knob` what the thumb drags and `label` a button's words. `ring` and `knob` may be pictures. The ring fills the control; one with a size of its own stands in its middle, where the knob, the icon and the words are. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the outer touch zone container. */
  class?: string | undefined;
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
  const look = usePart("stick", () => props.part ?? (props.kind === "button" ? "touch-button" : undefined));
  const kind = () => props.kind ?? "stick";
  const size = () => props.size ?? "md";

  return (
    <TouchPrimitive.Root
      id={props.id}
      label={props.label ?? props.action}
      kind={kind()}
      action={props.action}
      aim={props.aim}
      value={props.value}
      deadZone={props.deadZone}
      floating={props.floating}
      disabled={props.disabled}
      feedback={look().feedback}
      class={`group/part relative flex items-center justify-center rounded-full pointer-events-auto select-none ${kind() === "button" ? "active:scale-95 transition duration-100" : ""} ${look().piece("whole")} ${RING_SIZE[size()]} ${props.class ?? ""}`}
    >
      <View frame={look().frame} class={`absolute inset-0 m-auto pointer-events-none ${look().class}`}>
        <StateFrames look={look()} />
      </View>
      <Show when={look().image("ring")}>
        <Image hidden src={look().image("ring")!} class="absolute inset-0 size-full object-contain pointer-events-none" />
      </Show>
      <Show
        when={kind() !== "button"}
        fallback={
          <View class="relative flex items-center justify-center pointer-events-none">
            {props.children ?? <Text class={`text-center ${look().piece("label")}`}>{props.label ?? props.action}</Text>}
          </View>
        }
      >
        <View
          knob
          class={`relative flex items-center justify-center rounded-full pointer-events-none ${KNOB_SIZE[size()]} ${look().piece("knob")}`}
        >
          <Show when={look().image("knob")}>
            <Image hidden src={look().image("knob")!} class="absolute inset-0 size-full object-contain" />
          </Show>
          {props.children}
        </View>
      </Show>
    </TouchPrimitive.Root>
  );
}

function useCompactTouch() {
  const viewport = useViewport();
  return () => viewport().width < 600 || viewport().height < 480;
}

/** @internal A touch button's agent id; an axis's two say which way they go. */
export const touchId = (action: string, value?: number) => `touch-${action}${value === undefined ? "" : value < 0 ? "-less" : "-more"}`;

/** An input action held by a thumb. The play screen's stand in the `touch` of `Hud`. It is 80 px across, 56 on a phone (under 600 px wide or 480 high), unless `class` gives a size; its icon or word stands in its middle. Its `part` is the game's own, made with the rest of the skin: a `ring` picture or a class for its ground, an `active:` or `group-active/part:` look for the press, its icon or its word as children. */
export function TouchButton(props: Pick<VirtualJoystickProps, "action" | "label" | "children" | "class" | "aim" | "part" | "value">): UiChild {
  const small = useCompactTouch();
  return (
    <VirtualJoystick id={touchId(props.action, props.value)} kind="button" action={props.action} label={props.label} aim={props.aim} value={props.value} part={props.part}
      class={`${small() ? "size-14" : "size-20"} ${props.class ?? ""}`}>
      {props.children}
    </VirtualJoystick>
  );
}

export interface TouchPauseProps {
  /** Accessible name in the player's language. */
  label: string;
  /** The skin's part it is drawn with (default `touch-pause`): as a touch button's (a `ring` picture or a class for its ground, which fills it), with `bar` for each of its two bars. */
  part?: string | undefined;
  /** Position in the game's HUD, inline by default. */
  class?: string | undefined;
  /** Content shown instead on keyboard or gamepad, such as `KeyHints`. */
  fallback?: UiChild;
}

/**
 * Place once in the HUD of the screen named by `defineScreenStack`'s `pause.from`.
 * When touch is the last device used, the button drives `session.pause` like Escape or Start.
 * It is 56 px across unless `class` gives a size, with its two bars in its middle.
 * `<TouchPause class="absolute top-4 end-4" label={t("game.pause")} />`
 */
export function TouchPause(props: TouchPauseProps): UiChild {
  const look = usePart("touch-pause", () => props.part);
  const touch = useRead((world) => og.input.device(world) === "touch");
  return (
    <Show when={touch()} fallback={props.fallback}>
      <VirtualJoystick id="touch-pause" action={PAUSE_ACTION} kind="button" part={props.part ?? "touch-pause"} label={props.label} class={`size-14 ${props.class ?? ""}`}>
        <View class="flex-row gap-x-1.5 pointer-events-none">
          <View class={look().piece("bar")} />
          <View class={look().piece("bar")} />
        </View>
      </VirtualJoystick>
    </Show>
  );
}
