import { og } from "@origingame/engine";
import { For, Show, Text, View, useRead } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";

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
  /** `cap` (the default) draws raised key caps for a HUD over the scene; `badge` flat ones for a panel's footer. */
  variant?: "cap" | "badge" | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Classes for each hint's label, in place of its weight and colour (`font-semibold text-fg-soft`). */
  labelClass?: string | undefined;
  /** Additional Tailwind classes for each key cap. */
  capClass?: string | undefined;
}

/**
 * A row of input hints, each a key cap and what it does. The caps follow the
 * device last used and the player's rebinding, so a hint never names a key
 * in its text. Touch shows the action label once, without a redundant key
 * cap, unless the game supplies an explicit keyLabel.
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
  const touch = useRead((world) => og.input.device(world) === "touch");
  return (
    <View
      class={`pointer-events-none max-w-full ${props.direction === "column" ? "flex-col items-start gap-y-1.5" : "flex-row flex-wrap items-center gap-x-5 gap-y-1.5"} ${props.class ?? ""}`}
    >
      <For each={props.hints} key={(h) => `${h.action ?? ""}/${h.keyLabel ?? ""}/${h.label}`}>
        {(h) => (
          <View class="flex-row items-center gap-x-1.5">
            <Show when={!!h().keyLabel || (!!h().action && !touch())}>
              <InputGlyph action={h().action} keyLabel={h().keyLabel} size={props.size ?? "sm"} variant={props.variant} capClass={props.capClass} />
            </Show>
            <Text class={`text-xs ${props.labelClass ?? "font-semibold text-fg-soft"}`}>{h().label}</Text>
          </View>
        )}
      </For>
    </View>
  );
}
