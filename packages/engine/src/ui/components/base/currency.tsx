import { Icon, Show, Text, View, formatCompact, t, packClass } from "@origingame/engine/ui";
import { Spinner } from "./spinner";
import "./currency.en.strings.ts";

export interface CurrencyProps {
  class?: string;
  /** Resource name; empty uses Currency. It is the accessible name and a small line over the amount. */
  name: string;
  /** Atlas icon; empty omits it. */
  icon: string;
  /** Amount held; zero remains visible. Ignored when valueText is supplied. */
  amount: number;
  /** Game-formatted amount; empty uses the compact amount. */
  valueText: string;
  /** Game-formatted capacity; empty omits it. The game decides whether the store is full. */
  limit: string;
  /** Optional income or drain, including its sign and unit. */
  rate: string;
  /** At capacity; reads Full in words. */
  full?: boolean;
  /** Awaiting the amount; hides stale figures and reads Loading. */
  loading?: boolean;
  /** The balance could not be read; hides stale figures and reads Unavailable. */
  unavailable?: boolean;
}

/**
 * A readout, not a button: the resource's icon on a coin socket that
 * overlaps the plate's start, its name over a large rolling amount (it
 * pops when the game changes it), then its capacity, its rate and Full.
 * It is as wide as what it holds and never sends an intent.
 */
export function Currency(props: CurrencyProps) {
  const figure = () => props.valueText || formatCompact(props.amount);
  return (
    <View class={`@Layout.content flex-row items-center w-fit max-w-full gap-sm ${packClass("Currency", "root")} ${packClass("Plate", "frame", "tight")} ${props.class ?? ""}`} label={props.name || t("currency.name")} busy={props.loading} disabled={props.unavailable} data-full={props.full} data-unavailable={props.unavailable}>
      <Show when={props.icon}>
        <View class={`justify-center items-center size-lg -ms-sm ${packClass("Currency", "icon-well")}`}>
          <Icon class="size-icon-xl" name={props.icon} />
        </View>
      </Show>
      <View class="min-w-0 @Layout.viewport gap-0">
        <Text class={packClass("Currency", "name")}>{props.name || t("currency.name")}</Text>
        <Show when={props.loading} fallback={
          <Show when={props.unavailable} fallback={
            <View class="flex-row flex-wrap items-baseline gap-x-sm gap-y-xxs">
              <Text class={`${packClass("Currency", "amount")} ${packClass("Count", "roll")}`} cue="pop" cueKey={figure()}>{figure()}</Text>
              <Show when={props.limit}>
                <Text class={packClass("Currency", "capacity")}>{t("currency.capacity", { limit: props.limit })}</Text>
              </Show>
              <Show when={props.full}>
                <View class={`py-xxs px-sm ${packClass("Currency", "full")}`}>
                  <Text>{t("currency.full")}</Text>
                </View>
              </Show>
              <Show when={props.rate}>
                <View class={`py-xxs px-sm ${packClass("Currency", "rate")}`}>
                  <Text class="tabular-nums whitespace-nowrap">{props.rate}</Text>
                </View>
              </Show>
            </View>
          }>
            <Text class={packClass("Currency", "status")} role="status">{t("currency.unavailable")}</Text>
          </Show>
        }>
          <View class="flex-row items-center gap-xs">
            <Spinner size="xs" name={t("currency.loading")} />
            <Text class={packClass("Currency", "status")} role="status">{t("currency.loading")}</Text>
          </View>
        </Show>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<CurrencyProps>> = {
  default: { name: "Gold", icon: "coin", amount: 12540, valueText: "", limit: "", rate: "+48/s", full: false, loading: false, unavailable: false },
  gems: { name: "Gems", icon: "gem", amount: 3200, valueText: "3,200", limit: "", rate: "" },
  empty: { name: "Gems", icon: "gem", amount: 0 },
  full: { name: "Energy", icon: "energy", amount: 120, limit: "120", full: true },
  loading: { name: "Gold", icon: "coin", amount: 999, loading: true },
  unavailable: { name: "Gold", icon: "coin", amount: 999, unavailable: true },
  overflow: { name: "Sovereigns of the Eastern Treasury", icon: "crown", valueText: "123.45 quattuordecillion", limit: "500 quattuordecillion", rate: "−4.2 million per second" },
};
