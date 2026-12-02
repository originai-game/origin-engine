import { For, Icon, Scroll, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph ${packClass("RpgCrafting", "key-cap")}`;

export interface RpgCraftingProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The station name; empty uses Crafting. */
  title?: string;
  /** Keyed { id, name, icon, description, canCraft, reason, rarity, held } recipes. Uncraftable recipes remain selectable for inspection; reason explains the restriction. rarity (common … mythic, empty common) colours the row's edge, the socket and the name; held, how many of the result the player has as the game words it, is shown under the result (empty hides it). Default []. */
  recipes?: ReadonlyArray<{ id: string; name: string; icon: string; description: string; canCraft: boolean; reason: string; rarity: string; held: string }>;
  /** The selected recipe id, or empty for selection guidance. Clear the selection when removing its recipe. */
  selected?: string;
  /** Requirements for the selected recipe and quantity: keyed { id, name, quantity, sufficient }. The game formats quantity (2 / 3) and computes sufficiency. Default []. */
  ingredients?: ReadonlyArray<{ id: string; name: string; quantity: string; sufficient: boolean }>;
  /** The game-owned batch size. Increase/decrease intents carry the selected recipe id; the game validates and updates it. Default 1. */
  quantity?: number;
  /** The game permits a larger batch. Default false. */
  canIncrease?: boolean;
  /** The game permits a smaller batch. Default false. */
  canDecrease?: boolean;
  /** The complete batch cost as the game words it; empty hides it. */
  cost?: string;
  /** Recipe data is loading; existing recipes remain visible but inactive. Default false. */
  loading?: boolean;
  /** A craft is in progress; selection, quantities and crafting are inactive. Default false. */
  busy?: boolean;
  /** The game's failure message; empty hides it without discarding the selection. */
  error?: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The craft event, with the row's key where it comes from a row. */
  onCraft?: (e: UiEvent, key?: string) => void;
  /** The decrease event, with the row's key where it comes from a row. */
  onDecrease?: (e: UiEvent, key?: string) => void;
  /** The increase event, with the row's key where it comes from a row. */
  onIncrease?: (e: UiEvent, key?: string) => void;
}

/**
 * A crafting station: a band with the station's name, the recipes as rows
 * (the result's icon in a socket, its rarity on the row's edge and in its
 * name, why it cannot be made in words), and beside them (under them when
 * narrow) the selected recipe: its art large over a glow of its rarity,
 * what it does and how many the player holds, the ingredients as have /
 * need with a short one marked in words, the batch stepper with the cost,
 * and Craft. The game decides every requirement; the panel reports choose,
 * increase, decrease and craft, each with the recipe's key.
 *
 * The hero wears a linear wash of the rarity's colour.
 */
export function RpgCrafting(props: RpgCraftingProps) {
  return (
    <View class={`@container/crafting-body @Layout.fill w-full gap-3 ${packClass("RpgCrafting", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title || t("rpg.craft.title")} busy={(props.loading ?? false) || (props.busy ?? false)}>
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("RpgCrafting", "sheen")} pointer-events-none`} />
      <View class={`min-h-control ${packClass("RpgCrafting", "header")} w-full py-1 px-4 gap-0.5`}>
        <Text class={`${packClass("RpgCrafting", "kicker")} whitespace-nowrap`}>
          {t("rpg.craft.title")}
        </Text>
        <Text class={`${packClass("RpgCrafting", "title")}`}>
          {props.title || t("rpg.craft.title")}
        </Text>
      </View>
      <Show when={props.error}>
        <Text class={`${packClass("RpgCrafting", "error")} py-1 px-2`} role="alert">
          {props.error}
        </Text>
      </Show>
      <Show when={(props.loading ?? false) || (props.busy ?? false)}>
        <View class={`flex-row items-center p-2 gap-2 ${packClass("Well", "frame")}`} role="status">
          <Spinner name={(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
          <Text class="">{(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
        </View>
      </Show>
      <Show when={(props.recipes ?? []).length} fallback={
          <Show when={!(props.loading ?? false)}>
            <EmptyState icon="gear" title={t("rpg.craft.empty")} />
          </Show>
      }>
        <View class="@Layout.fill @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)] gap-x-4 gap-y-3 w-full @max-reflow/crafting-body:flex @max-reflow/crafting-body:flex-col">
          <Scroll class={`@Layout.fill mask-scroll-y @max-reflow/crafting-body:@Layout.pane @max-reflow/crafting-body:max-h-2/5`} contentClass={`gap-1.5 ${packClass("List", "cascade")}`} role="listbox" label={t("rpg.craft.title")}>
            <For each={(props.recipes ?? [])} key={(recipe) => recipe.id}>
              {(recipe) => {
                const tier = () => rarityOf(recipe().rarity);
                return (
                <View class={`flex-row items-center justify-start gap-1 group/row relative ${packClass("RpgCrafting", "recipe")} w-full min-h-control pe-2 ps-3 py-1 ${recipe().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")} ${packClass("RpgCrafting", "recipe-state")}`} role="option" selected={recipe().id === props.selected} disabled={(props.loading ?? false) || (props.busy ?? false)} onPress={(e) => props.onChoose?.(e, recipe().id)} data-not-can={!(recipe().canCraft)} data-selected={recipe().id === props.selected} data-tier-uncommon={tier() === "uncommon"} data-tier-rare={tier() === "rare"} data-tier-epic={tier() === "epic"} data-tier-legendary={tier() === "legendary"} data-tier-mythic={tier() === "mythic"}>
                  {/* The rarity's leading edge, inside the frame, which is the row's edge. */}
                  <View class={`absolute start-0 inset-y-xs w-indicator hidden group-data-tier-uncommon/row:block ${packClass("RpgCrafting", "tier-rail")} group-data-tier-rare/row:block group-data-tier-epic/row:block group-data-tier-legendary/row:block group-data-tier-mythic/row:block`} />
                  <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgCrafting", "indicator")} hidden group-data-selected/row:block`} />
                  <View class={`flex-row items-center w-full gap-2`}>
                    <View class={`justify-center items-center size-control @Layout.content ${packClass("RpgCrafting", "icon-well")} ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                      <Icon class={`size-icon-lg ${packClass("RpgCrafting", "icon")}`} name={recipe().icon} />
                    </View>
                    <View class="items-start text-start gap-0.5 @Layout.text">
                      <Text class={`${packClass("RpgCrafting", "name")}`}>
                        {recipe().name}
                      </Text>
                      <Show when={!recipe().canCraft}>
                        <Text class={`${packClass("RpgCrafting", "reason")}`}>
                          {recipe().reason || t("rpg.economy.unavailable")}
                        </Text>
                      </Show>
                    </View>
                  </View>
                </View>
                );
              }}
            </For>
          </Scroll>
          <Show when={!props.selected}>
            <EmptyState icon="gear" title={t("rpg.craft.choose")} />
          </Show>
          <For each={(props.recipes ?? [])} key={(recipe) => recipe.id}>
            {(recipe) => (
            <Show when={recipe().id === props.selected}>
              <View class={`group/tier gap-0 @max-reflow/crafting-body:@Layout.fill ${packClass("RpgCrafting", "hero")}`} label={recipe().name} data-tier-uncommon={rarityOf(recipe().rarity) === "uncommon"} data-tier-rare={rarityOf(recipe().rarity) === "rare"} data-tier-epic={rarityOf(recipe().rarity) === "epic"} data-tier-legendary={rarityOf(recipe().rarity) === "legendary"} data-tier-mythic={rarityOf(recipe().rarity) === "mythic"}>
                <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-3">
                  <View class={`items-center justify-center h-art relative overflow-hidden ${packClass("Well", "frame")}`}>
                    <View class={`absolute inset-0 ${packClass("RpgCrafting", "hero-glow")}`} />
                    <Icon class="relative size-icon-art" name={recipe().icon} />
                  </View>
                  <View class={`gap-0.5`}>
                    <Text class={packClass("RpgCrafting", "hero-name")}>{recipe().name}</Text>
                    <Show when={recipe().description}>
                      <Text class={`${packClass("RpgCrafting", "description")}`}>
                        {recipe().description}
                      </Text>
                    </Show>
                    <Show when={recipe().held}>
                      <Badge tone="neutral" variant="soft" class={`self-start mt-1 ${packClass("RpgCrafting", "held")}`}>
                        {recipe().held}
                      </Badge>
                    </Show>
                  </View>
                  <Show when={(props.ingredients ?? []).length}>
                    <View class="gap-1">
                      <Text class={`${packClass("RpgCrafting", "section")} whitespace-nowrap`}>
                        {t("rpg.craft.ingredients")}
                      </Text>
                      <View class={`@Layout.grid grid-cols-fill-card p-0 gap-1.5`}>
                        <For each={(props.ingredients ?? [])} key={(ingredient) => ingredient.id}>
                          {(ingredient) => (
                          <View class={`group/ingredient py-1.5 px-2.5 gap-0.5 ${packClass("Well", "frame")} ${packClass("RpgCrafting", "ingredient-row")}`} data-not-sufficient={!(ingredient().sufficient)}>
                            <Text class={`${packClass("RpgCrafting", "ingredient")}`}>
                              {ingredient().name}
                            </Text>
                            <Text class={`${packClass("RpgCrafting", "quantity")} whitespace-nowrap`}>
                              {ingredient().quantity}
                            </Text>
                            <Show when={!ingredient().sufficient}>
                              <Badge tone="danger" variant="soft" class="self-start">{t("rpg.craft.missing")}</Badge>
                            </Show>
                          </View>
                          )}
                        </For>
                      </View>
                    </View>
                  </Show>
                  <Show when={!recipe().canCraft}>
                    <Badge tone="danger" variant="soft" class="self-start">
                      {recipe().reason || t("rpg.economy.unavailable")}
                    </Badge>
                  </Show>
                </Scroll>
                <View class={`w-full pt-2 ${packClass("RpgCrafting", "footer")} gap-1`}>
                  <View class="flex-row items-center justify-between flex-wrap gap-2">
                    <Toolbar class="flex-row items-center gap-0" label={t("rpg.economy.quantity", { quantity: (props.quantity ?? 1) })}>
                      <Button class="gap-1 min-w-control min-h-control px-4" label={t("rpg.economy.less")} disabled={!(props.canDecrease ?? false) || (props.loading ?? false) || (props.busy ?? false)} onPress={(e) => props.onDecrease?.(e, recipe().id)}>
                        <Text>{t("rpg.economy.minus")}</Text>
                      </Button>
                      <View class={`@Layout.grid items-center justify-items-center min-w-control min-h-control px-2 ${packClass("RpgCrafting", "stepper")}`} label={t("rpg.economy.quantity", { quantity: (props.quantity ?? 1) })}>
                        <Text class={packClass("RpgCrafting", "stepper-value")}>{formatNumber((props.quantity ?? 1))}</Text>
                      </View>
                      <Button class="gap-1 min-w-control min-h-control px-4" label={t("rpg.economy.more")} disabled={!(props.canIncrease ?? false) || (props.loading ?? false) || (props.busy ?? false)} onPress={(e) => props.onIncrease?.(e, recipe().id)}>
                        <Text>{t("rpg.economy.plus")}</Text>
                      </Button>
                    </Toolbar>
                    <Show when={props.cost}>
                      <Text class={`${packClass("RpgCrafting", "cost")} whitespace-nowrap`}>
                        {props.cost}
                      </Text>
                    </Show>
                  </View>
                  <Button variant="primary" size="lg" class="w-full" disabled={!recipe().canCraft || (props.loading ?? false) || (props.busy ?? false)} label={t("rpg.craft.make")} onPress={(e) => props.onCraft?.(e, recipe().id)} onAction={{ details: (e) => props.onCraft?.(e, recipe().id) }}>
                    <Text glyph={"details"} class={keyCap} />
                    <Text>{t("rpg.craft.make")}</Text>
                  </Button>
                </View>
              </View>
            </Show>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RpgCraftingProps>> = {
  default: {"title":"Alchemist’s bench","recipes":[{"id":"draught","name":"Healing draught","icon":"potion","description":"Restores 240 health over 4 s. Produces 2 draughts.","canCraft":true,"reason":"","rarity":"uncommon","held":"You hold 5"},{"id":"elixir","name":"Storm elixir","icon":"bolt","description":"A rare catalyst is needed.","canCraft":false,"reason":"Requires Alchemy 4","rarity":"epic","held":""}],"selected":"draught","ingredients":[{"id":"herb","name":"Silverleaf","quantity":"6 / 2","sufficient":true},{"id":"water","name":"Pure water","quantity":"4 / 1","sufficient":true}],"quantity":1,"canIncrease":true,"canDecrease":false,"cost":"10 gold","loading":false,"busy":false,"error":""},
  empty: {},
  loading: {"loading":true},
  busy: {"busy":true,"selected":"p","recipes":[{"id":"p","name":"Healing draught","icon":"potion","description":"Brewing a batch.","canCraft":true,"reason":"","rarity":"uncommon","held":""}]},
  missing: {"selected":"e","recipes":[{"id":"e","name":"Storm elixir","icon":"bolt","description":"A rare catalyst is needed.","canCraft":false,"reason":"Missing ingredients","rarity":"legendary","held":""}],"ingredients":[{"id":"c","name":"Storm crystal","quantity":"0 / 1","sufficient":false}],"error":"Not enough ingredients."},
};
