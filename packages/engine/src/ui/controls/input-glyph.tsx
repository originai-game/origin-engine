import { Show, Text, View, packClass } from "@origingame/engine/ui";

export interface InputGlyphProps {
  /** The input action whose binding it shows (interact, jump): the pack's icon for it on the device used last. Wins over `keyLabel`. */
  action?: string | undefined;
  /** A fixed key cap's words (E, Space, LMB) when there is no action to look up. */
  keyLabel?: string | undefined;
  /** `sm`, `md` (default) or `lg`. */
  size?: "sm" | "md" | "lg" | undefined;
  /** A gamepad face button: a round cap. */
  pad?: boolean | undefined;
  /** The key is held: the cap sinks and lights. */
  pressed?: boolean | undefined;
  /** The action cannot be taken now: the cap greys. */
  disabled?: boolean | undefined;
  /** Classes after its own (a margin, a placement). */
  class?: string | undefined;
}

const CAP = {
  sm: "min-w-glyph min-h-glyph px-1.5 py-0.5 text-2xs leading-tight",
  md: "min-w-glyph-lg min-h-glyph-lg px-2 py-0.5 text-xs leading-tight",
  lg: "min-w-md min-h-md px-2.5 py-1 text-sm leading-tight",
};
const PAD = { sm: "min-w-glyph aspect-square px-0", md: "min-w-glyph-lg aspect-square px-0", lg: "min-w-md aspect-square px-0" };
const GLYPH = { sm: "text-base", md: "text-xl", lg: "text-2xl" };

/**
 * One input binding drawn consistently via `InputGlyph.key` so every theme
 * (Fantasy, Pixel, Cartoon, Neon, Anime, Candy, Default) styles keycaps
 * cohesively. Purely presentational: it takes no presses.
 */
export function InputGlyph(props: InputGlyphProps) {
  const size = () => props.size ?? "md";
  const widePad = () => props.pad === true && (props.keyLabel?.trim().length ?? 0) > 2;
  return (
    <View
      class={`group/glyph flex-row items-center justify-center @Layout.content pointer-events-none ${props.class ?? ""}`}
      data-pressed={props.pressed === true}
      data-disabled={props.disabled === true}
      data-pad={props.pad === true}
      hidden
    >
      <Show
        when={props.action}
        fallback={
          <Text
            class={`flex items-center justify-center ${CAP[size()]} ${packClass("InputGlyph", "key")} ${props.pad ? (widePad() ? "w-auto px-2.5 rounded-capsule" : `${PAD[size()]} rounded-capsule`) : ""} text-center font-bold whitespace-nowrap transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:bg-none group-data-pressed/glyph:bg-accent group-data-pressed/glyph:text-accent-fg group-data-pressed/glyph:shadow-glow group-data-disabled/glyph:grayscale group-data-disabled/glyph:brightness-75`}
          >
            {props.keyLabel ?? ""}
          </Text>
        }
      >
        <Text
          class={`${GLYPH[size()]} leading-none text-fg transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:text-accent-ink group-data-disabled/glyph:grayscale group-data-disabled/glyph:brightness-75`}
          glyph={props.action}
        />
      </Show>
    </View>
  );
}

export const ground = "hud";

export const fixtures: Record<string, Partial<InputGlyphProps>> = {
  action: { action: "interact" },
  key: { keyLabel: "E" },
  wide: { keyLabel: "Space", size: "lg" },
  pad: { keyLabel: "A", pad: true },
  padWide: { keyLabel: "Start", pad: true },
  pressed: { keyLabel: "F", pressed: true },
  disabled: { keyLabel: "Q", disabled: true },
};
