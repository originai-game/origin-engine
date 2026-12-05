import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import "./general.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r) ? r : "common");

export interface ShopConfirmProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The dialog's heading; empty takes the group's (Confirm purchase). */
  title: string;
  /** The offer's name, clamped to two lines. */
  name: string;
  /** The offer's icon in the style's or the game's atlas. */
  icon: string;
  /** common, uncommon, rare, epic, legendary or mythic: the art's frame and light; empty, omitted or any other word is common. */
  rarity?: string;
  /** What the offer gives, as the game words it; empty hides it. */
  detail: string;
  /** What it costs, one entry per currency: keyed { id, icon, label, amount, was, balance, after, short, missing }: amount and was (struck, empty none), balance the player's now and after what is left, as the game formats them (empty hides them); short marks a currency the player lacks (Not enough in place of the balance), and missing how much more it takes (empty hides it). With a single price, Buy shows it too. */
  prices: ReadonlyArray<{ id: string; icon: string; label: string; amount: string; was: string; balance: string; after: string; short: boolean; missing: string }>;
  /** The game allows the purchase; false or omitted (the default) disables Buy. */
  canBuy?: boolean;
  /** Why the purchase is refused when no price says it, as the game words it (Requires level 40); shown over the buttons while canBuy is false and not busy; empty or omitted hides it. */
  reason?: string;
  /** The purchase is in flight: Buy is disabled and says Purchasing. Default false. */
  busy?: boolean;
  /** Why the last attempt failed, as the game words it, shown as an alert that shakes and sounds; empty is none. */
  error: string;
  /** Fires when the player presses Cancel, or Back (Escape, pad B) with focus in the dialog; no key. */
  onCancel?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Buy (enabled while canBuy and not busy); no key. */
  onConfirm?: (e: UiEvent, key?: string) => void;
}

/**
 * Asks the player to confirm a purchase: what the offer is and gives, and its
 * price in each currency against their balance now and after, or what they lack.
 * A purchase dialog: the item's art large on a pedestal of its rarity's
 * light, its name in the display face and what it gives; then per
 * currency the price big (a discount's old price struck before it) beside
 * the balance now and after, or, for a currency the player lacks, Not
 * enough and how much more in red. A steel Cancel and a gold Buy that
 * shows the price. The game decides whether it may be bought and what it
 * costs; the dialog reports confirm and cancel (Escape, pad B). Enter and
 * pad A press the focused button, Cancel first. It is content: the host
 * that shows it owns modality and focus.
 *
 * Also known as: purchase confirmation, buy dialog, checkout, purchase prompt, transaction dialog, confirm purchase.
 */
