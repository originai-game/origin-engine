import { Show, Text, View, packClass } from "@origingame/engine/ui";

export interface InputGlyphProps {
  /** The input action whose binding it shows (interact, jump): the pack's icon for it on the device used last. Wins over `keyLabel`. */
  action?: string | undefined;
  /** A fixed key cap's words (E, Space, LMB) when there is no action to look up; absent: an empty cap. */
  keyLabel?: string | undefined;
  /** `sm`, `md` (default) or `lg`. */
  size?: "sm" | "md" | "lg" | undefined;
  /** Visual presentation: `"cap"` (default tactile 3D keycap for prompts and hint bars) or `"badge"` (compact recessed corner tag for HUD slots and dialogue choices). */
  variant?: "cap" | "badge" | undefined;
  /** A gamepad face button: a round cap (a capsule when `keyLabel` is over 2 characters). Only a `keyLabel` cap; default false. */
  pad?: boolean | undefined;
  /** The key is held: the cap sinks and lights. Default false. */
  pressed?: boolean | undefined;
  /** The action cannot be taken now: the cap greys. Default false. */
  disabled?: boolean | undefined;
  /** Classes after its own (a margin, a placement). */
  class?: string | undefined;
}

const CAP = {
  sm: "min-w-glyph-lg min-h-glyph-lg px-2 py-0.5 text-xs leading-tight",
  md: "min-w-md min-h-md px-2.5 py-0.5 text-sm leading-tight",
  lg: "min-w-lg min-h-lg px-3 py-1 text-lg leading-tight",
};
const BADGE = {
  sm: "min-w-5 min-h-5 px-1.5 py-0 text-2xs leading-tight",
  md: "min-w-6 min-h-6 px-2 py-0.5 text-xs leading-tight",
  lg: "min-w-7 min-h-7 px-2.5 py-0.5 text-sm leading-tight",
};
const PAD = { sm: "min-w-glyph-lg aspect-square px-0", md: "min-w-md aspect-square px-0", lg: "min-w-lg aspect-square px-0" };
const GLYPH = { sm: "text-xl", md: "text-2xl", lg: "text-3xl" };

/**
 * Tells the player which key or button to press for an input action (or a fixed key such as E or Space), as that device's glyph or keycap.
 * One input binding as a keycap: a raised bevelled key with a deep lip
 * (`InputGlyph.key`), a round cap for a pad face button, or the pack's
 * glyph for an action on the device used last. A held key sinks and
 * lights; one that cannot be taken greys. Purely presentational; screen
 * readers skip it.
 *
 * Also known as: button prompt, key prompt, keycap, controller glyph, input icon, key binding icon, press e.
 */
export function InputGlyph(props: InputGlyphProps) {
  const size = () => props.size ?? "md";
  const badge = () => props.variant === "badge";
  const widePad = () => props.pad === true && (props.keyLabel?.trim().length ?? 0) > 2;
  return (
    <View
      class={`group/glyph flex-row items-center justify-center @Layout.content pointer-events-none ${props.class ?? ""}`}
      data-pressed={props.pressed === true}
      disabled={props.disabled === true}
      data-disabled={props.disabled === true}
      data-pad={props.pad === true}
      hidden
    >
      <Show
        when={props.action}
        fallback={
          <Text
            class={`flex items-center justify-center ${badge() ? BADGE[size()] : CAP[size()]} ${packClass("InputGlyph", "key", badge() ? "badge" : undefined)} ${props.pad ? (widePad() ? "w-auto px-2.5 rounded-capsule" : `${PAD[size()]} rounded-capsule`) : ""} text-center whitespace-nowrap`}
          >
            {props.keyLabel ?? ""}
          </Text>
        }
      >
        <Text
          class={`${GLYPH[size()]} leading-none ${packClass("InputGlyph", "glyph")}`}
          glyph={props.action}
        />
      </Show>
    </View>
  );
}

export const ground = "hud";

export const fixtures: Record<string, Partial<InputGlyphProps>> = {
  action: { action: "interact", size: "lg" },
  key: { keyLabel: "E" },
  wide: { keyLabel: "Space", size: "lg" },
  pad: { keyLabel: "A", pad: true },
  padWide: { keyLabel: "Start", pad: true },
  pressed: { keyLabel: "F", pressed: true },
  disabled: { keyLabel: "Q", disabled: true },
  badge: { keyLabel: "Q", variant: "badge", size: "sm" },
};
