import { For, Icon, Image, Scroll, Show, Text, View, createSignal, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { Spinner } from "../base/spinner";
import { Flourish } from "../hud/flourish";
import { BackpackTabs } from "./backpack";
import "./general.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

export interface ShopProps {
  /** Classes after the shop's own: it fills its parent by default; `@Layout.content` makes it hug its offers. */
  class?: string | undefined;
  /** The shop's heading; empty takes the group's (Shop). */
  title: string;
  /** A small line under the title naming the place (Store, a merchant's town); empty or omitted hides it. */
  kicker?: string;
  /** The store's rotation countdown as the game words it (Refreshes in 14h 22m), at the foot band's start; the game counts it down. Empty or omitted hides it. */
  refresh?: string;
  /** The player's balances in wells at the band's end, keyed rows of { id, icon, label, amount }: amount as the game formats it, popping as it changes; label the currency's name for a screen reader. Empty hides the wallet. */
  wallet: ReadonlyArray<{ id: string; icon: string; label: string; amount: string }>;
  /** The categories, keyed rows of { id, label, count }: count above 0 shows beside the label. Empty hides the tab bar. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** The id of the category shown, its tab chosen; the game passes that category's offers. */
  tab: string;
  /** The offers in the shown category, in the game's order, keyed rows of { id, name, icon, image, detail, rarity, badge, badgeTone, featured, soldOut, owned, affordable }: image a painted picture (og.load.texture) in place of the icon, 0 or omitted shows the icon; detail a line under the name, empty hides it; rarity common, uncommon, rare, epic, legendary or mythic frames the art (any other word is common); badge a tag as the game words it (−30%, New) on the art's corner, empty hides it, badgeTone success green and any other gold; featured spans two columns as a hero banner under a Featured kicker; soldOut, owned or affordable false refuse Buy and say Sold out, Owned or Not enough in words. Empty says Nothing for sale here right now. */
  offers: ReadonlyArray<{ id: string; name: string; icon: string; image?: Texture | 0; detail: string; rarity: string; badge: string; badgeTone: string; featured: boolean; soldOut: boolean; owned: boolean; affordable: boolean }>;
  /** Every offer's price, one row per currency, keyed rows of { id, offer, icon, label, amount, was, short }: offer the id of the offer it prices; amount as the game formats it beside the currency's icon; was an old price struck before it (empty none); label the currency's name for a screen reader; short marks a currency the player lacks (data-short). */
  prices: ReadonlyArray<{ id: string; offer: string; icon: string; label: string; amount: string; was: string; short: boolean }>;
  /** The purchases the game completed, keyed rows of { id, offer }: each new id plays the purchase flourish on that offer's art. Default []. */
  purchases?: ReadonlyArray<{ id: string; offer: string }>;
  /** The id of the offer ringed and focused when the shop opens (else the first offer); empty is none. Passed, it always wins: the game moves it (on buy or inspect). Omitted, the shop rings the offer the player last pressed. */
  selected?: string;
  /** The catalogue is on its way: a spinner stands in. Default false. */
  loading?: boolean;
  /** Why the catalogue could not load, as the game words it, in place of the offers; empty is none. Shows a Try again button. */
  error: string;
  /** Fires when the player presses Purchase, or the card of an offer they can buy; key is the offer's id. */
  onBuy?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses the card of an offer they cannot buy (owned, sold out or unaffordable), or of any offer when there is no onBuy; key is the offer's id. */
  onInspect?: (e: UiEvent, key?: string) => void;
  /** Fires when a category's tab is picked (by the player, or by an agent with no input event behind it); key is the category's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Try again under the error: the event only. */
  onRetry?: (e: UiEvent) => void;
  /** Fires on the next-category glyph beside the tabs, or the next-tab input (E, ], right bumper) while focus is in the tab bar: the event only; the game moves tab. */
  onTabNext?: (e: UiEvent) => void;
  /** Fires on the previous-category glyph beside the tabs, or the previous-tab input (Q, [, left bumper) while focus is in the tab bar: the event only; the game moves tab. */
  onTabPrev?: (e: UiEvent) => void;
}

/**
 * A shop for the player: their balances, the offers of the chosen category with
 * prices and what refuses a purchase, to buy or inspect, and when stock rotates.
 * A window: the band with the shop's name and the balances in wells, the
 * category tabs between the bumper keys in the strip, then a grid of offer
 * plates entering in turn (the art in a slot rimmed in its rarity with the
 * rarity's light and a tag on its corner, the name, the prices as gold
 * figures beside their currency icons, and a gold Purchase); featured offers
 * span two columns as hero banners. Owned, sold-out and unaffordable offers
 * say so in words; every offer can be pressed: one the player can buy
 * reports buy, any other inspect. The rotation clock sits in the foot band.
 *
 * Also known as: store, storefront, item shop, merchant, cash shop, marketplace.
 */
export function Shop(props: ShopProps) {
  const localSelected = createSignal("");
  const activeSelected = () => props.selected ?? localSelected();
  const name = () => (props.title !== "" ? props.title : t("general.shop.name"));

  return (
    <Panel
      class={`@Layout.fill w-full ${props.class ?? ""}`}
      variant="tight"
      icon="coin"
      title={name()}
      subtitle={props.kicker ?? ""}
      busy={props.loading}
      headerActions={props.wallet.length ? () => (
        <View class="flex-row flex-wrap items-center justify-end gap-sm" label={t("general.shop.wallet")}>
          <For each={props.wallet}>
            {(w) => (
              <View class={`@Layout.content ${packClass("Shop", "wallet")}`} label={t("general.shop.amount", { amount: w().amount, currency: w().label })}>
                <Icon class={`size-icon-lg ${packClass("Shop", "wallet-icon")}`} name={w().icon} />
                <Text class={`whitespace-nowrap ${packClass("Shop", "wallet-amount")}`} cue="pop" cueKey={w().amount}>{w().amount}</Text>
              </View>
            )}
          </For>
        </View>
      ) : undefined}
      strip={props.tabs.length ? () => (
        <BackpackTabs label={t("general.shop.tabs")} tabs={props.tabs} tab={props.tab} onChoosetab={props.onChoosetab} onTabPrev={props.onTabPrev} onTabNext={props.onTabNext} />
      ) : undefined}
      footer={props.refresh || props.offers.length ? () => (
        <>
          <Show when={props.refresh}>
            <View class="flex-row items-center gap-xs me-auto" role="timer" label={props.refresh}>
              <Icon class={`size-icon ${packClass("Shop", "refresh-icon")}`} name="hourglass" />
              <Text class={`whitespace-nowrap ${packClass("Shop", "refresh")}`}>{props.refresh}</Text>
            </View>
          </Show>
          <Show when={props.offers.length > 0 && !props.loading && props.error === ""}>
            <HintBar class="ms-auto" hints={[{ action: "confirm", label: t("general.shop.buy") }]} />
          </Show>
        </>
      ) : undefined}
    >
      <View class="@container/shop-body @Layout.fill w-full">
        <Show
          when={props.error === ""}
          fallback={
            <View class="@Layout.fill justify-center items-center w-full p-lg gap-md" role="alert">
              <Text class={`text-center ${packClass("Shop", "error")}`}>{props.error}</Text>
              <Button variant="primary" size="lg" onPress={(e) => props.onRetry?.(e)}>
                <Text>{t("general.shop.retry")}</Text>
              </Button>
            </View>
          }
        >
          <Show
            when={!props.loading}
            fallback={
              <View class="@Layout.fill justify-center items-center w-full p-lg" role="status">
                <Spinner size="lg" name={t("general.shop.loading")} />
              </View>
            }
          >
            <Show
              when={props.offers.length}
              fallback={
                <View class={`@Layout.fill justify-center items-center w-full p-lg ${packClass("Shop", "empty")}`} role="status">
                  <Text class={`text-center ${packClass("Shop", "empty-text")}`}>{t("general.shop.empty")}</Text>
                </View>
              }
            >
              <Scroll class="w-full @Layout.fill mask-scroll-y" contentClass="w-full pb-sm">
                <View
                  class={`${packClass("List", "cascade")} @Layout.grid grid-cols-4 @max-lg/shop-body:grid-cols-3 @max-md/shop-body:grid-cols-2 @max-xs/shop-body:grid-cols-1 auto-rows-auto items-stretch content-start w-full p-xs gap-md`}
                  role="grid"
                  label={name()}
                >
                  <For each={props.offers}>
                    {(o) => (
                      <ShopOffer
                        offer={o()}
                        prices={props.prices.filter((p) => p.offer === o().id)}
                        purchases={(props.purchases ?? []).filter((b) => b.offer === o().id)}
                        selected={o().id === activeSelected()}
                        autofocus={o().id === activeSelected() || (activeSelected() === "" && o().id === props.offers[0]?.id)}
                        onPress={(e, buyable) => {
                          localSelected.set(o().id);
                          if (buyable && props.onBuy) props.onBuy(e, o().id);
                          else props.onInspect?.(e, o().id);
                        }}
                        onBuy={(e) => props.onBuy?.(e, o().id)}
                      />
                    )}
                  </For>
                </View>
              </Scroll>
            </Show>
          </Show>
        </Show>
      </View>
    </Panel>
  );
}

type Offer = ShopProps["offers"][number];
type Price = ShopProps["prices"][number];

/** One offer: a plate with its art in a rarity-rimmed slot, its name, its prices and Purchase or the word that refuses it; a featured one is a two-column banner. */
function ShopOffer(props: {
  offer: Offer;
  prices: ReadonlyArray<Price>;
  purchases: ReadonlyArray<{ id: string; offer: string }>;
  selected: boolean;
  autofocus: boolean;
  onPress: (e: UiEvent, buyable: boolean) => void;
  onBuy: (e: UiEvent) => void;
}) {
  const o = () => props.offer;
  const buyable = () => !o().soldOut && !o().owned && o().affordable;
  const tier = () => (RARITIES.has(o().rarity) ? o().rarity : "common");
  const status = () => (o().soldOut ? t("general.shop.soldOut") : o().owned ? t("general.shop.owned") : t("general.shop.short"));
  const featured = () => o().featured;
  return (
    <View
      class={`${packClass("List", "item")} group/offer relative w-full min-w-0 data-featured:col-span-2 @max-xs/shop-body:data-featured:col-span-1 ${featured() ? "flex-row @max-md/shop-body:flex-col gap-lg" : "flex-col gap-sm"} ${packClass("Shop", "offer")}`}
      role="gridcell"
      tabIndex={0}
      autofocus={props.autofocus}
      selected={props.selected}
      label={buyable() ? o().name : t("general.shop.refused", { name: o().name, status: status() })}
      onPress={(e) => props.onPress(e, buyable())}
      data-featured={featured()}
      data-selected={props.selected}
    >
      <Flourish kind="purchase" shots={props.purchases} class={featured() ? "w-2/5 @max-md/shop-body:w-full @Layout.content" : "w-full"}>
        <View class={`relative justify-center items-center w-full overflow-hidden ${featured() ? "@Layout.fill min-h-3xl @max-md/shop-body:h-4xl" : "h-4xl"} ${packClass("Shop", "art", tier())}`}>
          <View class={`absolute inset-0 ${packClass("Shop", "glow", tier())}`} />
          <Show
            when={o().image}
            fallback={<Icon class={`${featured() ? "size-4xl @max-md/shop-body:size-xxl" : "size-xxl @max-reflow/shop-body:size-xl"} ${packClass("Shop", "picture", buyable() ? undefined : "refused")}`} name={o().icon} />}
          >
            <Image class={`absolute inset-0 size-full object-cover ${packClass("Shop", "picture", buyable() ? undefined : "refused")}`} src={o().image} />
          </Show>
          <Show when={o().badge}>
            <Text class={`absolute top-xs end-xs whitespace-nowrap ${packClass("Shop", "badge")}`} data-success={o().badgeTone === "success"}>{o().badge}</Text>
          </Show>
        </View>
      </Flourish>
      <View class={`@Layout.fill min-w-0 justify-between gap-sm ${featured() ? "py-xs" : ""}`}>
        <View class="w-full gap-xxs">
          <Show when={featured()}>
            <Text class={packClass("Shop", "featured")}>{t("general.shop.featured")}</Text>
          </Show>
          <Text class={`text-start ${featured() ? "line-clamp-2" : "line-clamp-1"} ${packClass("Shop", "name", featured() ? "featured" : undefined)}`} data-refused={!buyable()}>{o().name}</Text>
          <Show when={o().detail}>
            <Text class={`text-start ${featured() ? "line-clamp-3" : "line-clamp-2"} ${packClass("Shop", "detail")}`}>{o().detail}</Text>
          </Show>
        </View>
        <View class={`w-full ${packClass("Shop", "rule")}`} />
        <View class="flex-row flex-wrap items-center justify-between w-full gap-xs" label={t("general.shop.price")}>
          <View class="flex-row flex-wrap items-center min-w-0 gap-x-sm gap-y-xxs">
            <For each={props.prices}>
              {(p) => (
                <View class="flex-row flex-wrap items-center min-w-0 gap-xxs">
                  <Icon class={`@Layout.content ${featured() ? "size-icon-xl" : "size-icon-lg"}`} name={p().icon} />
                  <Show when={p().was}>
                    <Text class={`whitespace-nowrap ${packClass("Shop", "was")}`}>{p().was}</Text>
                  </Show>
                  <Text
                    class={`whitespace-nowrap ${packClass("Shop", "amount", featured() ? "featured" : undefined)}`}
                    data-short={p().short}
                    label={p().was ? t("general.shop.amountWas", { amount: p().amount, currency: p().label, was: p().was }) : t("general.shop.amount", { amount: p().amount, currency: p().label })}
                  >
                    {p().amount}
                  </Text>
                </View>
              )}
            </For>
          </View>
          <Show
            when={buyable()}
            fallback={
              <View class="@Layout.content flex-row items-center gap-xxs">
                <Show when={o().owned && !o().soldOut}>
                  <Icon class={`size-icon-xs ${packClass("Shop", "status-mark")}`} name="check" />
                </Show>
                <Text class={`whitespace-nowrap ${packClass("Shop", "status")}`} data-owned={o().owned && !o().soldOut} data-short={!o().soldOut && !o().owned}>{status()}</Text>
              </View>
            }
          >
            <Button variant="primary" size={featured() ? "lg" : "md"} class={featured() ? "px-xl" : ""} onPress={(e) => props.onBuy(e)}>
              <Text class="whitespace-nowrap">{t("general.shop.buy")}</Text>
            </Button>
          </Show>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ShopProps>> = {
  default: {
    title: "",
    kicker: "Store",
    refresh: "Refreshes in 14h 22m",
    wallet: [
      { id: "gold", icon: "coin", label: "Gold", amount: "12,450" },
      { id: "gems", icon: "gem", label: "Gems", amount: "3,200" },
    ],
    tabs: [
      { id: "featured", label: "Featured", count: 3 },
      { id: "items", label: "Items", count: 12 },
      { id: "looks", label: "Looks", count: 8 },
      { id: "bundles", label: "Bundles", count: 2 },
    ],
    tab: "featured",
    offers: [
      { id: "bundle", name: "Founder Bundle", icon: "crown", detail: "3 exclusive items, 500 bonus gems & seasonal cloak", rarity: "legendary", badge: "−30%", badgeTone: "", featured: true, soldOut: false, owned: false, affordable: true },
      { id: "potion", name: "Potion Pack", icon: "potion", detail: "×10", rarity: "uncommon", badge: "", badgeTone: "", featured: false, soldOut: false, owned: false, affordable: true },
      { id: "cape", name: "Ember Cape", icon: "fire", detail: "Look", rarity: "epic", badge: "New", badgeTone: "success", featured: false, soldOut: false, owned: true, affordable: true },
      { id: "key", name: "Vault Key", icon: "key", detail: "×1", rarity: "rare", badge: "", badgeTone: "", featured: false, soldOut: true, owned: false, affordable: true },
      { id: "shield", name: "Dragonscale Shield", icon: "shield", detail: "Shield", rarity: "legendary", badge: "", badgeTone: "", featured: false, soldOut: false, owned: false, affordable: false },
      { id: "map", name: "Map of the Reaches", icon: "map", detail: "Reveals the east", rarity: "common", badge: "", badgeTone: "", featured: false, soldOut: false, owned: false, affordable: true },
      { id: "band", name: "Moonlit Band", icon: "gem", detail: "Ring · +4 Intellect", rarity: "rare", badge: "", badgeTone: "", featured: false, soldOut: false, owned: false, affordable: true },
    ],
    prices: [
      { id: "bundle-gems", offer: "bundle", icon: "gem", label: "Gems", amount: "700", was: "1,000", short: false },
      { id: "potion-gold", offer: "potion", icon: "coin", label: "Gold", amount: "1,200", was: "", short: false },
      { id: "potion-gems", offer: "potion", icon: "gem", label: "Gems", amount: "40", was: "", short: false },
      { id: "cape-gems", offer: "cape", icon: "gem", label: "Gems", amount: "250", was: "", short: false },
      { id: "key-gold", offer: "key", icon: "coin", label: "Gold", amount: "5,000", was: "", short: false },
      { id: "shield-gems", offer: "shield", icon: "gem", label: "Gems", amount: "4,800", was: "", short: true },
      { id: "map-gold", offer: "map", icon: "coin", label: "Gold", amount: "800", was: "", short: false },
      { id: "band-gold", offer: "band", icon: "coin", label: "Gold", amount: "3,250", was: "", short: false },
    ],
    selected: "bundle",
    loading: false,
    error: "",
  },
  purchased: { purchases: [{ id: "1", offer: "potion" }] },
  empty: { title: "", wallet: [{ id: "gold", icon: "coin", label: "Gold", amount: "0" }], tabs: [{ id: "items", label: "Items", count: 0 }], tab: "items", offers: [], prices: [], selected: "", loading: false, error: "", kicker: "" },
  loading: { title: "", wallet: [], tabs: [], tab: "", offers: [], prices: [], selected: "", loading: true, error: "", kicker: "" },
  error: { title: "", wallet: [], tabs: [], tab: "", offers: [], prices: [], selected: "", loading: false, error: "The shop could not be reached.", kicker: "" },
  overflow: {
    title: "The Wandering Merchant of the Far Eastern Reaches",
    refresh: "Rotates in 2h 05m",
    wallet: [
      { id: "gold", icon: "coin", label: "Gold", amount: "1,234,567,890" },
      { id: "gems", icon: "gem", label: "Gems", amount: "99,999" },
      { id: "tokens", icon: "star", label: "Tokens", amount: "12" },
    ],
    tabs: [
      { id: "a", label: "Featured", count: 0 },
      { id: "b", label: "Consumables", count: 0 },
      { id: "c", label: "Equipment", count: 0 },
      { id: "d", label: "Cosmetics", count: 0 },
      { id: "e", label: "Bundles", count: 0 },
      { id: "f", label: "Seasonal", count: 0 },
    ],
    tab: "b",
    offers: [
      { id: "o1", name: "An Extraordinarily Long Offer Name That Must Wrap", icon: "potion", detail: "×10 with a long detail line", badge: "Limited time", featured: false, soldOut: false, owned: false, affordable: true, rarity: "rare", badgeTone: "" },
      { id: "o2", name: "Potion", icon: "potion", detail: "×1", badge: "", featured: false, soldOut: false, owned: false, affordable: false, rarity: "common", badgeTone: "" },
      { id: "o3", name: "Elixir", icon: "drop", detail: "×5", badge: "", featured: false, soldOut: false, owned: false, affordable: true, rarity: "uncommon", badgeTone: "" },
      { id: "o4", name: "Bomb", icon: "bomb", detail: "×3", badge: "", featured: false, soldOut: true, owned: false, affordable: true, rarity: "epic", badgeTone: "" },
      { id: "o5", name: "Apple", icon: "apple", detail: "×20", badge: "", featured: false, soldOut: false, owned: false, affordable: true, rarity: "rare", badgeTone: "" },
      { id: "o6", name: "Leaf", icon: "leaf", detail: "×8", badge: "", featured: false, soldOut: false, owned: false, affordable: true, rarity: "common", badgeTone: "" },
      { id: "o7", name: "Bolt", icon: "bolt", detail: "×2", badge: "", featured: false, soldOut: false, owned: false, affordable: true, rarity: "uncommon", badgeTone: "" },
      { id: "o8", name: "Shield", icon: "shield", detail: "×1", badge: "", featured: false, soldOut: false, owned: false, affordable: true, rarity: "epic", badgeTone: "" },
    ],
    prices: [
      { id: "p1a", offer: "o1", icon: "coin", label: "Gold", amount: "123,456,789", was: "200,000,000", short: false },
      { id: "p1b", offer: "o1", icon: "gem", label: "Gems", amount: "9,999", was: "", short: false },
      { id: "p1c", offer: "o1", icon: "star", label: "Tokens", amount: "12", was: "", short: false },
      { id: "p2", offer: "o2", icon: "star", label: "Tokens", amount: "99", was: "", short: true },
      { id: "p3", offer: "o3", icon: "coin", label: "Gold", amount: "800", was: "", short: false },
      { id: "p4", offer: "o4", icon: "coin", label: "Gold", amount: "300", was: "", short: false },
      { id: "p5", offer: "o5", icon: "coin", label: "Gold", amount: "40", was: "", short: false },
      { id: "p6", offer: "o6", icon: "coin", label: "Gold", amount: "90", was: "", short: false },
      { id: "p7", offer: "o7", icon: "gem", label: "Gems", amount: "15", was: "", short: false },
      { id: "p8", offer: "o8", icon: "coin", label: "Gold", amount: "2,000", was: "", short: false },
    ],
    selected: "o3",
    loading: false,
    error: "",
    kicker: "The Far Eastern Reaches Trading Company",
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { tabPrev: "Previous category", tabNext: "Next category" } as const;
