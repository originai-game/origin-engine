import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { SegmentedControlPrimitive } from "../../controls/segmented-control";
import { EmptyState } from "../base/empty-state";
import "./idle.en.strings.ts";

export interface IdlePurchasesProps {
  /** Classes after the panel's own (a placement, a size): it fills the space it is given by default. */
  class?: string;
  /** The list's heading; empty takes the group's (Upgrades). */
  title: string;
  /** The buy amounts offered, keyed rows of { id, label }: label the amount as the game words it (it wins; empty reads the key max as Max and any other key as ×key: ×1, ×10, ×100). An empty or omitted list hides the choice. */
  amounts?: ReadonlyArray<{ id: string; label: string }>;
  /** The buy amount chosen, one of the amounts' keys, drawn checked. */
  amount: string;
  /** The purchases in the game's order, keyed rows of { id, icon, name, effect, level, count, cost, costIcon, affordable, maxed, locked }: effect what it does as the game words it; level its level (0 hides it); count how many the chosen amount buys, as the game words it (×37; empty reads Buy, or Not enough when it cannot be bought); cost the price of that many, formatted (empty hides it); costIcon the currency's icon beside it; affordable the player can pay it (else named Not enough); maxed nothing more to buy (a Maxed crest replaces the plate); locked not yet available (greyed with a lock, Locked replaces the plate). Buy is enabled only when affordable and neither maxed nor locked. Empty or omitted says No upgrades available. */
  upgrades?: ReadonlyArray<{ id: string; icon: string; name: string; effect: string; level: number; count: string; cost: string; costIcon: string; affordable: boolean; maxed: boolean; locked: boolean }>;
  /** Fires when the player presses an upgrade's enabled buy plate; key is the upgrade's id. */
  onBuy?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a buy-amount chip, the current one included (focusing one does not); key is the amount's id. */
  onChooseamount?: (e: UiEvent, key?: string) => void;
}

/**
 * An idle game's upgrades for sale, each with its level, what it does and the
 * price of the chosen amount, with a button to buy it.
 * The upgrade shop of an idle game as a grid of cards: each a big octagon
 * icon plate with its level on a crest, its name, what it does in large
 * gold type, and at its foot the buy plate with how many the chosen amount
 * buys and the cost (gold when affordable; steel with the cost in danger
 * and Not enough when short). A maxed card is rimmed gold with a Maxed
 * crest; a locked one is greyed with a lock. The buy amounts are chips in
 * the header (chooseamount, the amount's key); Buy reports buy with the
 * upgrade's key. The game prices every amount and decides what can be
 * bought. Narrow, the cards stack in one column and lie on their side.
 *
 * Also known as: upgrade shop, upgrades, idle shop, multipliers, research, boosts.
 */
