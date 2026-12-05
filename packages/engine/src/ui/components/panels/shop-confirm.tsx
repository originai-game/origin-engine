import { For, Icon, Scroll, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { GameTile } from "../base/game-tile";
import "./economy.en.strings.ts";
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
  /** common, uncommon, rare, epic, legendary or mythic: the art slot's rim and light; empty, omitted or any other word is common. */
  rarity?: string;
  /** What the offer gives, as the game words it; empty hides it. */
  detail: string;
  /** What it costs, one entry per currency: keyed { id, icon, label, amount, was, balance, after, short, missing }: amount and was (struck, empty none), balance the player's now and after what is left, as the game formats them (empty hides them); short marks a currency the player lacks (Not enough in place of the balance), and missing how much more it takes (empty hides it). With a single price, Buy shows it too. */
  prices: ReadonlyArray<{ id: string; icon: string; label: string; amount: string; was: string; balance: string; after: string; short: boolean; missing: string }>;
  /** How many are bought, shown as `< n >` between the steppers; omitted hides them. The game owns it: the steppers report `onQuantity` and the game passes the new count and prices. */
  quantity?: number;
  /** The most that can be bought at once: the more stepper is disabled at it. Default 99. */
  maxQuantity?: number;
  /** The game allows the purchase; false or omitted (the default) disables Buy. */
  canBuy?: boolean;
  /** Why the purchase is refused when no price says it, as the game words it (Requires level 40); shown over the buttons while canBuy is false and not busy; empty or omitted hides it. */
  reason?: string;
  /** The purchase is in flight: Buy is disabled and says Purchasing. Default false. */
  busy?: boolean;
  /** Why the last attempt failed, as the game words it, a red line that shakes and sounds; empty is none. */
  error: string;
  /** Fires when the player presses Cancel, or Back (Escape, pad B) with focus in the dialog: the event only. */
  onCancel?: (e: UiEvent) => void;
  /** Fires when the player presses Buy (enabled while canBuy and not busy): the event only. */
  onConfirm?: (e: UiEvent) => void;
  /** Fires when a quantity stepper is pressed (never below 1 or above `maxQuantity`): the event and the count asked for. */
  onQuantity?: (e: UiEvent, quantity: number) => void;
}

/**
 * Asks the player to confirm a purchase: what the offer is and gives, and its
 * price in each currency against their balance now and after, or what they lack.
 * A small window: the band with its heading; the item's art in a slot rimmed
 * in its rarity beside its name and what it gives; then per currency a well
 * with the price in gold figures (a discount's old price struck before it)
 * and the balance now and after at its end, or, for a currency the player
 * lacks, Not enough and how much more in red; the quantity as `< n >` when
 * the game gives one; and in the foot band Cancel and a gold Buy that shows
 * the price, each with its key. The game decides whether it may be bought
 * and what it costs; the window reports confirm, cancel (Escape, pad B) and
 * quantity. Enter and pad A press the focused button, Cancel first. It is
 * content: the host that shows it owns modality and focus.
 *
 * Also known as: purchase confirmation, buy dialog, checkout, purchase prompt, transaction dialog, confirm purchase.
 */
