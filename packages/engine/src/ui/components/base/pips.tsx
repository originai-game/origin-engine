import { For, Icon, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Spinner } from "./spinner";
import "./pips.en.strings.ts";

export interface PipsProps {
  /** The resource's name; empty uses Resource (hidden visually in compact `value`/`max` shorthand when omitted). Also each unit's accessible name when it has none. */
  label?: string;
  /** The atlas icon for a unit: heart, bullet, bolt or a game's own icon; empty draws the motif's diamond, a sunk socket that fills. Default "heart". */
  icon?: string;
  /** Keyed units { id, value, label }: value is the filled fraction, 0 to 1; label names the unit for accessibility. */
  items?: ReadonlyArray<{ id: string; value: number; label?: string }>;
  /** Shorthand filled count (used when `items` is omitted alongside `max`); a fraction part-fills the next pip (2.5: two full, one half). Default 0. */
  value?: number;
  /** Shorthand total pip count (used when `items` is omitted), rounded down; zero or less shows No units. Default 0. */
  max?: number;
  /** Waiting for resource data; units are replaced by Loading. Default false. */
  loading?: boolean;
  /** The resource is unavailable; its values remain readable and an Unavailable tag follows them. Default false. */
  disabled?: boolean;
  /** The full units' colour: empty is the style's pip colour; success, warn, info or primary names another; any other word (danger included) is the style's pip colour. */
  tone?: string;
  /** Caller classes, applied last to the root. */
  class?: string;
}

const FILL: Record<string, string> = {
  success: packClass("Pips", "fill", "success"),
  warn: packClass("Pips", "fill", "warn"),
  info: packClass("Pips", "fill", "info"),
  primary: packClass("Pips", "fill", "primary"),
};

/**
 * A small count of whole units the player has, such as lives, hearts, ammo or
 * action points, from `items` or `value` of `max`, each unit full, part or empty.
 * A counted resource on one line: optional label, then one icon per unit
 * (or the motif's diamond, filling a sunk socket), each beating when the
 * game fills it and shaking when it empties.
 * Supports keyed `items` or compact `value`/`max` shorthand.
 *
 * Also known as: lives, hearts, health hearts, ammo pips, charges, action points, segment counter.
 */
export function Pips(props: PipsProps) {
  const units = () => {
    if (props.items !== undefined) return props.items;
    const count = Math.max(0, Math.floor(props.max ?? 0));
    const current = props.value ?? 0;
    return Array.from({ length: count }, (_, i) => ({
      id: `pip-${i}`,
      value: Math.min(Math.max(current - i, 0), 1),
    }));
  };
  const showLabel = () => props.label !== undefined || (props.items !== undefined || props.max === undefined);
  return (
    <View
      class={`@Layout.content group/pips flex-row flex-wrap items-center ${packClass("Pips", "root")} max-w-full p-0 gap-2 ${props.class ?? ""}`}
      role="group"
      label={props.label || t("base.pips.resource")}
      busy={props.loading ?? false}
      disabled={props.disabled ?? false}
      data-off={props.disabled ?? false}
    >
      <Show when={showLabel()}>
        <View class={packClass("Pips", "label")}>
          <Text>{props.label || t("base.pips.resource")}</Text>
        </View>
      </Show>
      <Show
        when={props.loading ?? false}
        fallback={
          <>
            <Show
              when={units().length > 0}
              fallback={
                <View class={packClass("Pips", "empty")}>
                  <Text>{t("base.pips.empty")}</Text>
                </View>
              }
            >
              <View class={`flex-row flex-wrap items-center ${packClass("Pips", "units")}`}>
                <For each={units()}>
                  {(item) => (
                    <View
                      class={`relative ${packClass("Pips", "pip")} size-md`}
                      role="meter"
                      label={item().label || props.label || t("base.pips.resource")}
                      valueMin={0}
                      valueMax={1}
                      valueNow={item().value < 0 ? 0 : item().value > 1 ? 1 : item().value}
                      valueText={`${formatNumber((item().value < 0 ? 0 : item().value > 1 ? 1 : item().value) * 100, { decimals: 0 })}%`}
                      cue={item().value > 0 ? "beat" : "shake"}
                      cueKey={`${item().value}`}
                    >
                      <Show
                        when={(props.icon ?? "heart") !== ""}
                        fallback={<View class={`absolute inset-1/5 ${packClass("Pips", "socket")}`} />}
                      >
                        <Icon class={`absolute inset-0 size-full ${packClass("Pips", "spent")}`} name={props.icon ?? "heart"} />
                      </Show>
                      <View
                        class={`absolute inset-y-0 start-0 overflow-hidden ${FILL[props.tone ?? ""] ?? packClass("Pips", "fill")}`}
                        style={{ width: `${Math.min(Math.max(item().value, 0), 1) * 100}%` }}
                      >
                        <View class="absolute top-0 start-0 h-full aspect-square items-center justify-center">
                          <Show
                            when={(props.icon ?? "heart") !== ""}
                            fallback={<View class={`size-1/2 ${packClass("Pips", "mark")}`} />}
                          >
                            <Icon class={`size-full ${packClass("Pips", "icon")}`} name={props.icon ?? "heart"} />
                          </Show>
                        </View>
                      </View>
                    </View>
                  )}
                </For>
              </View>
            </Show>
            <Show when={props.disabled ?? false}>
              <Text class={packClass("Pips", "disabled")}>{t("base.pips.disabled")}</Text>
            </Show>
          </>
        }
      >
        <View class="flex-row items-center gap-1">
          <Spinner size="xs" name={t("base.pips.loading")} />
          <View class={packClass("Pips", "loading")} role="status">
            <Text>{t("base.pips.loading")}</Text>
          </View>
        </View>
      </Show>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<PipsProps>> = {
  default: { label: "Lives", icon: "heart", tone: "", items: [{ id: "life-a", value: 1, label: "First life" }, { id: "life-b", value: 0.5, label: "Second life" }, { id: "life-c", value: 0, label: "Third life" }], loading: false, disabled: false },
  shorthand: { value: 2, max: 4, icon: "star", tone: "primary" },
  marks: { label: "Charges", value: 2.5, max: 5, icon: "" },
  full: { label: "Action points", icon: "bolt", tone: "warn", items: [{ id: "ap-a", value: 1 }, { id: "ap-b", value: 1 }, { id: "ap-c", value: 1 }] },
  empty: { label: "Lives", items: [] },
  depleted: { label: "Lives", items: [{ id: "last", value: 0 }] },
  loading: { label: "Lives", loading: true },
  disabled: { label: "Action points", icon: "bolt", tone: "warn", disabled: true, items: [{ id: "ap-a", value: 1 }] },
};