export function IdlePurchases(props: IdlePurchasesProps) {
  const heading = () => props.title !== "" ? props.title : t("idle.purchases.name");
  return (
    <View class={`@container/purchases-body @Layout.fill flex-col w-full max-w-full gap-3 ${packClass("Panel", "frame")} ${packClass("IdlePurchases", "frame")} ${props.class ?? ""}`} label={heading()}>
      <View class="flex-row flex-wrap items-center justify-between w-full gap-3 @Layout.content">
        <Text class={`@Layout.text whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdlePurchases", "title")}`} role="heading" level={2}>{heading()}</Text>
        <Show when={(props.amounts ?? []).length}>
          <SegmentedControlPrimitive.Root value={props.amount} onValueChange={(id, details) => { if (details.event) props.onChooseamount?.(details.event, id); }} class="flex-row items-center gap-1.5" label={t("idle.purchases.amount")}>
            <For each={props.amounts}>
              {(a) => (
                <SegmentedControlPrimitive.Item value={a().id} class={`flex-row items-center justify-center min-h-control min-w-control px-3 ${packClass("IdlePurchases", "chip")}`} data-checked={a().id === props.amount}
                  // The game changes buy amount on activation, including a repeated activation of the current amount.
                  onFocus={() => false}
                  onPress={(e: UiEvent) => { props.onChooseamount?.(e, a().id); return false; }}
                >
                  <Text class="whitespace-nowrap">{a().label ? a().label : a().id === "max" ? t("idle.purchases.max") : t("idle.purchases.times", { count: a().id })}</Text>
                </SegmentedControlPrimitive.Item>
              )}
            </For>
          </SegmentedControlPrimitive.Root>
        </Show>
      </View>
      <Show when={(props.upgrades ?? []).length} fallback={<EmptyState icon="gear" title={t("idle.purchases.empty")} />}>
        <Scroll class="@Layout.fill mask-scroll-y" contentClass="@Layout.content w-full pb-2" label={heading()}>
          <View class={`@Layout.grid grid-cols-4 @max-reflow/purchases-body:grid-cols-1 gap-3 w-full ${packClass("List", "cascade")}`} role="list">
            <For each={props.upgrades}>
              {(u) => {
                const canBuy = () => u().affordable && !u().maxed && !u().locked;
                return (
                  <View class={`group/up relative flex-col @max-reflow/purchases-body:flex-row items-center @max-reflow/purchases-body:items-stretch gap-2 @max-reflow/purchases-body:gap-3 p-3 ${packClass("IdlePurchases", "card")} ${packClass("List", "item")}`}
                    role="listitem" label={u().name} data-locked={u().locked} data-maxed={u().maxed} data-affordable={canBuy()}>
                    <View class={`relative size-art @max-reflow/purchases-body:size-xl @Layout.content flex-row items-center justify-center ${packClass("IdlePurchases", "tile")}`} cue="pop" cueKey={u().level}>
                      <Icon class={`size-icon-display @max-reflow/purchases-body:size-icon-xxl ${packClass("IdlePurchases", "icon")}`} name={u().locked ? "lock" : u().icon} />
                      <Show when={!u().locked && u().level > 0}>
                        <Text class={`absolute -bottom-xs start-1/2 -translate-x-1/2 whitespace-nowrap ${packClass("IdlePurchases", "level")}`}>{t("idle.purchases.level", { level: formatNumber(u().level) })}</Text>
                      </Show>
                    </View>
                    <View class="flex-col items-center @max-reflow/purchases-body:items-start @Layout.fill w-full gap-1.5">
                      <Text class={`max-w-full text-center @max-reflow/purchases-body:text-start line-clamp-2 ${packClass("IdlePurchases", "name")}`}>{u().name}</Text>
                      <Text class={`max-w-full text-center @max-reflow/purchases-body:text-start line-clamp-2 ${packClass("IdlePurchases", "effect")}`}>{u().effect}</Text>
                      <View class="@Layout.fill" />
                      <Show when={!u().maxed} fallback={
                        <View class={`w-full min-h-control-lg flex-row items-center justify-center gap-1.5 ${packClass("IdlePurchases", "maxed")}`}>
                          <Icon class="size-icon-lg" name="crown" />
                          <Text class="whitespace-nowrap">{t("idle.purchases.maxed")}</Text>
                        </View>
                      }>
                        <Show when={!u().locked} fallback={
                          <View class={`w-full min-h-control-lg flex-row items-center justify-center gap-1.5 ${packClass("IdlePurchases", "locked")}`}>
                            <Icon class="size-icon-lg" name="lock" />
                            <Text class="whitespace-nowrap">{t("idle.purchases.locked")}</Text>
                          </View>
                        }>
                          <Button variant={canBuy() ? "primary" : "neutral"} class="w-full min-h-control-lg flex-row items-center justify-center gap-2 px-2"
                            disabled={!canBuy()}
                            label={u().cost ? t("idle.purchases.buyFor", { name: u().name, cost: u().cost }) : t("idle.purchases.buyNamed", { name: u().name })}
                            description={canBuy() ? undefined : t("idle.purchases.short")}
                            onPress={(e) => props.onBuy?.(e, u().id)}>
                            <Show when={u().count} fallback={<Text class={`whitespace-nowrap ${packClass("IdlePurchases", "buy")}`}>{canBuy() ? t("idle.purchases.buy") : t("idle.purchases.short")}</Text>}>
                              <Text class={`whitespace-nowrap ${packClass("IdlePurchases", "buy")}`}>{u().count}</Text>
                            </Show>
                            <Show when={u().cost}>
                              <View class="flex-row items-center gap-1">
                                <Icon class="size-icon-lg" name={u().costIcon} />
                                <Text class={`whitespace-nowrap ${packClass("IdlePurchases", "cost", canBuy() ? "affordable" : "short")}`}>{u().cost}</Text>
                              </View>
                            </Show>
                          </Button>
                        </Show>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </For>
          </View>
        </Scroll>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<IdlePurchasesProps>> = {
  default: {"title":"","amounts":[{"id":"1","label":""},{"id":"10","label":""},{"id":"100","label":""},{"id":"max","label":""}],"amount":"1","upgrades":[{"id":"pick","icon":"sword","name":"Sharper Picks","effect":"Mines yield +10%","level":4,"count":"×1","cost":"1.2K","costIcon":"coin","affordable":true,"maxed":false,"locked":false},{"id":"cart","icon":"bag","name":"Bigger Carts","effect":"Wood store +50%","level":1,"count":"×1","cost":"48K","costIcon":"coin","affordable":false,"maxed":false,"locked":false},{"id":"crown","icon":"crown","name":"Royal Charter","effect":"All income ×2","level":5,"count":"","cost":"","costIcon":"gem","affordable":false,"maxed":true,"locked":false},{"id":"star","icon":"star","name":"Starlight","effect":"Unlocks at level 50","level":0,"count":"","cost":"1M","costIcon":"gem","affordable":false,"maxed":false,"locked":true},{"id":"elixir","icon":"potion","name":"Swift Elixirs","effect":"Workers +5% speed","level":9,"count":"×1","cost":"3.3K","costIcon":"coin","affordable":true,"maxed":false,"locked":false},{"id":"dynamo","icon":"bolt","name":"Dynamos","effect":"+1 gold per tap","level":2,"count":"×1","cost":"770","costIcon":"coin","affordable":true,"maxed":false,"locked":false},{"id":"saw","icon":"tree","name":"Lumber Saws","effect":"Wood yield +25%","level":3,"count":"×1","cost":"210K","costIcon":"coin","affordable":false,"maxed":false,"locked":false},{"id":"granary","icon":"wheat","name":"Great Granary","effect":"Food store ×3","level":0,"count":"×1","cost":"40","costIcon":"gem","affordable":true,"maxed":false,"locked":false}]},
  max: {"title":"","amounts":[{"id":"1","label":""},{"id":"10","label":""},{"id":"100","label":""},{"id":"max","label":""}],"amount":"max","upgrades":[{"id":"pick","icon":"sword","name":"Sharper Picks","effect":"Mines yield +10%","level":4,"count":"×37","cost":"412K","costIcon":"coin","affordable":true,"maxed":false,"locked":false},{"id":"cart","icon":"bag","name":"Bigger Carts","effect":"Wood store +50%","level":1,"count":"×0","cost":"48K","costIcon":"coin","affordable":false,"maxed":false,"locked":false}]},
  disabled: {"title":"","amounts":[{"id":"1","label":""},{"id":"10","label":""},{"id":"100","label":""},{"id":"max","label":""}],"amount":"100","upgrades":[{"id":"pick","icon":"sword","name":"Sharper Picks","effect":"Mines yield +10%","level":4,"count":"×100","cost":"9.8M","costIcon":"coin","affordable":false,"maxed":false,"locked":false},{"id":"star","icon":"star","name":"Starlight","effect":"Unlocks at level 50","level":0,"count":"","cost":"1M","costIcon":"gem","affordable":false,"maxed":false,"locked":true}]},
  maxed: {"title":"","amounts":[],"amount":"","upgrades":[{"id":"crown","icon":"crown","name":"Royal Charter","effect":"All income ×2","level":5,"count":"","cost":"","costIcon":"gem","affordable":false,"maxed":true,"locked":false},{"id":"key","icon":"key","name":"Vault Key","effect":"Opens the vault","level":1,"count":"","cost":"","costIcon":"coin","affordable":true,"maxed":true,"locked":false}]},
  empty: {"title":"","amounts":[{"id":"1","label":""},{"id":"10","label":""},{"id":"100","label":""},{"id":"max","label":""}],"amount":"1","upgrades":[]},
  overflow: {"title":"Research and Development of the Grand Arcane Academy","amounts":[{"id":"1","label":""},{"id":"10","label":""},{"id":"100","label":""},{"id":"max","label":""}],"amount":"10","upgrades":[{"id":"u1","icon":"gear","name":"Self-Replicating Clockwork Automaton Assembly Lines","effect":"Every generator in every realm yields an additional four hundred percent","level":1234,"count":"×10","cost":"123.45 quattuordecillion","costIcon":"coin","affordable":true,"maxed":false,"locked":false},{"id":"u2","icon":"sword","name":"Picks","effect":"+10%","level":4,"count":"×10","cost":"12K","costIcon":"coin","affordable":true,"maxed":false,"locked":false},{"id":"u3","icon":"bag","name":"Carts","effect":"+50%","level":1,"count":"×10","cost":"480K","costIcon":"coin","affordable":false,"maxed":false,"locked":false},{"id":"u4","icon":"potion","name":"Elixirs","effect":"+5% speed","level":9,"count":"×10","cost":"3.3M","costIcon":"coin","affordable":false,"maxed":false,"locked":false},{"id":"u5","icon":"crown","name":"Charter","effect":"×2","level":5,"count":"","cost":"","costIcon":"gem","affordable":false,"maxed":true,"locked":false},{"id":"u6","icon":"star","name":"Starlight","effect":"Level 50","level":0,"count":"","cost":"1M","costIcon":"gem","affordable":false,"maxed":false,"locked":true},{"id":"u7","icon":"bolt","name":"Dynamos","effect":"+1 per tap","level":2,"count":"×10","cost":"77K","costIcon":"coin","affordable":true,"maxed":false,"locked":false}]},
};
