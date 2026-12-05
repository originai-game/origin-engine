import { For, Icon, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Tab, Tabs } from "../../controls/tabs";
import { GameTile } from "../base/game-tile";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** One stat of a recipe's result. */
export interface CraftingStatPreview {
  /** What it measures (Heal, Damage). */
  label: string;
  /** The figure as the game formats it (+480, 4 s). */
  value: string;
  /** `up` an improvement (green), `down` a loss (red); default neutral. */
  trend?: "up" | "down";
}

/** One recipe in the book. */
export interface CraftingRecipe {
  /** Stable key; `selected` and the callbacks name the recipe by it. */
  id: string;
  /** The result's name. */
  name: string;
  /** Atlas icon of the result. */
  icon: string;
  /** The result's rarity: common, uncommon, rare, epic, legendary or mythic; unknown is common. */
  rarity: string;
  /** What the result does, under its name; empty hides it. */
  description: string;
  /** The game's verdict: it can be crafted now; false disables Craft and shows `reason`. */
  canCraft: boolean;
  /** Why not, as the game words it; empty shows "Unavailable". Only shown when `canCraft` is false. */
  reason: string;
  /** How many the player holds, game-worded (`You hold 5`); empty hides it. */
  held: string;
  /** How many one craft makes, a count; above 1 shows on the result. Default 1. */
  yield?: number;
  /** The result's stats, shown under it; empty or omitted shows none. */
  stats?: ReadonlyArray<CraftingStatPreview>;
}

/** One ingredient of the selected recipe. */
export interface CraftingIngredient {
  /** Stable key. */
  id: string;
  /** Ingredient name, under its tile. */
  name: string;
  /** Atlas icon. */
  icon: string;
  /** Rarity frame: common, uncommon, rare, epic, legendary or mythic; omitted or unknown is common. */
  rarity?: string;
  /** How many the player has. */
  have: number;
  /** How many the batch needs. */
  need: number;
  /** The game's verdict that `have` covers `need`; false marks the tile short. */
  sufficient: boolean;
}

export interface CraftingPanelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The station name; empty uses Crafting. */
  title?: string;
  /** Category tabs, each { id, label, icon?, count? }; a count above 0 shows beside the label. Omitted or empty means no tabs. */
  tabs?: ReadonlyArray<{ id: string; label: string; icon?: string; count?: number }>;
  /** Controlled active category tab id; omitted, the panel tracks it itself from the first tab. */
  tab?: string;
  /** Controlled `Craftable only` filter state, a toggle at the strip's end; omitted hides it. Disabled while loading or busy. */
  craftableOnly?: boolean;
  /** Keyed recipes, already filtered by the game for the tab and filter. Default []; empty says No recipes available (a spinner while loading). */
  recipes?: ReadonlyArray<CraftingRecipe>;
  /** The selected recipe id; omitted, empty or unknown asks for a recipe in place of the bench. */
  selected?: string;
  /** What the selected recipe at this batch size needs. Default []. */
  ingredients?: ReadonlyArray<CraftingIngredient>;
  /** The game-owned batch size. Default 1. */
  quantity?: number;
  /** The game permits a larger batch; false disables the plus button. Default false. */
  canIncrease?: boolean;
  /** The game permits a smaller batch; false disables the minus button. Default false. */
  canDecrease?: boolean;
  /** The batch's extra cost as the game words it (`10 gold`); empty hides it. */
  cost?: string;
  /** Seconds Craft must be held (hold-to-craft); 0 presses at once. Default 0. */
  hold?: number;
  /** Recipes are loading: shows a spinner when there are none and disables the recipe rows, filter, stepper and Craft (tabs stay live). Default false. */
  loading?: boolean;
  /** A craft is in progress: Craft shows busy and the recipe rows, filter, stepper and Craft are disabled (tabs stay live). Default false. */
  busy?: boolean;
  /** The game's failure message, a red line over the recipes; empty or omitted hides it. */
  error?: string;
  /** Counter that replays the result's reveal (with the reward sound when above 0) each time it changes; bump it when a craft succeeds. */
  crafted?: number;
  /** A category tab picked: the event and the tab's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The `Craftable only` toggle pressed: the event and the new state. */
  onToggleCraftableOnly?: (e: UiEvent, enabled: boolean) => void;
  /** A recipe row pressed: the event and the recipe's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Craft pressed (or held for `hold` seconds) when the recipe `canCraft`: the event and the recipe's id. */
  onCraft?: (e: UiEvent, key?: string) => void;
  /** The less stepper pressed: the event and the selected recipe's id. */
  onDecrease?: (e: UiEvent, key?: string) => void;
  /** The more stepper pressed: the event and the selected recipe's id. */
  onIncrease?: (e: UiEvent, key?: string) => void;
}

