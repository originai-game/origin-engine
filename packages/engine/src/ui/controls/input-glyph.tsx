import { og } from "@origingame/engine";
import { Show, Text, View, useRead } from "@origingame/engine/ui";

export interface InputGlyphProps {
  /** Input action name whose active device glyph is rendered. */
  action?: string | undefined;
  /** Hide a redundant shortcut next to an already labelled touch target. Keep standalone prompts visible. */
  shortcut?: boolean | undefined;
  /** The cap's text without an `action`, and with one on a device the action has no binding on (the last-used device, as og.input.glyph reads it). */
  keyLabel?: string | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: "sm" | "md" | "lg" | undefined;
  /** Visual variant of the control. */
  variant?: "cap" | "badge" | undefined;
  /** Renders a circular gamepad button badge instead of a key cap. */
  pad?: boolean | undefined;
  /** Toggle button pressed state. */
  pressed?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes for the inner key cap or badge chip. */
  capClass?: string | undefined;
}

const CAP = {
  sm: "min-w-5 min-h-5 px-1.5 py-0.5 text-xs leading-none",
  md: "min-w-6 min-h-6 px-2 py-0.5 text-sm leading-none",
  lg: "min-w-8 min-h-8 px-2.5 py-1 text-base leading-none",
};
const BADGE = {
  sm: "min-w-4 min-h-4 px-1 py-0 text-xs leading-none",
  md: "min-w-5 min-h-5 px-1.5 py-0.5 text-xs leading-none",
  lg: "min-w-6 min-h-6 px-2 py-0.5 text-sm leading-none",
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
  const badge = () => props.variant === "badge";
  const widePad = () => props.pad === true && (props.keyLabel?.trim().length ?? 0) > 2;
  const chipClass = () =>
    `flex items-center justify-center font-mono font-semibold text-trim text-fg text-center whitespace-nowrap ${
      badge()
        ? `${BADGE[size()]} rounded bg-shade/55 border border-tint/15`
        : `${CAP[size()]} rounded bg-layer-2/90 border border-tint/20 surface-rim shadow-plate`
    } ${props.pad ? (widePad() ? "w-auto px-2 rounded-full" : `${PAD[size()]} rounded-full`) : ""} group-data-pressed/glyph:bg-accent/90 group-data-pressed/glyph:text-accent-fg ${props.capClass ?? ""}`;
  return (
    <Show when={!props.shortcut || !touch()}>
      <View
        class={`group/glyph flex-row items-center justify-center flex-none pointer-events-none disabled:opacity-40 ${props.class ?? ""}`}
        data-pressed={props.pressed === true}
        disabled={props.disabled === true}
        data-disabled={props.disabled === true}
        data-pad={props.pad === true}
        hidden
      >
        <Show when={props.action} fallback={<Text class={chipClass()}>{props.keyLabel ?? ""}</Text>}>
          <View class={chipClass()}>
            <Text class="leading-none text-current whitespace-nowrap" glyph={props.action} glyphFallback={props.keyLabel} />
          </View>
        </Show>
      </View>
    </Show>
  );
}
