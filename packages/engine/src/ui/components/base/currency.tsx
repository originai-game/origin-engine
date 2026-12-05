import { Icon, Show, Text, View, formatCompact, t, packClass } from "@origingame/engine/ui";
import { Spinner } from "./spinner";
import "./currency.en.strings.ts";

export type CurrencyVariant = "readout" | "compact" | "plain";

const PAD: Record<CurrencyVariant, string> = {
  readout: "min-h-control-lg ps-1.5 pe-4 py-1 gap-2",
  compact: "min-h-control ps-1 pe-3 py-0.5 gap-1.5",
  plain: "gap-1.5",
};

export interface CurrencyProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Resource name; empty uses Currency. It is the accessible name and a small line over the amount. */
  name: string;
  /** Atlas icon; empty omits it. */
  icon: string;
  /** Amount held, a count shown compact (12.5K); zero remains visible. Ignored when valueText is supplied. */
  amount: number;
  /** Game-formatted amount; empty uses the compact amount. */
  valueText: string;
  /** Game-formatted capacity, shown after a slash; empty omits it. The game decides whether the store is full. */
  limit: string;
  /** Optional income or drain, including its sign and unit (+48/s); empty omits it. */
  rate: string;
  /** At capacity; reads Full in words. Default false. */
  full?: boolean;
  /** Awaiting the amount; hides stale figures and reads Loading. Default false. */
  loading?: boolean;
  /** The balance could not be read; hides stale figures and reads Unavailable. Default false. */
  unavailable?: boolean;
  /** readout (default): the icon, the name over the amount, in a sunk capsule; compact: the icon and the amount on one line in the capsule, as a window's header shows it; plain: compact without the capsule. The name stays the accessible name in all three. */
  variant?: CurrencyVariant;
}

/**
 * How much of one resource the player holds, such as gold, gems or energy:
 * its `name` and `amount`, with an optional capacity, income rate and Full.
 * A readout, not a button: the resource's icon and its rolling amount (it
 * pops when the game changes it) in a sunk capsule, the name over the
 * amount unless compact, then its capacity, its rate (green when it adds,
 * red when its sign is minus) and Full in words. It is as wide as what it
 * holds and never sends an intent.
 *
 * Also known as: resource counter, gold counter, coins display, wallet, balance, money display, gem counter.
 */
export function Currency(props: CurrencyProps) {
  const figure = () => props.valueText || formatCompact(props.amount);
  const variant = (): CurrencyVariant => props.variant === "compact" || props.variant === "plain" ? props.variant : "readout";
  const drain = () => /^[-−]/.test(props.rate ?? "");
  const size = () => { const v = variant(); return v === "readout" ? undefined : v; };
  return (
    <View class={`@Layout.content flex-row items-center w-fit max-w-full ${PAD[variant()]} ${packClass("Currency", "root", variant() === "plain" ? "plain" : undefined)} ${props.class ?? ""}`} label={props.name || t("currency.name")} busy={props.loading} disabled={props.unavailable} data-full={props.full} data-unavailable={props.unavailable}>
      <Show when={props.icon}>
        <Icon class={`shrink-0 ${variant() === "readout" ? "size-icon-xl" : "size-icon-lg"}`} name={props.icon} />
      </Show>
      <View class="min-w-0 @Layout.viewport gap-0">
        <Show when={variant() === "readout"}>
          <Text class={`pb-1 ${packClass("Currency", "name")}`}>{props.name || t("currency.name")}</Text>
        </Show>
        <Show when={props.loading} fallback={
          <Show when={props.unavailable} fallback={
            <View class="flex-row flex-wrap items-baseline gap-x-sm gap-y-xxs">
              <Text class={`${packClass("Currency", "amount", size())} ${packClass("Count", "roll")}`} cue="pop" cueKey={figure()}>{figure()}</Text>
              <Show when={props.limit}>
                <Text class={packClass("Currency", "capacity")}>{t("currency.capacity", { limit: props.limit })}</Text>
              </Show>
              <Show when={props.full}>
                <Text class={packClass("Currency", "full")}>{t("currency.full")}</Text>
              </Show>
              <Show when={props.rate}>
                <Text class={`whitespace-nowrap ${packClass("Currency", "rate", drain() ? "drain" : undefined)}`}>{props.rate}</Text>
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
  default: { name: "Gold", icon: "coin", amount: 12540, valueText: "", limit: "", rate: "+48/s", full: false, loading: false, unavailable: false, variant: "readout" },
  compact: { name: "Gold", icon: "coin", amount: 12450, valueText: "12,450", rate: "", variant: "compact" },
  plain: { name: "Gems", icon: "gem", amount: 840, rate: "", variant: "plain" },
  gems: { name: "Gems", icon: "gem", amount: 3200, valueText: "3,200", limit: "", rate: "" },
  empty: { name: "Gems", icon: "gem", amount: 0 },
  full: { name: "Energy", icon: "energy", amount: 120, limit: "120", full: true },
  loading: { name: "Gold", icon: "coin", amount: 999, loading: true },
  unavailable: { name: "Gold", icon: "coin", amount: 999, unavailable: true },
  overflow: { name: "Sovereigns of the Eastern Treasury", icon: "crown", valueText: "123.45 quattuordecillion", limit: "500 quattuordecillion", rate: "−4.2 million per second" },
};