/**
 * Where the player makes items from recipes: what they can craft, what each
 * needs against what they hold, the batch size and cost, and a Craft button.
 * A window: the band with the station's name, the category tabs between the
 * bumper keys in the strip with the Craftable only toggle at its end; the
 * recipe book down the start as ruled rows (each result in a rarity-rimmed
 * slot, its name in the rarity's ink, Ready to craft or why not in words);
 * at the end the bench in a well: the result (its slot with the yield, its
 * rarity, name, what it does, what the player holds, its figures as a ruled
 * list) and its ingredients as slots that show have / need (short ones in
 * red) leading along an arrow rule to the result's slot; and in the foot
 * band the batch stepper `< ×n >`, the cost and a gold Craft (optionally
 * hold-to-craft, its fill the craft meter). Narrow, the bench stacks under
 * the book. The game decides every verdict and count; the panel reports
 * choose, tab, filter, quantity and craft.
 *
 * Also known as: crafting menu, recipe book, workbench, forge, alchemy, smithing, cooking, item creation.
 */
export function CraftingPanel(props: CraftingPanelProps) {
  const world = useWorld();
  const localTab = createSignal(props.tabs?.[0]?.id ?? "");
  const activeTab = () => props.tab ?? localTab();
  const locked = () => (props.loading ?? false) || (props.busy ?? false);
  const recipes = () => props.recipes ?? [];
  const selectedRecipe = createMemo(() => recipes().find((r) => r.id === props.selected));
  const title = () => props.title || t("rpg.craft.title");

  return (
    <Panel
      class={`@Layout.fill w-full ${props.class ?? ""}`}
      variant="tight"
      icon="gear"
      title={title()}
      busy={locked()}
      strip={(props.tabs ?? []).length > 0 || props.craftableOnly !== undefined ? () => (
        <>
          <Show when={(props.tabs ?? []).length > 0}>
            <Tabs
              scrollable
              class="@Layout.text"
              label={t("rpg.craft.tabs")}
              value={activeTab()}
              onValueChange={(v, d) => {
                localTab.set(v);
                props.onChoosetab?.(d.event ?? apiEvent(world, "select"), v);
              }}
            >
              <For each={props.tabs ?? []} key={(c) => c.id}>
                {(c) => (
                  <Tab class="@Layout.content px-sm gap-xs" value={c().id}>
                    <Show when={c().icon}>
                      <Icon class="size-icon" name={c().icon!} />
                    </Show>
                    <Text class="whitespace-nowrap">{c().label}</Text>
                    <Show when={(c().count ?? 0) > 0}>
                      <Text class={packClass("Tab", "count")}>{formatNumber(c().count ?? 0)}</Text>
                    </Show>
                  </Tab>
                )}
              </For>
            </Tabs>
          </Show>
          <Show when={props.craftableOnly !== undefined}>
            <Button
              size="sm"
              class="ms-auto gap-2"
              pressed={props.craftableOnly === true}
              disabled={locked()}
              label={t("rpg.craft.craftableOnly")}
              onPress={(e) => props.onToggleCraftableOnly?.(e, props.craftableOnly !== true)}
            >
              <View class={`size-dot ${packClass("CraftingPanel", "filter-mark")}`} data-on={props.craftableOnly === true} />
              <Text class="whitespace-nowrap">{t("rpg.craft.craftableOnly")}</Text>
            </Button>
          </Show>
        </>
      ) : undefined}
      footer={selectedRecipe() ? () => (
        <>
          <View class="flex-row items-center gap-sm" role="group" label={t("rpg.economy.quantity", { quantity: props.quantity ?? 1 })}>
            <Button size="md" label={t("rpg.economy.less")} disabled={!(props.canDecrease ?? false) || locked()} onPress={(e) => props.onDecrease?.(e, selectedRecipe()!.id)}>
              <View class={`size-0 ${packClass("CraftingPanel", "step", "less")}`} />
            </Button>
            <Text class={`min-w-control text-center ${packClass("CraftingPanel", "quantity")}`} cue="beat" cueKey={props.quantity}>
              {`×${formatNumber(props.quantity ?? 1)}`}
            </Text>
            <Button size="md" label={t("rpg.economy.more")} disabled={!(props.canIncrease ?? false) || locked()} onPress={(e) => props.onIncrease?.(e, selectedRecipe()!.id)}>
              <View class={`size-0 ${packClass("CraftingPanel", "step", "more")}`} />
            </Button>
          </View>
          <Show when={props.cost}>
            <View class="flex-row items-center gap-xs">
              <Icon class={`size-icon-lg ${packClass("CraftingPanel", "cost-icon")}`} name="coin" />
              <Text class={packClass("CraftingPanel", "cost")}>{props.cost}</Text>
            </View>
          </Show>
          <Button
            variant="primary"
            size="lg"
            class="ms-auto min-w-4xl"
            action="confirm"
            busy={props.busy}
            hold={props.hold}
            disabled={!selectedRecipe()!.canCraft || locked()}
            label={t("rpg.craft.make")}
            onPress={(e) => props.onCraft?.(e, selectedRecipe()!.id)}
          >
            <Text class="whitespace-nowrap">{(props.hold ?? 0) > 0 ? t("rpg.craft.hold") : t("rpg.craft.make")}</Text>
          </Button>
        </>
      ) : undefined}
    >
      <View class="@container/crafting @Layout.fill w-full gap-sm">
        <Show when={props.error}>
          <View class="flex-row items-center gap-sm px-xs" role="alert">
            <Icon class={`size-icon ${packClass("CraftingPanel", "error-icon")}`} name="info" />
            <Text class={packClass("CraftingPanel", "error")}>{props.error}</Text>
          </View>
        </Show>

        <Show
          when={recipes().length > 0}
          fallback={
            <View class={`@Layout.fill items-center justify-center ${packClass("CraftingPanel", "empty")}`} role="status">
              <Show when={props.loading} fallback={<Text class={packClass("CraftingPanel", "empty-text")}>{t("rpg.craft.empty")}</Text>}>
                <Spinner name={t("rpg.economy.loading")} />
              </Show>
            </View>
          }
        >
          <View class="@Layout.fill min-h-0 flex-row gap-lg @max-xxl/crafting:flex-col">
            <Scroll
              class="w-pane-xs @max-xxl/crafting:w-full @max-xxl/crafting:max-h-2/5 @Layout.content mask-scroll-y"
              contentClass={`w-full ${packClass("List", "cascade")}`}
              role="listbox"
              label={t("rpg.craft.recipes")}
            >
              <For each={recipes()} key={(r) => r.id}>
                {(recipe, i) => (
                  <>
                    <Show when={i() > 0}>
                      <View class={`mx-sm ${packClass("CraftingPanel", "rule")}`} />
                    </Show>
                    <View
                      class={`group/row flex-row items-center gap-md px-sm py-xs ${packClass("CraftingPanel", "recipe")} ${packClass("List", "item")}`}
                      role="option"
                      tabIndex={0}
                      selected={recipe().id === props.selected}
                      disabled={locked()}
                      label={recipe().name}
                      valueText={recipe().canCraft ? undefined : recipe().reason || t("rpg.economy.unavailable")}
                      onPress={(e) => props.onChoose?.(e, recipe().id)}
                    >
                      <GameTile size="sm" icon={recipe().icon} rarity={rarityOf(recipe().rarity)} disabled={!recipe().canCraft} label={recipe().name} />
                      <View class="@Layout.text gap-xxs">
                        <Text class={packClass("CraftingPanel", "name", rarityOf(recipe().rarity))}>{recipe().name}</Text>
                        <Text class={packClass("CraftingPanel", "verdict")} data-ready={recipe().canCraft}>
                          {recipe().canCraft ? t("rpg.craft.ready") : recipe().reason || t("rpg.economy.unavailable")}
                        </Text>
                      </View>
                    </View>
                  </>
                )}
              </For>
            </Scroll>

            <Show
              when={selectedRecipe()}
              fallback={
                <View class={`@Layout.fill items-center justify-center p-lg ${packClass("CraftingPanel", "bench")}`}>
                  <Text class={`text-center ${packClass("CraftingPanel", "empty-text")}`}>{t("rpg.craft.choose")}</Text>
                </View>
              }
            >
              {(recipe) => {
                const tier = () => rarityOf(recipe().rarity);
                return (
                  <View class={`@Layout.fill min-w-0 ${packClass("CraftingPanel", "bench")}`}>
                    <Scroll class="@Layout.fill min-h-0 w-full mask-scroll-y" contentClass="w-full gap-md p-lg @max-md/crafting:p-md">
                      <View class="flex-row items-center w-full gap-lg">
                        <View class="relative @Layout.content" cue="pop" cueKey={`${recipe().id}:${props.crafted ?? 0}`} sound={props.crafted ? "reward" : undefined}>
                          <View class={`absolute -inset-md ${packClass("CraftingPanel", "glow", tier())}`} />
                          <GameTile size="lg" icon={recipe().icon} rarity={tier()} count={recipe().yield ?? 1} label={recipe().name} />
                        </View>
                        <View class="@Layout.fill min-w-0 gap-xs">
                          <Text class={packClass("CraftingPanel", "rarity", tier())}>{t(`rpg.craft.rarity.${tier()}`)}</Text>
                          <Text class={packClass("CraftingPanel", "hero-name")}>{recipe().name}</Text>
                          <Show when={recipe().description}>
                            <Text class={packClass("CraftingPanel", "description")}>{recipe().description}</Text>
                          </Show>
                          <Show when={recipe().held}>
                            <Text class={packClass("CraftingPanel", "held")}>{recipe().held}</Text>
                          </Show>
                        </View>
                      </View>
                      <Show when={(recipe().stats ?? []).length > 0}>
                        <View class={`w-full ${packClass("CraftingPanel", "rule")}`} />
                        <View class="w-full" role="list">
                          <For each={recipe().stats ?? []}>
                            {(s) => (
                              <View class="flex-row items-center w-full min-h-control gap-sm" role="listitem" label={s().label}>
                                <Text class={`@Layout.fill ${packClass("CraftingPanel", "stat-name")}`}>{s().label}</Text>
                                <Text class={`whitespace-nowrap ${packClass("CraftingPanel", "stat-value")}`} data-up={s().trend === "up"} data-down={s().trend === "down"}>{s().value}</Text>
                              </View>
                            )}
                          </For>
                        </View>
                      </Show>

                      <Show when={(props.ingredients ?? []).length > 0}>
                        <View class={`w-full ${packClass("CraftingPanel", "rule")}`} />
                        <Text class={packClass("CraftingPanel", "section")}>{t("rpg.craft.ingredients")}</Text>
                        <View class="flex-row flex-wrap items-start w-full gap-md">
                          <View class={`flex-row flex-wrap gap-md ${packClass("List", "cascade")}`}>
                            <For each={props.ingredients ?? []} key={(i) => i.id}>
                              {(ing) => (
                                <View
                                  class={`items-center gap-xs w-action ${packClass("List", "item")}`}
                                  label={t("rpg.craft.ingredient", { name: ing().name, have: formatNumber(ing().have), need: formatNumber(ing().need) })}
                                >
                                  <GameTile size="md" icon={ing().icon} rarity={rarityOf(ing().rarity)} label={ing().name} />
                                  <View class="flex-row items-baseline gap-xxs">
                                    <Text class={packClass("CraftingPanel", "have")} data-short={!ing().sufficient}>{formatNumber(ing().have)}</Text>
                                    <Text class={packClass("CraftingPanel", "need")}>{`/ ${formatNumber(ing().need)}`}</Text>
                                  </View>
                                  <Text class={`text-center line-clamp-2 ${packClass("CraftingPanel", "ingredient-name")}`}>{ing().name}</Text>
                                </View>
                              )}
                            </For>
                          </View>
                          <View class="@Layout.fill min-w-xl flex-row items-center h-slot gap-0">
                            <View class={`@Layout.fill ${packClass("CraftingPanel", "arrow-rule")}`} />
                            <View class={`size-0 ${packClass("CraftingPanel", "arrow-head")}`} />
                          </View>
                          <View class="items-center gap-xs w-action">
                            <GameTile size="md" icon={recipe().icon} rarity={tier()} count={(recipe().yield ?? 1) * (props.quantity ?? 1)} label={recipe().name} />
                            <Text class={`text-center line-clamp-2 ${packClass("CraftingPanel", "ingredient-name")}`}>{recipe().name}</Text>
                          </View>
                        </View>
                      </Show>
                    </Scroll>
                  </View>
                );
              }}
            </Show>
          </View>
        </Show>
      </View>
    </Panel>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<CraftingPanelProps>> = {
  default: {
    title: "Alchemist’s bench",
    tabs: [
      { id: "potions", label: "Potions", icon: "potion", count: 3 },
      { id: "elixirs", label: "Elixirs", icon: "drop", count: 2 },
      { id: "bombs", label: "Bombs", icon: "fire", count: 1 },
    ],
    tab: "potions",
    craftableOnly: false,
    recipes: [
      { id: "draught", name: "Greater healing draught", icon: "potion", rarity: "rare", description: "Restores 480 health over 4 seconds.", canCraft: true, reason: "", held: "You hold 5", yield: 2, stats: [{ label: "Heal", value: "+480", trend: "up" }, { label: "Duration", value: "4 s" }, { label: "Cooldown", value: "12 s" }] },
      { id: "tonic", name: "Aether tonic", icon: "drop", rarity: "uncommon", description: "Replenishes 160 mana.", canCraft: true, reason: "", held: "You hold 2" },
      { id: "elixir", name: "Storm elixir", icon: "bolt", rarity: "epic", description: "Lightning damage +35% for 60 s.", canCraft: false, reason: "Missing Storm crystal", held: "" },
      { id: "phial", name: "Phoenix phial", icon: "flame", rarity: "legendary", description: "Revive once with half health.", canCraft: false, reason: "Requires Alchemy 8", held: "" },
    ],
    selected: "draught",
    ingredients: [
      { id: "herb", name: "Silverleaf", icon: "leaf", rarity: "common", have: 12, need: 4, sufficient: true },
      { id: "water", name: "Moonwell water", icon: "drop", rarity: "uncommon", have: 3, need: 2, sufficient: true },
      { id: "dust", name: "Crystal dust", icon: "gem", rarity: "rare", have: 1, need: 2, sufficient: false },
    ],
    quantity: 2,
    canIncrease: true,
    canDecrease: true,
    cost: "40",
    hold: 0.8,
    onChoose: press,
    onCraft: press,
    onIncrease: press,
    onDecrease: press,
    onChoosetab: press,
    onToggleCraftableOnly: press,
  },
  ready: {
    title: "Forge",
    recipes: [{ id: "blade", name: "Emberforged blade", icon: "sword", rarity: "epic", description: "A blade quenched in dragonfire.", canCraft: true, reason: "", held: "", stats: [{ label: "Damage", value: "142", trend: "up" }, { label: "Speed", value: "1.1" }] }],
    selected: "blade",
    ingredients: [
      { id: "ingot", name: "Steel ingot", icon: "gem", have: 8, need: 3, sufficient: true },
      { id: "ember", name: "Dragon ember", icon: "fire", rarity: "epic", have: 1, need: 1, sufficient: true },
    ],
    quantity: 1,
    crafted: 1,
    onCraft: press,
  },
  busy: {
    busy: true,
    selected: "p",
    recipes: [{ id: "p", name: "Healing draught", icon: "potion", description: "Brewing a batch.", canCraft: true, reason: "", rarity: "uncommon", held: "" }],
  },
  missing: {
    selected: "e",
    recipes: [{ id: "e", name: "Storm elixir", icon: "bolt", description: "A rare catalyst is needed.", canCraft: false, reason: "Missing ingredients", rarity: "legendary", held: "" }],
    ingredients: [{ id: "c", name: "Storm crystal", icon: "gem", rarity: "epic", have: 0, need: 1, sufficient: false }],
    error: "Not enough ingredients.",
  },
  empty: {},
  loading: { loading: true },
};

export const actions = { confirm: "Craft" } as const;
