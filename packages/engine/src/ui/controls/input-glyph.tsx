import { Show, Text, View } from "@origingame/engine/ui";

export interface InputGlyphProps {
  /** Input action name whose active device glyph is rendered. */
  action?: string | undefined;
  /** Fallback literal key cap text when no input action is bound. */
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
}

const CAP = {
  sm: "min-w-5 min-h-5 px-1.5 py-0.5 text-2xs leading-none",
  md: "min-w-6 min-h-6 px-2 py-0.5 text-xs leading-none",
  lg: "min-w-8 min-h-8 px-2.5 py-1 text-sm leading-none",
};
const BADGE = {
  sm: "min-w-4 min-h-4 px-1 py-0 text-2xs leading-none",
  md: "min-w-5 min-h-5 px-1.5 py-0.5 text-xs leading-none",
  lg: "min-w-6 min-h-6 px-2 py-0.5 text-xs leading-none",
};
const PAD = { sm: "min-w-5 aspect-square px-0", md: "min-w-6 aspect-square px-0", lg: "min-w-8 aspect-square px-0" };
const GLYPH = { sm: "text-sm", md: "text-base", lg: "text-lg" };
const GLYPH_WRAP = {
  cap: "rounded bg-black/45 px-0.5 py-0.5 shadow-plate",
  badge: "rounded bg-black/30 px-0.5 py-0",
};

/** Renders the active input device glyph for an action or a styled key cap fallback. */
export function InputGlyph(props: InputGlyphProps) {
  const size = () => props.size ?? "md";
  const badge = () => props.variant === "badge";
  const widePad = () => props.pad === true && (props.keyLabel?.trim().length ?? 0) > 2;
  return (
    <View
      class={`group/glyph flex-row items-center justify-center flex-none pointer-events-none disabled:opacity-40 ${props.class ?? ""}`}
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
            class={`flex items-center justify-center font-mono font-semibold text-trim text-zinc-100 text-center whitespace-nowrap ${badge() ? `${BADGE[size()]} rounded bg-black/55 border border-white/15` : `${CAP[size()]} rounded bg-zinc-900/90 border border-white/25 shadow-plate surface-rim`} ${props.pad ? (widePad() ? "w-auto px-2 rounded-full" : `${PAD[size()]} rounded-full`) : ""} group-data-pressed/glyph:bg-white/90 group-data-pressed/glyph:text-zinc-950`}
          >
            {props.keyLabel ?? ""}
          </Text>
        }
      >
        <View
          class={`flex items-center justify-center ${badge() ? GLYPH_WRAP.badge : GLYPH_WRAP.cap} ${props.pad ? "rounded-full" : ""} group-data-pressed/glyph:bg-white/25`}
        >
          <Text
            class={`${GLYPH[size()]} leading-none text-zinc-100 group-data-pressed/glyph:text-white`}
            glyph={props.action}
          />
        </View>
      </Show>
    </View>
  );
}