export function ShopConfirm(props: ShopConfirmProps) {
  const tier = () => rarityOf(props.rarity);
  const first = () => props.prices[0];
  return (
    <View class={`@container/shop-confirm-body @Layout.pane w-full max-w-pane-md max-h-full gap-md ${packClass("ShopConfirm", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title !== "" ? props.title : t("general.confirm.name")} busy={props.busy} onAction={{ back: (e) => props.onCancel?.(e) }}>
      <Text class={`text-center ${packClass("ShopConfirm", "title")}`}>{props.title !== "" ? props.title : t("general.confirm.name")}</Text>
      <Scroll class="@Layout.viewport w-full mask-scroll-y" scrollbar={false} contentClass="gap-md items-center">
        <View class="relative items-center justify-center size-5xl @max-reflow/shop-confirm-body:size-4xl">
          <View class={`absolute -inset-lg ${packClass("ShopConfirm", "glow", tier())}`} />
          <View class={`relative size-full items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())} ${packClass("ShopConfirm", "art")}`}>
            <Icon class="size-3/5" name={props.icon} />
          </View>
        </View>
        <View class="items-center gap-xxs w-full">
          <Text class={`text-center line-clamp-2 ${packClass("ShopConfirm", "name")}`}>{props.name}</Text>
          <Show when={props.detail}>
            <Text class={`text-center ${packClass("ShopConfirm", "detail")}`}>{props.detail}</Text>
          </Show>
        </View>
        <View class="w-full gap-sm" label={t("general.confirm.cost")}>
          <For each={props.prices} key={(p) => p.id}>
            {(p) => (
              <View class={`w-full flex-row flex-wrap items-center gap-md p-md ${packClass("ShopConfirm", "ledger", p().short ? "short" : undefined)}`}>
                <View class="flex-row items-center gap-sm" label={p().was ? t("general.shop.amountWas", { amount: p().amount, currency: p().label, was: p().was }) : t("general.shop.amount", { amount: p().amount, currency: p().label })}>
                  <Icon class="size-icon-art" name={p().icon} />
                  <Show when={p().was}>
                    <Text class={`whitespace-nowrap ${packClass("ShopConfirm", "was")}`}>{p().was}</Text>
                  </Show>
                  <Text class={`whitespace-nowrap ${packClass("ShopConfirm", "price", p().short ? "short" : undefined)}`}>{p().amount}</Text>
                </View>
                <View class="@Layout.fill" />
                <Show when={p().short} fallback={
                  <Show when={p().balance || p().after}>
                    <View class="items-end gap-0" label={t("general.confirm.afterSaid", { currency: p().label, after: p().after })}>
                      <Text class={packClass("ShopConfirm", "balance-label")}>{t("general.confirm.balance")}</Text>
                      <View class="flex-row items-center gap-xs">
                        <Text class={packClass("ShopConfirm", "balance")}>{p().balance}</Text>
                        <Show when={p().after}>
                          <Icon class={`size-icon ${packClass("ShopConfirm", "arrow")}`} name="chevronRight" />
                          <Text class={packClass("ShopConfirm", "after")}>{p().after}</Text>
                        </Show>
                      </View>
                    </View>
                  </Show>
                }>
                  <View class="items-end gap-0" label={p().missing ? t("general.confirm.missingSaid", { amount: p().missing, currency: p().label }) : t("general.confirm.shortOf", { currency: p().label })}>
                    <Text class={packClass("ShopConfirm", "short-label")}>{t("general.confirm.shortOf", { currency: p().label })}</Text>
                    <Show when={p().missing}>
                      <Text class={packClass("ShopConfirm", "missing")}>{t("general.confirm.missing", { amount: p().missing })}</Text>
                    </Show>
                  </View>
                </Show>
              </View>
            )}
          </For>
        </View>
      </Scroll>
      <Show when={props.error}>
        <View class={`w-full flex-row items-center gap-sm px-md py-sm ${packClass("ShopConfirm", "error")}`} role="alert" sound="error" cue="shake" cueKey={props.error}>
          <Icon class="size-icon-lg" name="alert" />
          <Text>{props.error}</Text>
        </View>
      </Show>
      <Show when={!props.canBuy && !props.busy && props.reason}>
        <Text class={`text-center w-full ${packClass("ShopConfirm", "reason")}`} role="status">{props.reason}</Text>
      </Show>
      <View class="flex-row items-center w-full gap-md">
        <Button size="lg" class="@Layout.action" label={t("general.confirm.cancel")} onPress={(e) => props.onCancel?.(e)}>
          <Text>{t("general.confirm.cancel")}</Text>
        </Button>
        <Button variant="primary" size="lg" class="@Layout.action" disabled={!props.canBuy || props.busy} busy={props.busy} label={props.busy ? t("general.confirm.busy") : t("general.confirm.buy")} onPress={(e) => props.onConfirm?.(e)}>
          <Text>{props.busy ? t("general.confirm.busy") : t("general.confirm.buy")}</Text>
          <Show when={!props.busy && props.prices.length === 1 && first()}>
            <View class="flex-row items-center gap-xxs">
              <Icon class="size-icon-lg" name={first()?.icon ?? ""} />
              <Text class="tabular-nums">{first()?.amount}</Text>
            </View>
          </Show>
        </Button>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShopConfirmProps>> = {
  default: { title: "", name: "Founder Bundle", icon: "crown", rarity: "legendary", detail: "3 exclusive items and 500 gems", prices: [{ id: "gems", icon: "gem", label: "Gems", amount: "700", was: "1,000", balance: "3,200", after: "2,500", short: false, missing: "" }], canBuy: true, reason: "", busy: false, error: "" },
  disabled: { title: "", name: "Dragonscale Shield", icon: "shield", rarity: "legendary", detail: "A shield for the long roads", prices: [{ id: "gems", icon: "gem", label: "Gems", amount: "4,800", was: "", balance: "3,200", after: "", short: true, missing: "1,600" }, { id: "gold", icon: "coin", label: "Gold", amount: "10,000", was: "", balance: "12,450", after: "2,450", short: false, missing: "" }], canBuy: false, reason: "", busy: false, error: "" },
  refused: { title: "", name: "Vault Key", icon: "key", rarity: "rare", detail: "×1", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "5,000", was: "", balance: "12,450", after: "7,450", short: false, missing: "" }], canBuy: false, reason: "Requires level 40", busy: false, error: "" },
  loading: { title: "", name: "Potion Pack", icon: "potion", rarity: "uncommon", detail: "×10", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "1,200", was: "", balance: "12,450", after: "11,250", short: false, missing: "" }], canBuy: true, reason: "", busy: true, error: "" },
  error: { title: "", name: "Potion Pack", icon: "potion", rarity: "uncommon", detail: "×10", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "1,200", was: "", balance: "12,450", after: "11,250", short: false, missing: "" }], canBuy: true, reason: "", busy: false, error: "The purchase did not go through. Nothing was charged." },
  overflow: { title: "Confirm your purchase from the Wandering Merchant", name: "The Founder Bundle of the Far Eastern Reaches, Collector Edition", icon: "crown", rarity: "mythic", detail: "Three legendary items, five hundred gems and a title that everyone on the server will see", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "123,456,789", was: "200,000,000", balance: "1,234,567,890", after: "1,111,111,101", short: false, missing: "" }, { id: "tokens", icon: "star", label: "Tokens of the Eastern Treasury", amount: "99", was: "", balance: "12", after: "", short: true, missing: "87" }], canBuy: false, reason: "", busy: false, error: "" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { back: "Cancel" } as const;
