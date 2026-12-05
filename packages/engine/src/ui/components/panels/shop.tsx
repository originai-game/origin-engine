import { For, Icon, Image, Scroll, Show, Text, View, apiEvent, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { InputGlyph } from "../../controls/input-glyph";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import { Flourish } from "../hud/flourish";
import "./general.en.strings.ts";
import "../../controls/tabs.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

export interface ShopProps {
  /** Classes after the shop's own: it fills its parent by default; `@Layout.content` makes it hug its offers. */
  class?: string | undefined;
  /** The shop's heading; empty takes the group's (Shop). */
  title: string;
  /** A small line over the title naming the place (Store, a merchant's town); empty or omitted hides it. */
  kicker?: string;
  /** The store's rotation countdown as the game words it (Refreshes in 14h 22m); the game counts it down. Empty or omitted hides it. */
  refresh?: string;
  /** The player's balances shown in the band, keyed rows of { id, icon, label, amount }: amount as the game formats it, popping as it changes; label the currency's name for a screen reader. Empty hides the wallet. */
  wallet: ReadonlyArray<{ id: string; icon: string; label: string; amount: string }>;
  /** The categories, keyed rows of { id, label, count }: count above 0 shows beside the label. Empty hides the tab bar. */
  tabs: ReadonlyArray<{ id: string; label: string; count: number }>;
  /** The id of the category shown, its tab chosen; the game passes that category's offers. */
  tab: string;
  /** The offers in the shown category, in the game's order, keyed rows of { id, name, icon, image, detail, rarity, badge, badgeTone, featured, soldOut, owned, affordable }: image a painted picture (og.load.texture) in place of the icon, 0 or omitted shows the icon; detail a line under the name, empty hides it; rarity common, uncommon, rare, epic, legendary or mythic frames the art (any other word is common); badge a tag as the game words it (−30%, New), empty hides it, badgeTone success green and any other gold; featured spans two columns as a hero banner; soldOut, owned or affordable false refuse Buy and say Sold out, Owned or Not enough. Empty says Nothing for sale here right now. */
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
 * A storefront: the title with the rotation clock and the wallet's large
 * rolling balances, category tabs, then a grid of offer cards entering in
 * turn: tall rarity-framed art with the rarity's light, the name in the
 * display face, big prices with their currency icons and a gold Buy;
 * featured offers span two columns as hero banners. Owned, sold-out and
 * unaffordable offers say so; every offer can be pressed: one the player
 * can buy reports buy, any other inspect.
 *
 * Also known as: store, storefront, item shop, merchant, cash shop, marketplace.
 */
export function Shop(props: ShopProps) {
  const world = useWorld();
  const localSelected = createSignal("");
  const activeSelected = () => props.selected ?? localSelected();

  return (
    <View
      class={`@container/shop-body @Layout.fill w-full gap-sm ${packClass("Shop", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title !== "" ? props.title : t("general.shop.name")}
      busy={props.loading}
    >
      <View class={`flex-row flex-wrap items-end min-h-control ${packClass("Shop", "header")} w-full py-xs px-lg gap-md`}>
        <View class="@Layout.viewport w-action gap-xxs @max-reflow/shop-body:@Layout.break">
          <Show when={props.kicker}>
            <Text class={`${packClass("Shop", "kicker")} whitespace-nowrap text-ellipsis overflow-hidden`}>
              {props.kicker}
            </Text>
          </Show>
          <Text class={`${packClass("Shop", "title")} line-clamp-2 overflow-hidden`}>
            {props.title !== "" ? props.title : t("general.shop.name")}
          </Text>
        </View>
        <View class="flex-row flex-wrap items-center justify-end max-w-full gap-xs @max-reflow/shop-body:justify-start">
          <Show when={props.refresh}>
            <View class={`flex-row items-center gap-xs ${packClass("Chip", "frame")}`} role="timer" label={props.refresh}>
              <Icon class="size-icon" name="hourglass" />
              <Text class={`whitespace-nowrap ${packClass("Shop", "refresh")}`}>
                {props.refresh}
              </Text>
            </View>
          </Show>
          <Show when={props.wallet.length}>
            <View class="flex-row flex-wrap items-center justify-end max-w-full p-0 gap-xs @max-reflow/shop-body:justify-start" label={t("general.shop.wallet")}>
              <For each={props.wallet}>
                {(w) => (
                  <View
                    class={`flex-row items-center max-w-full gap-xs ${packClass("Chip", "frame")}`}
                    label={t("general.shop.amount", { amount: w().amount, currency: w().label })}
                  >
                    <Icon class={`size-icon-xl ${packClass("Shop", "wallet-icon")}`} name={w().icon} />
                    <Text class={`${packClass("Shop", "wallet-amount")} whitespace-nowrap ${packClass("Count", "roll")}`} cue="pop" cueKey={w().amount}>
                      {w().amount}
                    </Text>
                  </View>
                )}
              </For>
            </View>
          </Show>
        </View>
      </View>

      <Show when={props.tabs.length}>
        <View class="flex-row items-center w-full gap-sm" onAction={{ tabNext: (e) => props.onTabNext?.(e), tabPrev: (e) => props.onTabPrev?.(e) }}>
          <View role="button" tabIndex={-1} label={t("control.tabs.previous")} class={`@Layout.content ${packClass("Tab", "bumper")}`} onPress={(e) => props.onTabPrev?.(e)}>
            <InputGlyph action="tabPrev" size="lg" />
          </View>
          <View class="@Layout.fill">
            <Tabs scrollable bumpers={false} label={t("general.shop.tabs")} value={props.tab} onValueChange={(v, d) => props.onChoosetab?.(d.event ?? apiEvent(world, "select"), v)}>
              <For each={props.tabs} key={(c) => c.id}>
                {(c) => (
                  <Tab class="@Layout.content px-sm gap-xs" value={c().id}>
                    <Text class="whitespace-nowrap">{c().label}</Text>
                    <Show when={c().count > 0}>
                      <Text class={packClass("Tab", "count")}>{formatNumber(c().count)}</Text>
                    </Show>
                  </Tab>
                )}
              </For>
            </Tabs>
          </View>
          <View role="button" tabIndex={-1} label={t("control.tabs.next")} class={`@Layout.content ${packClass("Tab", "bumper")}`} onPress={(e) => props.onTabNext?.(e)}>
            <InputGlyph action="tabNext" size="lg" />
          </View>
        </View>
      </Show>

      <Show
        when={props.error !== ""}
        fallback={
          <Show
            when={props.loading}
            fallback={
              <Show
                when={props.offers.length}
                fallback={
                  <View class="@Layout.fill justify-center items-center w-full p-lg" role="status">
                    <EmptyState icon="bag" title={t("general.shop.empty")} />
                  </View>
                }
              >
                <Scroll class="w-full @Layout.fill mask-scroll-y" contentClass="w-full gap-sm pb-sm">
                  <View
                    class={`${packClass("List", "cascade")} @Layout.grid grid-cols-4 @max-lg/shop-body:grid-cols-3 @max-md/shop-body:grid-cols-2 @max-xs/shop-body:grid-cols-1 auto-rows-auto items-stretch content-start w-full p-xs gap-md`}
                    role="grid"
                    label={props.title !== "" ? props.title : t("general.shop.name")}
                  >
                    <For each={props.offers}>
                      {(o) => {
                        const buyable = () => !o().soldOut && !o().owned && o().affordable;
                        const tier = () => (RARITIES.has(o().rarity) ? o().rarity : "common");
                        const offerPrices = () => props.prices.filter((p) => p.offer === o().id);
                        const isSelected = () => o().id === activeSelected();

                        const handleOfferPress = (e: UiEvent) => {
                          localSelected.set(o().id);
                          if (buyable() && props.onBuy) {
                            props.onBuy(e, o().id);
                          } else if (props.onInspect) {
                            props.onInspect(e, o().id);
                          } else if (props.onBuy && buyable()) {
                            props.onBuy(e, o().id);
                          }
                        };

                        return (
                          <View
                            class={`${packClass("List", "item")} group/offer relative flex-col w-full min-w-0 data-featured:col-span-2 @max-xs/shop-body:data-featured:col-span-1 ${packClass("Shop", "offer")} focus-visible:@Focus.ring ${packClass("Shop", "offer-hover", buyable() ? "buyable" : undefined)} ${packClass("Plate", "frame", "tight")}`}
                            role="gridcell"
                            tabIndex={0}
                            // The shop opens on its selected offer (else its first), not on the bar above it.
                            autofocus={isSelected() || (activeSelected() === "" && o().id === props.offers[0]?.id)}
                            selected={isSelected()}
                            label={
                              buyable()
                                ? o().name
                                : t("general.shop.refused", {
                                    name: o().name,
                                    status: o().soldOut ? t("general.shop.soldOut") : o().owned ? t("general.shop.owned") : t("general.shop.short"),
                                  })
                            }
                            onPress={handleOfferPress}
                            data-sold-out={o().soldOut}
                            data-owned={o().owned}
                            data-affordable={o().affordable}
                            data-featured={o().featured}
                            data-refused={!buyable()}
                            data-selected={isSelected()}
                            data-tier-common={tier() === "common"}
                            data-tier-uncommon={tier() === "uncommon"}
                            data-tier-rare={tier() === "rare"}
                            data-tier-epic={tier() === "epic"}
                            data-tier-legendary={tier() === "legendary"}
                            data-tier-mythic={tier() === "mythic"}
                          >
                            <Show
                              when={o().featured}
                              fallback={
                                <View class="flex-col justify-between w-full gap-sm">
                                  <Flourish kind="purchase" shots={(props.purchases ?? []).filter((b) => b.offer === o().id)} class="w-full">
                                    <View
                                      class={`relative justify-center items-center w-full h-4xl ${packClass("Shop", "offer-art")} overflow-hidden ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}
                                    >
                                      <View class={`absolute ${packClass("Shop", "offer-glow")} inset-0`} />
                                      <Show
                                        when={o().image}
                                        fallback={
                                          <Icon
                                            class={`size-xxl @max-reflow/shop-body:size-xl ${packClass("Shop", "offer-picture", buyable() ? undefined : "refused")}`}
                                            name={o().icon}
                                          />
                                        }
                                      >
                                        <Image
                                          class={`absolute inset-0 size-full object-cover ${packClass("Shop", "offer-picture", buyable() ? undefined : "refused")}`}
                                          src={o().image}
                                        />
                                      </Show>
                                    </View>
                                  </Flourish>
                                  <Show when={o().badge}>
                                    <Badge
                                      tone={o().badgeTone === "success" ? "success" : "gold"}
                                      variant="solid"
                                      class={`absolute top-sm end-sm ${packClass("Shop", "offer-badge")}`}
                                    >
                                      <Text class="whitespace-nowrap">{o().badge}</Text>
                                    </Badge>
                                  </Show>
                                  <View class="w-full gap-xxs">
                                    <Text class={`${packClass("Shop", "offer-name")} text-start line-clamp-1`}>
                                      {o().name}
                                    </Text>
                                    <Show when={o().detail}>
                                      <Text class={`${packClass("Shop", "offer-detail")} text-start line-clamp-2`}>
                                        {o().detail}
                                      </Text>
                                    </Show>
                                  </View>
                                  <View
                                    class={`flex-row flex-wrap items-center justify-between w-full mt-auto pt-xs ${packClass("Shop", "price-row")} gap-xs`}
                                    label={t("general.shop.price")}
                                  >
                                    <View class="flex-row flex-wrap items-center gap-x-sm gap-y-xxs">
                                      <For each={offerPrices()}>
                                        {(p) => (
                                          <View class={`flex-row items-center ${packClass("Shop", "price")} gap-xxs`} data-short={p().short}>
                                            <Icon class="size-icon-lg @Layout.content" name={p().icon} />
                                            <Show when={p().was}>
                                              <Text class={`${packClass("Shop", "was")} whitespace-nowrap`}>
                                                {p().was}
                                              </Text>
                                            </Show>
                                            <Text
                                              class={`${packClass("Shop", "amount")} whitespace-nowrap`}
                                              label={
                                                p().was
                                                  ? t("general.shop.amountWas", { amount: p().amount, currency: p().label, was: p().was })
                                                  : t("general.shop.amount", { amount: p().amount, currency: p().label })
                                              }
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
                                        <>
                                          <Show when={o().soldOut}>
                                            <Badge tone="neutral" variant="soft" class="@Layout.content whitespace-nowrap">
                                              <Text class="whitespace-nowrap">{t("general.shop.soldOut")}</Text>
                                            </Badge>
                                          </Show>
                                          <Show when={o().owned && !o().soldOut}>
                                            <Badge tone="success" variant="solid" class="@Layout.content whitespace-nowrap">
                                              <Icon class="size-icon-xxs" name="check" />
                                              <Text class="whitespace-nowrap">{t("general.shop.owned")}</Text>
                                            </Badge>
                                          </Show>
                                          <Show when={!o().affordable && !o().soldOut && !o().owned}>
                                            <Badge tone="danger" variant="solid" class="@Layout.content whitespace-nowrap">
                                              <Text class="whitespace-nowrap">{t("general.shop.short")}</Text>
                                            </Badge>
                                          </Show>
                                        </>
                                      }
                                    >
                                      <Button
                                        variant="primary"
                                        size="md"
                                        onPress={(e) => props.onBuy?.(e, o().id)}
                                      >
                                        <Text class="whitespace-nowrap font-bold">{t("general.shop.buy")}</Text>
                                      </Button>
                                    </Show>
                                  </View>
                                </View>
                              }
                            >
                              <View class="@Layout.fill flex-row @max-md/shop-body:flex-col w-full gap-lg p-xs items-stretch">
                                <Flourish kind="purchase" shots={(props.purchases ?? []).filter((b) => b.offer === o().id)} class="w-2/5 @max-md/shop-body:w-full @Layout.content">
                                  <View
                                    class={`relative @Layout.fill justify-center items-center w-full min-h-3xl @max-md/shop-body:h-4xl ${packClass("Shop", "offer-art")} overflow-hidden ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}
                                  >
                                    <View class={`absolute ${packClass("Shop", "offer-glow")} inset-0`} />
                                    <Show
                                      when={o().image}
                                      fallback={
                                        <Icon
                                          class={`size-4xl @max-md/shop-body:size-xxl ${packClass("Shop", "offer-picture", buyable() ? undefined : "refused")}`}
                                          name={o().icon}
                                        />
                                      }
                                    >
                                      <Image
                                        class={`absolute inset-0 size-full object-cover ${packClass("Shop", "offer-picture", buyable() ? undefined : "refused")}`}
                                        src={o().image}
                                      />
                                    </Show>
                                  </View>
                                </Flourish>

                                <View class="@Layout.fill min-w-0 flex-col justify-between gap-sm py-xs">
                                  <View class="gap-xs">
                                    <View class="flex-row flex-wrap items-center gap-xs">
                                      <Badge tone="accent" variant="solid">
                                        <Text class="whitespace-nowrap">{t("general.shop.featured")}</Text>
                                      </Badge>
                                      <Show when={o().badge}>
                                        <Badge tone={o().badgeTone === "success" ? "success" : "gold"} variant="solid">
                                          <Text class="whitespace-nowrap">{o().badge}</Text>
                                        </Badge>
                                      </Show>
                                    </View>
                                    <Text class={`text-start line-clamp-2 ${packClass("Shop", "featured-name")}`}>
                                      {o().name}
                                    </Text>
                                    <Show when={o().detail}>
                                      <Text class={`${packClass("Shop", "offer-detail")} text-start line-clamp-3`}>
                                        {o().detail}
                                      </Text>
                                    </Show>
                                  </View>

                                  <View
                                    class={`flex-row flex-wrap items-center justify-between w-full pt-sm ${packClass("Shop", "price-row")} gap-sm`}
                                    label={t("general.shop.price")}
                                  >
                                    <View class="flex-row flex-wrap items-center gap-x-md gap-y-xxs">
                                      <For each={offerPrices()}>
                                        {(p) => (
                                          <View class={`flex-row items-center ${packClass("Shop", "price")} gap-xs`} data-short={p().short}>
                                            <Icon class="size-icon-xl @Layout.content" name={p().icon} />
                                            <Show when={p().was}>
                                              <Text class={`${packClass("Shop", "was")} whitespace-nowrap`}>
                                                {p().was}
                                              </Text>
                                            </Show>
                                            <Text
                                              class={`${packClass("Shop", "amount", "featured")} whitespace-nowrap`}
                                              label={
                                                p().was
                                                  ? t("general.shop.amountWas", { amount: p().amount, currency: p().label, was: p().was })
                                                  : t("general.shop.amount", { amount: p().amount, currency: p().label })
                                              }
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
                                        <Badge
                                          tone={o().owned && !o().soldOut ? "success" : o().soldOut ? "neutral" : "danger"}
                                          variant={o().soldOut ? "soft" : "solid"}
                                          class="@Layout.content whitespace-nowrap"
                                        >
                                          <Show when={o().owned && !o().soldOut}>
                                            <Icon class="size-icon-xxs" name="check" />
                                          </Show>
                                          <Text class="whitespace-nowrap">
                                            {o().soldOut
                                              ? t("general.shop.soldOut")
                                              : o().owned
                                                ? t("general.shop.owned")
                                                : t("general.shop.short")}
                                          </Text>
                                        </Badge>
                                      }
                                    >
                                      <Button
                                        variant="primary"
                                        size="lg"
                                        class="px-xl"
                                        onPress={(e) => props.onBuy?.(e, o().id)}
                                      >
                                        <Text class="whitespace-nowrap font-bold">{t("general.shop.buy")}</Text>
                                      </Button>
                                    </Show>
                                  </View>
                                </View>
                              </View>
                            </Show>

                            <Show when={isSelected()}>
                              <View class={`absolute pointer-events-none inset-0 ${packClass("Shop", "selected-ring")}`} />
                            </Show>
                          </View>
                        );
                      }}
                    </For>
                  </View>
                </Scroll>
              </Show>
            }
          >
            <View class="@Layout.fill justify-center items-center w-full p-lg gap-sm" role="status">
              <Spinner size="lg" name={t("general.shop.loading")} />
            </View>
          </Show>
        }
      >
        <View class="@Layout.fill justify-center items-center w-full p-lg gap-sm" role="alert">
          <Icon class={`size-xxl ${packClass("Shop", "error-icon")}`} name="alert" />
          <Text class={`text-center ${packClass("Shop", "error")}`}>{props.error}</Text>
          <Button variant="primary" size="lg" onPress={(e) => props.onRetry?.(e)}>
            <Text>{t("general.shop.retry")}</Text>
          </Button>
        </View>
      </Show>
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
