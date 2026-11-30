import { For, Icon, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph leading-none`;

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
    <View class={`@container/crafting-body @Layout.fill w-full gap-3 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title || t("rpg.craft.title")} busy={(props.loading ?? false) || (props.busy ?? false)}>
      <View class="absolute start-lg end-3/10 top-0 h-line bg-linear-to-r from-slot-selected-edge to-transparent to-70% pointer-events-none" />
      <View class={`min-h-control border-b border-border-muted w-full py-1 px-4 gap-0.5`}>
        <Text class={`text-xs font-semibold tracking-kicker uppercase text-fg-muted whitespace-nowrap`}>
          {t("rpg.craft.title")}
        </Text>
        <Text class={`font-display text-base font-bold leading-tight text-fg`}>
          {props.title || t("rpg.craft.title")}
        </Text>
      </View>
      <Show when={props.error}>
        <Text class={`text-danger border-s-regular border-danger py-1 px-2`} role="alert">
          {props.error}
        </Text>
      </Show>
      <Show when={(props.loading ?? false) || (props.busy ?? false)}>
        <View class={`flex-row items-center bg-tile shadow-sunk p-2 gap-2 rounded-control`} role="status">
          <Spinner name={(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
          <Text class="">{(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
        </View>
      </Show>
      <Show when={(props.recipes ?? []).length} fallback={
          <Show when={!(props.loading ?? false)}>
            <Text class={`text-caption text-fg-muted text-center p-4`} role="status">
              {t("rpg.craft.empty")}
            </Text>
          </Show>
      }>
        <View class="@Layout.fill @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)] gap-x-4 gap-y-3 w-full @max-reflow/crafting-body:flex @max-reflow/crafting-body:flex-col">
          <View class={`gap-1 overflow-auto @max-reflow/crafting-body:@Layout.pane @max-reflow/crafting-body:max-h-2/5`} role="listbox" label={t("rpg.craft.title")}>
            <For each={(props.recipes ?? [])} key={(recipe) => recipe.id}>
              {(recipe) => (
              <View class={`flex-row items-center justify-start gap-1 group/row relative text-fg transition duration-control w-full min-h-control pe-2 ps-3 py-1 hover:bg-surface-hover ${recipe().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} disabled:text-fg-subtle data-down:opacity-dim data-tier-uncommon:text-uncommon data-tier-rare:text-rare data-tier-epic:text-epic data-tier-legendary:text-legendary data-tier-mythic:text-mythic`} role="option" selected={recipe().id === props.selected} disabled={(props.loading ?? false) || (props.busy ?? false)} onPress={(e) => props.onChoose?.(e, recipe().id)} data-not-can={!(recipe().canCraft)} data-selected={recipe().id === props.selected} data-tier-uncommon={(recipe().rarity ||'common') === "uncommon"} data-tier-rare={(recipe().rarity ||'common') === "rare"} data-tier-epic={(recipe().rarity ||'common') === "epic"} data-tier-legendary={(recipe().rarity ||'common') === "legendary"} data-tier-mythic={(recipe().rarity ||'common') === "mythic"}>
                {/* The rarity's leading edge, inside the frame, which is the row's edge. */}
                <View class="absolute start-0 inset-y-xs w-indicator hidden group-data-tier-uncommon/row:block group-data-tier-uncommon/row:bg-uncommon group-data-tier-rare/row:block group-data-tier-rare/row:bg-rare group-data-tier-epic/row:block group-data-tier-epic/row:bg-epic group-data-tier-legendary/row:block group-data-tier-legendary/row:bg-legendary group-data-tier-mythic/row:block group-data-tier-mythic/row:bg-mythic" />
                <View class="absolute start-0 inset-y-0 w-indicator bg-hud-accent hidden group-data-selected/row:block" />
                <View class={`flex-row items-center w-full gap-2`}>
                  <View class={`justify-center items-center gap-2 size-control @Layout.content group-data-not-can/row:opacity-dim group-data-tier-uncommon/row:inset-ring-regular group-data-tier-uncommon/row:inset-ring-uncommon group-data-tier-rare/row:inset-ring-regular group-data-tier-rare/row:inset-ring-rare group-data-tier-epic/row:inset-ring-regular group-data-tier-epic/row:inset-ring-epic group-data-tier-legendary/row:inset-ring-regular group-data-tier-legendary/row:inset-ring-legendary group-data-tier-mythic/row:inset-ring-regular group-data-tier-mythic/row:inset-ring-mythic ${packClass("Slot", "frame")}`}>
                    <Icon class={`size-37/50`} name={recipe().icon} />
                  </View>
                  <View class="items-start text-start gap-0.5 @Layout.text">
                    <Text class={`font-semibold`}>
                      {recipe().name}
                    </Text>
                    <Show when={!recipe().canCraft}>
                      <Text class={`text-danger`}>
                        {recipe().reason || t("rpg.economy.unavailable")}
                      </Text>
                    </Show>
                  </View>
                </View>
              </View>
              )}
            </For>
          </View>
          <Show when={!props.selected}>
            <Text class={`text-caption text-fg-muted text-center p-4`}>
              {t("rpg.craft.choose")}
            </Text>
          </Show>
          <For each={(props.recipes ?? [])} key={(recipe) => recipe.id}>
            {(recipe) => (
            <Show when={recipe().id === props.selected}>
              <View class={`group/tier gap-0 @max-reflow/crafting-body:@Layout.fill text-common data-tier-uncommon:text-uncommon data-tier-rare:text-rare data-tier-epic:text-epic data-tier-legendary:text-legendary data-tier-mythic:text-mythic`} label={recipe().name} data-tier-uncommon={(recipe().rarity || 'common') === "uncommon"} data-tier-rare={(recipe().rarity || 'common') === "rare"} data-tier-epic={(recipe().rarity || 'common') === "epic"} data-tier-legendary={(recipe().rarity || 'common') === "legendary"} data-tier-mythic={(recipe().rarity || 'common') === "mythic"}>
                <View class=" w-full gap-3 overflow-auto">
                  <View class={`items-center justify-center h-art relative`}>
                    <View class={`absolute inset-0 opacity-dim bg-linear-to-b from-fg-subtle to-transparent group-data-tier-uncommon/tier:from-uncommon group-data-tier-rare/tier:from-rare group-data-tier-epic/tier:from-epic group-data-tier-legendary/tier:from-legendary group-data-tier-mythic/tier:from-mythic`} />
                    <Icon class="" name={recipe().icon} />
                  </View>
                  <View class={`gap-0.5`}>
                    <Text class="text-xl font-bold">{recipe().name}</Text>
                    <Show when={recipe().description}>
                      <Text class={`text-caption text-fg-muted`}>
                        {recipe().description}
                      </Text>
                    </Show>
                    <Show when={recipe().held}>
                      <Text class={`tabular-nums text-fg font-bold`}>
                        {recipe().held}
                      </Text>
                    </Show>
                  </View>
                  <Show when={(props.ingredients ?? []).length}>
                    <View class="gap-1">
                      <Text class={`text-xs font-semibold tracking-kicker uppercase text-fg-subtle whitespace-nowrap`}>
                        {t("rpg.craft.ingredients")}
                      </Text>
                      <View class={`@Layout.grid grid-cols-fill-card p-0 gap-1`}>
                        <For each={(props.ingredients ?? [])} key={(ingredient) => ingredient.id}>
                          {(ingredient) => (
                          <View class={`group/ingredient bg-tile rounded-card py-1 px-2 gap-0.5 data-not-sufficient:inset-ring-regular data-not-sufficient:inset-ring-danger`} data-not-sufficient={!(ingredient().sufficient)}>
                            <Text class={`text-fg-muted`}>
                              {ingredient().name}
                            </Text>
                            <Text class={`tabular-nums text-fg text-lg font-bold whitespace-nowrap group-data-not-sufficient/ingredient:text-danger`}>
                              {ingredient().quantity}
                            </Text>
                            <Show when={!ingredient().sufficient}>
                              <Text class="text-danger">{t("rpg.craft.missing")}</Text>
                            </Show>
                          </View>
                          )}
                        </For>
                      </View>
                    </View>
                  </Show>
                  <Show when={!recipe().canCraft}>
                    <Text class={`text-danger`}>
                      {recipe().reason || t("rpg.economy.unavailable")}
                    </Text>
                  </Show>
                </View>
                <View class="w-full pt-2 border-t border-border-muted gap-1">
                  <View class="flex-row items-center justify-between flex-wrap gap-2">
                    <Toolbar class="flex-row items-center gap-0" label={t("rpg.economy.quantity", { quantity: (props.quantity ?? 1) })}>
                      <Button class="gap-1 min-w-control min-h-control px-4" label={t("rpg.economy.less")} disabled={!(props.canDecrease ?? false) || (props.loading ?? false) || (props.busy ?? false)} onPress={(e) => props.onDecrease?.(e, recipe().id)}>
                        <Text>{t("rpg.economy.minus")}</Text>
                      </Button>
                      <View class={`@Layout.grid items-center justify-items-center min-w-control min-h-control px-2 text-lg font-bold rounded-field bg-well inset-ring-hairline inset-ring-border`} label={t("rpg.economy.quantity", { quantity: (props.quantity ?? 1) })}>
                        <Text class="tabular-nums">{formatNumber((props.quantity ?? 1))}</Text>
                      </View>
                      <Button class="gap-1 min-w-control min-h-control px-4" label={t("rpg.economy.more")} disabled={!(props.canIncrease ?? false) || (props.loading ?? false) || (props.busy ?? false)} onPress={(e) => props.onIncrease?.(e, recipe().id)}>
                        <Text>{t("rpg.economy.plus")}</Text>
                      </Button>
                    </Toolbar>
                    <Show when={props.cost}>
                      <Text class={`tabular-nums text-fg text-lg font-bold whitespace-nowrap`}>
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