export function ShopConfirm(props: ShopConfirmProps) {
  const tier = () => rarityOf(props.rarity);
  const first = () => props.prices[0];
  const heading = () => (props.title !== "" ? props.title : t("general.confirm.name"));
  const max = () => props.maxQuantity ?? 99;
  return (
    <Panel
      class={`@Layout.pane w-full max-w-pane-md max-h-full ${props.class ?? ""}`}
      variant="tight"
      icon="coin"
      title={heading()}
      busy={props.busy}
      footer={() => (
        <View class="flex-row items-center w-full gap-md">
          <Button size="lg" action="back" class="@Layout.action gap-2" label={t("general.confirm.cancel")} onPress={(e) => props.onCancel?.(e)}>
            <Text>{t("general.confirm.cancel")}</Text>
          </Button>
          <Button
            variant="primary"
            size="lg"
            action="confirm"
            class="@Layout.action.primary gap-2"
            disabled={!props.canBuy || props.busy}
            busy={props.busy}
            label={props.busy ? t("general.confirm.busy") : t("general.confirm.buy")}
            cost={!props.busy && props.prices.length === 1 ? first()?.amount : undefined}
            costIcon={first()?.icon}
            onPress={(e) => props.onConfirm?.(e)}
          >
            <Text>{props.busy ? t("general.confirm.busy") : t("general.confirm.buy")}</Text>
          </Button>
        </View>
      )}
    >
      <View class="@container/shop-confirm-body @Layout.fill w-full gap-md" onAction={{ back: (e) => props.onCancel?.(e) }}>
        <Scroll class="@Layout.viewport w-full mask-scroll-y" scrollbar={false} contentClass="w-full gap-md">
          <View class="flex-row items-center w-full gap-md">
            <View class="relative @Layout.content">
              <View class={`absolute -inset-md ${packClass("ShopConfirm", "glow", tier())}`} />
              <GameTile size="lg" icon={props.icon} rarity={tier()} label={props.name} />
            </View>
            <View class="@Layout.fill gap-xs">
              <Text class={`line-clamp-2 ${packClass("ShopConfirm", "name")}`}>{props.name}</Text>
              <Show when={props.detail}>
                <Text class={packClass("ShopConfirm", "detail")}>{props.detail}</Text>
              </Show>
            </View>
          </View>
          <View class={`w-full ${packClass("ShopConfirm", "rule")}`} role="separator" />
          <View class="w-full gap-sm" label={t("general.confirm.cost")}>
            <For each={props.prices} key={(p) => p.id}>
              {(p) => (
                <View class={`w-full flex-row flex-wrap items-center gap-md px-md py-sm ${packClass("ShopConfirm", "ledger")}`} data-short={p().short}>
                  <View class="flex-row items-center gap-sm" label={p().was ? t("general.shop.amountWas", { amount: p().amount, currency: p().label, was: p().was }) : t("general.shop.amount", { amount: p().amount, currency: p().label })}>
                    <Icon class="size-icon-xl" name={p().icon} />
                    <Show when={p().was}>
                      <Text class={`whitespace-nowrap ${packClass("ShopConfirm", "was")}`}>{p().was}</Text>
                    </Show>
                    <Text class={`whitespace-nowrap ${packClass("ShopConfirm", "price")}`} data-short={p().short}>{p().amount}</Text>
                  </View>
                  <View class="@Layout.fill" />
                  <Show when={p().short} fallback={
                    <Show when={p().balance || p().after}>
                      <View class="items-end gap-1" label={t("general.confirm.afterSaid", { currency: p().label, after: p().after })}>
                        <Text class={packClass("ShopConfirm", "balance-label")}>{t("general.confirm.balance")}</Text>
                        <View class="flex-row items-center gap-xs">
                          <Text class={packClass("ShopConfirm", "balance")}>{p().balance}</Text>
                          <Show when={p().after}>
                            <View class={`size-0 ${packClass("ShopConfirm", "arrow")}`} />
                            <Text class={packClass("ShopConfirm", "after")}>{p().after}</Text>
                          </Show>
                        </View>
                      </View>
                    </Show>
                  }>
                    <View class="items-end gap-1" label={p().missing ? t("general.confirm.missingSaid", { amount: p().missing, currency: p().label }) : t("general.confirm.shortOf", { currency: p().label })}>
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
          <Show when={props.quantity !== undefined}>
            <View class="flex-row items-center justify-center w-full gap-md" role="group" label={t("rpg.economy.quantity", { quantity: formatNumber(props.quantity ?? 1) })}>
              <Button size="md" label={t("rpg.economy.less")} disabled={(props.quantity ?? 1) <= 1 || props.busy} onPress={(e) => props.onQuantity?.(e, Math.max(1, (props.quantity ?? 1) - 1))}>
                <View class={`size-0 ${packClass("ShopConfirm", "step", "less")}`} />
              </Button>
              <Text class={`min-w-xl text-center ${packClass("ShopConfirm", "quantity")}`}>{`×${formatNumber(props.quantity ?? 1)}`}</Text>
              <Button size="md" label={t("rpg.economy.more")} disabled={(props.quantity ?? 1) >= max() || props.busy} onPress={(e) => props.onQuantity?.(e, Math.min(max(), (props.quantity ?? 1) + 1))}>
                <View class={`size-0 ${packClass("ShopConfirm", "step", "more")}`} />
              </Button>
            </View>
          </Show>
        </Scroll>
        <Show when={props.error}>
          <View class="w-full flex-row items-center gap-sm" role="alert" sound="error" cue="shake" cueKey={props.error}>
            <Icon class={`@Layout.content size-icon-lg ${packClass("ShopConfirm", "error-icon")}`} name="alert" />
            <Text class={`@Layout.fill ${packClass("ShopConfirm", "error")}`}>{props.error}</Text>
          </View>
        </Show>
        <Show when={!props.canBuy && !props.busy && props.reason}>
          <Text class={`text-center w-full ${packClass("ShopConfirm", "reason")}`} role="status">{props.reason}</Text>
        </Show>
      </View>
    </Panel>
  );
}

export const fixtures: Record<string, Partial<ShopConfirmProps>> = {
  default: { title: "", name: "Founder Bundle", icon: "crown", rarity: "legendary", detail: "3 exclusive items and 500 gems", prices: [{ id: "gems", icon: "gem", label: "Gems", amount: "700", was: "1,000", balance: "3,200", after: "2,500", short: false, missing: "" }], canBuy: true, reason: "", busy: false, error: "" },
  quantity: { title: "", name: "Healing Draught", icon: "potion", rarity: "uncommon", detail: "Restores 240 health", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "360", was: "", balance: "12,450", after: "12,090", short: false, missing: "" }], quantity: 3, maxQuantity: 20, canBuy: true, reason: "", busy: false, error: "" },
  disabled: { title: "", name: "Dragonscale Shield", icon: "shield", rarity: "legendary", detail: "A shield for the long roads", prices: [{ id: "gems", icon: "gem", label: "Gems", amount: "4,800", was: "", balance: "3,200", after: "", short: true, missing: "1,600" }, { id: "gold", icon: "coin", label: "Gold", amount: "10,000", was: "", balance: "12,450", after: "2,450", short: false, missing: "" }], canBuy: false, reason: "", busy: false, error: "" },
  refused: { title: "", name: "Vault Key", icon: "key", rarity: "rare", detail: "×1", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "5,000", was: "", balance: "12,450", after: "7,450", short: false, missing: "" }], canBuy: false, reason: "Requires level 40", busy: false, error: "" },
  loading: { title: "", name: "Potion Pack", icon: "potion", rarity: "uncommon", detail: "×10", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "1,200", was: "", balance: "12,450", after: "11,250", short: false, missing: "" }], canBuy: true, reason: "", busy: true, error: "" },
  error: { title: "", name: "Potion Pack", icon: "potion", rarity: "uncommon", detail: "×10", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "1,200", was: "", balance: "12,450", after: "11,250", short: false, missing: "" }], canBuy: true, reason: "", busy: false, error: "The purchase did not go through. Nothing was charged." },
  overflow: { title: "Confirm your purchase from the Wandering Merchant", name: "The Founder Bundle of the Far Eastern Reaches, Collector Edition", icon: "crown", rarity: "mythic", detail: "Three legendary items, five hundred gems and a title that everyone on the server will see", prices: [{ id: "gold", icon: "coin", label: "Gold", amount: "123,456,789", was: "200,000,000", balance: "1,234,567,890", after: "1,111,111,101", short: false, missing: "" }, { id: "tokens", icon: "star", label: "Tokens of the Eastern Treasury", amount: "99", was: "", balance: "12", after: "", short: true, missing: "87" }], canBuy: false, reason: "", busy: false, error: "" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { back: "Cancel", confirm: "Buy" } as const;
