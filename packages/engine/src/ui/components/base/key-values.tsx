import { For, Show, Text, View, packClass } from "@origingame/engine/ui";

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
    <View class={`@container/key-values ${packClass("KeyValues", "root")} w-full ${props.class ?? ""}`}>
      <For each={props.rows}>
        {(r) => (
          <View class={`flex-row flex-wrap ${packClass("KeyValues", "row")} items-center min-h-row py-xs px-0 gap-sm`}>
            <Text class={`${packClass("KeyValues", "key")} @Layout.fill @max-md/key-values:w-full @max-md/key-values:@Layout.pane whitespace-normal`}>
              {r().key}
            </Text>
            <Text class={packClass("KeyValues", "value")}>
              {r().value}
            </Text>
            <Show when={Boolean(r().delta)}>
              <Text
                class={`min-w-icon-xxl text-end ${packClass("KeyValues", "delta")}`}
                data-up={r().delta[0] === "+"}
                data-down={r().delta[0] === "-" || r().delta[0] === "−"}
              >
                {r().delta}
              </Text>
            </Show>
          </View>
        )}
      </For>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<KeyValuesProps>> = {
  default: { rows: [{ id: "atk", key: "Attack", value: "42", delta: "+6" }, { id: "def", key: "Defence", value: "18", delta: "-2" }, { id: "wt", key: "Weight", value: "3.5 kg", delta: "" }] },
};
