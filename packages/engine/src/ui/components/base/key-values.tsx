import { For, Text, View } from "@origingame/engine/ui";

export interface KeyValuesProps {
  class?: string | undefined;
  /** The rows, a keyed collection of { id, key, value, delta } (keyValueRows; statCompare when delta is set: + better, - worse). */
  rows: ReadonlyArray<{ id: string; key: string; value: string; delta: string }>;
}

/**
 * A table of key and value rows, each with an optional change (a stat
 * comparison). Read only.
 */
export function KeyValues(props: KeyValuesProps) {
  return (
    <View class={`@container/key-values text-fg w-full disabled:text-fg-subtle ${props.class ?? ""}`}>
      <For each={props.rows}>
        {(r) => (
        <View class={`flex-row flex-wrap text-fg transition duration-control items-center min-h-row border-b border-border py-xs px-0 gap-sm rounded-control hover:bg-surface-hover active:bg-surface-hover data-selected:bg-rim-soft data-selected:bg-none data-selected:text-fg data-selected:inset-shadow-bar data-selected:inset-shadow-accent disabled:bg-transparent disabled:bg-none disabled:text-fg-subtle data-done:text-fg-subtle data-down:opacity-dim`}>
          <Text class={`tracking-xs text-fg-muted @Layout.fill @max-md/key-values:w-full @max-md/key-values:@Layout.pane whitespace-normal`}>
            {r().key}
          </Text>
          <Text class={`tabular-nums text-fg font-semibold`}>
            {r().value}
          </Text>
          <Text class={`min-w-icon-xxl text-end tabular-nums text-fg-muted data-up:text-success data-down:text-danger data-hidden:hidden`} data-hidden={!r().delta} data-up={r().delta[0] === "+"} data-down={r().delta[0] === "-" || r().delta[0] === "−"}>
            {r().delta}
          </Text>
        </View>
        )}
      </For>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<KeyValuesProps>> = {
  default: {"rows":[{"id":"atk","key":"Attack","value":"42","delta":"+6"},{"id":"def","key":"Defence","value":"18","delta":"-2"},{"id":"wt","key":"Weight","value":"3.5 kg","delta":""}]},
};
