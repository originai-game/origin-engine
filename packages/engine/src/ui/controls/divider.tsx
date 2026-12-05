import { Show, Text, View, packClass } from "@origingame/engine/ui";

export interface DividerProps {
  /** `horizontal` (the default) or `vertical`. */
  orientation?: "horizontal" | "vertical" | undefined;
  /** Words centred on a horizontal rule (OR, Rewards); empty: a plain rule. A vertical rule ignores it. */
  label?: string | undefined;
  /** Classes after its own (a margin). */
  class?: string | undefined;
}

/**
 * Separates two groups of a screen for the player, optionally naming the group below with words on the line (OR, Rewards).
 * A hairline rule between groups, horizontal or vertical. The pack draws
 * the line (`Divider.line`) and the words (`Divider.label`). Read only;
 * screen readers hear a separator.
 *
 * Also known as: separator, rule, horizontal rule, hr, line, section break.
 */
export function Divider(props: DividerProps) {
  const vertical = () => props.orientation === "vertical";
  return (
    <Show
      when={!vertical()}
      fallback={<View class={`self-stretch w-line @Layout.content ${packClass("Divider", "line")} ${props.class ?? ""}`} role="separator" />}
    >
      <View class={`flex-row items-center gap-3 w-full ${props.class ?? ""}`} role="separator" label={props.label || undefined}>
        <View class={`@Layout.fill h-line ${packClass("Divider", "line")}`} />
        <Show when={props.label}>
          <Text class={`@Layout.content ${packClass("Divider", "label")}`}>{props.label}</Text>
          <View class={`@Layout.fill h-line ${packClass("Divider", "line")}`} />
        </Show>
      </View>
    </Show>
  );
}

export const ground = "panel";

export const fixtures: Record<string, Partial<DividerProps>> = {
  labelled: { label: "Rewards", class: "w-pane-xs" },
  plain: { class: "w-pane-xs" },
};
