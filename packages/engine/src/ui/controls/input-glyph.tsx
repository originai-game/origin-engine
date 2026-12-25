import { og } from "@origingame/engine";
import { Show, Text, View, usePart, useRead } from "@origingame/engine/ui";

export interface InputGlyphProps {
  /** Input action name whose active device glyph is rendered. */
  action?: string | undefined;
  /** Hide a redundant shortcut next to an already labelled touch target. Keep standalone prompts visible. */
  shortcut?: boolean | undefined;
  /** The cap's text without an `action`, and with one on a device the action has no binding on (the last-used device, as og.input.glyph reads it). */
  keyLabel?: string | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: "sm" | "md" | "lg" | undefined;
  /** The skin's part it is drawn with: `key` (the default), or `key-badge`, a flat one for a crowded row. Its class and frame are the cap, its piece `label` the glyph or letter on it. */
  part?: string | undefined;
  /** Renders a circular gamepad button badge instead of a key cap. */
  pad?: boolean | undefined;
  /** Toggle button pressed state. */
  pressed?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

const CAP = {
  sm: "min-w-5 min-h-5 px-1.5 py-0.5 text-xs",
  md: "min-w-6 min-h-6 px-2 py-0.5 text-sm",
  lg: "min-w-8 min-h-8 px-2.5 py-1 text-base",
};
const PAD = { sm: "min-w-5 aspect-square px-0", md: "min-w-6 aspect-square px-0", lg: "min-w-8 aspect-square px-0" };

/**
 * Renders the active input device glyph for an action or a styled key cap fallback.
 *
 * Also known as: key hint, key cap, button prompt, button icon, controller glyph, input hint, key icon
 */
export function InputGlyph(props: InputGlyphProps) {
  const touch = useRead((world) => og.input.device(world) === "touch");
  const size = () => props.size ?? "md";
  const look = usePart("key", () => props.part);
  const wide = () => (props.keyLabel?.trim().length ?? 0) > 2;
  const ink = () => `leading-none text-trim text-center whitespace-nowrap ${look().piece("label")}`;
  return (
    <Show when={!props.shortcut || !touch()}>
      <View
        hidden
        frame={look().frame}
        feedback={look().feedback}
        data-pressed={props.pressed === true}
        disabled={props.disabled === true}
        data-disabled={props.disabled === true}
        data-pad={props.pad === true}
        class={`group/part flex-row items-center justify-center flex-none pointer-events-none disabled:opacity-40 ${CAP[size()]} ${props.pad && !wide() ? PAD[size()] : ""} ${look().class} ${props.class ?? ""}`}
      >
        <Show when={props.action} fallback={<Text class={ink()}>{props.keyLabel ?? ""}</Text>}>
          <Text class={ink()} glyph={props.action} glyphFallback={props.keyLabel} />
        </Show>
      </View>
    </Show>
  );
}
