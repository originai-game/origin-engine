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
  sm: "min-w-glyph h-glyph px-1 text-2xs leading-4.5",
  md: "min-w-glyph-lg h-glyph-lg px-1.25 text-sm leading-7",
  lg: "min-w-md h-md px-1.5 text-base leading-9",
};
const PAD = { sm: "w-glyph px-0", md: "w-glyph-lg px-0", lg: "w-md px-0" };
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
            class={`${CAP[size()]} ${packClass("InputGlyph", "key")} ${props.pad ? (widePad() ? "w-auto px-2 rounded-capsule" : `${PAD[size()]} rounded-capsule`) : ""} text-center font-bold whitespace-nowrap transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:bg-accent group-data-pressed/glyph:text-accent-fg group-data-pressed/glyph:shadow-glow group-data-disabled/glyph:grayscale group-data-disabled/glyph:brightness-75`}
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
