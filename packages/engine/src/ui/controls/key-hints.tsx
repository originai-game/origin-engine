import { For, Show, Text, View, usePart, useRead } from "@origingame/engine/ui";
import { InputGlyph, hasKey } from "./input-glyph";

/** One hint of a `KeyHints` row: an input and what it does. */
export interface KeyHint {
  /** The input action whose glyph shows, for the device last used (og.input.glyph). */
  action?: string | undefined;
  /** The cap's text without an `action`, and with one on a device the action has no binding on. */
  keyLabel?: string | undefined;
  /** What the input does, in the player's language (`t("hint.jump")`). */
  label: string;
}

export interface KeyHintsProps {
  /** The hints, in reading order. */
  hints: readonly KeyHint[];
  /** `row` (the default) lays them side by side, wrapping; `column` stacks them. */
  direction?: "row" | "column" | undefined;
  /** The caps' size token (`sm`, the default, or `md`). */
  size?: "sm" | "md" | undefined;
  /** The skin's part it is drawn with (default `key-hints`): its class and frame are the ground behind the row, its piece `label` each hint's words. */
  part?: string | undefined;
  /** The part its caps are drawn with: `key` (the default), or the flat `key-badge` for a panel's footer. */
  keyPart?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
}

/**
 * A row of input hints, each a key cap and what it does. The caps follow the
 * device last used and the player's rebinding, so a hint never names a key
 * in its text. On touch it leaves out the actions no key is pressed for: the
 * game's own buttons, in the `touch` of `Hud`, say what they do.
 *
 * ```tsx
 * <KeyHints class="absolute bottom-6 end-6" hints={[
 *   { action: "jump", label: t("hint.jump") },
 *   { action: "use", label: t("hint.use") },
 * ]} />
 * ```
 *
 * Also known as: key hints, control hints, controls legend, button prompts, hint bar, action hints, input hints, help bar
 */
export function KeyHints(props: KeyHintsProps) {
  const look = usePart("key-hints", () => props.part);
  const keyed = useRead((world) => props.hints.map((h) => !h.action || hasKey(world, h.action)));
  const hints = () => props.hints.filter((_, i) => keyed()?.[i]);
  return (
    <Show when={hints().length > 0}>
      <View
        frame={look().frame}
        feedback={look().feedback}
        class={`pointer-events-none max-w-full ${props.direction === "column" ? "flex-col items-start gap-y-1.5" : "flex-row flex-wrap items-center gap-x-5 gap-y-1.5"} ${look().class} ${props.class ?? ""}`}
      >
        <For each={hints()} key={(h) => `${h.action ?? ""}/${h.keyLabel ?? ""}/${h.label}`}>
          {(h) => (
            <View class="flex-row items-center gap-x-1.5">
              <Show when={!!h().keyLabel || !!h().action}>
                <InputGlyph action={h().action} keyLabel={h().keyLabel} size={props.size ?? "sm"} part={props.keyPart} />
              </Show>
              <Text class={look().piece("label")}>{h().label}</Text>
            </View>
          )}
        </For>
      </View>
    </Show>
  );
}
