import { For, Icon, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Switch } from "../../controls/switch";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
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
  /** Optional recipe category id matching `tabs`; not read by the panel (the game filters `recipes`). */
  category?: string;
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
  /** Controlled `Craftable only` filter state; omitted hides the filter. Disabled while loading or busy. */
  craftableOnly?: boolean;
  /** Keyed recipes, already filtered by the game for the tab and filter. Default []; empty shows an empty state (a spinner while loading). */
  recipes?: ReadonlyArray<CraftingRecipe>;
  /** The selected recipe id; omitted, empty or unknown shows a "choose a recipe" prompt instead of the bench. */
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
  /** The game's failure message, shown as an alert under the tabs; empty or omitted hides it. */
  error?: string;
  /** Counter that replays the result's reveal (with the reward sound when above 0) each time it changes; bump it when a craft succeeds. */
  crafted?: number;
  /** A category tab picked: the event and the tab's id. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** The `Craftable only` switch flipped: the event and the new state. */
  onToggleCraftableOnly?: (e: UiEvent, enabled: boolean) => void;
  /** A recipe row pressed: the event and the recipe's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Craft pressed (or held for `hold` seconds) when the recipe `canCraft`: the event and the recipe's id. */
  onCraft?: (e: UiEvent, key?: string) => void;
  /** The minus button pressed: the event and the selected recipe's id. */
  onDecrease?: (e: UiEvent, key?: string) => void;
  /** The plus button pressed: the event and the selected recipe's id. */
  onIncrease?: (e: UiEvent, key?: string) => void;
}

/**
 * Where the player makes items from recipes: what they can craft, what each
 * needs against what they hold, the batch size and cost, and a Craft button.
 * A crafting station: the recipe book down the side as rarity-framed item
 * rows; in the middle the selected result as a big item on a rarity glow,
 * its stats, and its ingredients as item tiles that show have / need (short
 * ones in red); at the foot the batch stepper, the cost and a big gold
 * Craft (optionally hold-to-craft). The game decides every verdict and
 * count; the panel reports choose, tab, filter, quantity and craft.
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
    <View
      class={`@container/crafting @Layout.fill w-full flex-col gap-md ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={title()}
      busy={locked()}
    >
      <View class="flex-row flex-wrap items-center justify-between gap-md">
        <View class="flex-row items-center gap-md">
          <View class={`size-lg items-center justify-center clip-hex ${packClass("CraftingPanel", "crest")}`}>
            <Icon class="size-icon-lg" name="gear" />
          </View>
          <Text class={packClass("CraftingPanel", "title")}>{title()}</Text>
        </View>
        <Show when={props.craftableOnly !== undefined}>
          <View class="flex-row items-center gap-sm">
            <Text class="text-sm font-semibold text-fg-muted whitespace-nowrap">{t("rpg.craft.craftableOnly")}</Text>
            <Switch
              checked={props.craftableOnly === true}
              label={t("rpg.craft.craftableOnly")}
              disabled={locked()}
              onCheckedChange={(checked, d) => props.onToggleCraftableOnly?.(d.event ?? apiEvent(world, "select"), checked)}
            />
          </View>
        </Show>
      </View>

      <Show when={(props.tabs ?? []).length > 0}>
        <Tabs
          scrollable
          label={t("rpg.craft.tabs")}
          value={activeTab()}
          onValueChange={(v, d) => {
            localTab.set(v);
            props.onChoosetab?.(d.event ?? apiEvent(world, "select"), v);
          }}
        >
          <For each={props.tabs ?? []} key={(c) => c.id}>
            {(c) => (
              <Tab class="@Layout.content px-md gap-sm" value={c().id}>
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

      <Show when={props.error}>
        <View class={`flex-row items-center gap-sm px-md py-sm ${packClass("CraftingPanel", "error")}`} role="alert">
          <Icon class="size-icon" name="info" />
          <Text class="text-base font-semibold">{props.error}</Text>
        </View>
      </Show>

      <Show
        when={recipes().length > 0}
        fallback={
          <View class="@Layout.fill items-center justify-center">
            <Show when={props.loading} fallback={<EmptyState icon="gear" title={t("rpg.craft.empty")} />}>
              <Spinner name={t("rpg.economy.loading")} />
            </Show>
          </View>
        }
      >
        <View class="@Layout.fill min-h-0 flex-row gap-lg @max-lg/crafting:flex-col">
          <Scroll
            class="w-pane-xs @max-lg/crafting:w-full @max-lg/crafting:max-h-2/5 @Layout.content mask-scroll-y"
            contentClass={`gap-sm ${packClass("List", "cascade")}`}
            role="listbox"
            label={t("rpg.craft.recipes")}
          >
            <For each={recipes()} key={(r) => r.id}>
              {(recipe) => (
                <View
                  class={`group/row flex-row items-center gap-md p-sm ${packClass("CraftingPanel", "recipe")} ${packClass("List", "item")}`}
                  role="option"
                  tabIndex={0}
                  selected={recipe().id === props.selected}
                  disabled={locked()}
                  label={recipe().name}
                  valueText={recipe().canCraft ? undefined : recipe().reason || t("rpg.economy.unavailable")}
                  onPress={(e) => props.onChoose?.(e, recipe().id)}
                  data-selected={recipe().id === props.selected}
                  data-not-can={!recipe().canCraft}
                >
                  <View class={`size-slot @max-md/crafting:size-lg @Layout.content items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", rarityOf(recipe().rarity))}`}>
                    <Icon class={`size-icon-xl ${packClass("CraftingPanel", "recipe-icon")}`} name={recipe().icon} />
                  </View>
                  <View class="@Layout.text gap-xxs">
                    <Text class={packClass("CraftingPanel", "name")} data-tier={rarityOf(recipe().rarity)}>{recipe().name}</Text>
                    <Show when={!recipe().canCraft} fallback={<Text class="text-sm text-success font-semibold">{t("rpg.craft.ready")}</Text>}>
                      <Text class="text-sm text-danger font-semibold">{recipe().reason || t("rpg.economy.unavailable")}</Text>
                    </Show>
                  </View>
                </View>
              )}
            </For>
          </Scroll>

          <Show
            when={selectedRecipe()}
            fallback={
              <View class={`@Layout.fill items-center justify-center ${packClass("Well", "frame")}`}>
                <EmptyState icon="gear" title={t("rpg.craft.choose")} />
              </View>
            }
          >
            {(recipe) => {
              const tier = () => rarityOf(recipe().rarity);
              return (
                <View class={`@Layout.fill min-w-0 flex-col gap-md p-lg ${packClass("CraftingPanel", "bench")}`}>
                  <Scroll class="@Layout.fill min-h-0 w-full mask-scroll-y" contentClass="gap-lg">
                    <View class="flex-row items-center gap-xl @max-md/crafting:flex-col @max-md/crafting:text-center">
                      <View class="relative size-5xl @max-md/crafting:size-4xl @Layout.content items-center justify-center" cue="pop" cueKey={`${recipe().id}:${props.crafted ?? 0}`} sound={props.crafted ? "reward" : undefined}>
                        <View class={`absolute inset-0 rounded-full ${packClass("CraftingPanel", "glow")}`} data-tier={tier()} />
                        <View class={`relative size-4xl @max-md/crafting:size-3xl items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                          <Icon class="size-icon-display" name={recipe().icon} />
                          <Show when={(recipe().yield ?? 1) > 1}>
                            <Text class={`absolute bottom-xs end-xs px-sm ${packClass("CraftingPanel", "yield")}`}>{`×${formatNumber(recipe().yield ?? 1)}`}</Text>
                          </Show>
                        </View>
                      </View>
                      <View class="@Layout.fill min-w-0 gap-sm @max-md/crafting:items-center">
                        <Text class={packClass("CraftingPanel", "rarity")} data-tier={tier()}>{t(`rpg.craft.rarity.${tier()}`)}</Text>
                        <Text class={packClass("CraftingPanel", "hero-name")} data-tier={tier()}>{recipe().name}</Text>
                        <Show when={recipe().description}>
                          <Text class="text-base text-fg-muted leading-relaxed">{recipe().description}</Text>
                        </Show>
                        <Show when={recipe().held}>
                          <Text class="text-sm font-semibold text-fg-muted">{recipe().held}</Text>
                        </Show>
                        <Show when={(recipe().stats ?? []).length > 0}>
                          <View class="flex-row flex-wrap gap-sm pt-xs">
                            <For each={recipe().stats ?? []}>
                              {(s) => (
                                <View class={`flex-col px-md py-xs ${packClass("CraftingPanel", "stat")}`}>
                                  <Text class="text-sm text-fg-muted">{s().label}</Text>
                                  <Text class={packClass("CraftingPanel", "stat-value")} data-trend={s().trend}>{s().value}</Text>
                                </View>
                              )}
                            </For>
                          </View>
                        </Show>
                      </View>
                    </View>

                    <Show when={(props.ingredients ?? []).length > 0}>
                      <View class="gap-sm">
                        <Text class={packClass("CraftingPanel", "section")}>{t("rpg.craft.ingredients")}</Text>
                        <View class={`flex-row flex-wrap gap-md ${packClass("List", "cascade")}`}>
                          <For each={props.ingredients ?? []} key={(i) => i.id}>
                            {(ing) => (
                              <View
                                class={`group/ingredient items-center gap-xs w-action ${packClass("List", "item")}`}
                                label={t("rpg.craft.ingredient", { name: ing().name, have: formatNumber(ing().have), need: formatNumber(ing().need) })}
                                data-short={!ing().sufficient}
                              >
                                <View class={`relative size-slot items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", rarityOf(ing().rarity))} ${packClass("CraftingPanel", "ingredient")}`}>
                                  <Icon class="size-icon-xl" name={ing().icon} />
                                  <Show when={!ing().sufficient}>
                                    <View class={`absolute -top-xs -end-xs size-icon-lg rounded-full items-center justify-center ${packClass("CraftingPanel", "short-mark")}`}>
                                      <Icon class="size-icon-xs" name="close" />
                                    </View>
                                  </Show>
                                </View>
                                <View class="flex-row items-baseline gap-xxs">
                                  <Text class={packClass("CraftingPanel", "have")}>{formatNumber(ing().have)}</Text>
                                  <Text class="text-base font-bold text-fg-muted tabular-nums">{`/ ${formatNumber(ing().need)}`}</Text>
                                </View>
                                <Text class="text-sm text-fg text-center leading-tight line-clamp-2">{ing().name}</Text>
                              </View>
                            )}
                          </For>
                        </View>
                      </View>
                    </Show>
                  </Scroll>

                  <View class={`flex-row flex-wrap items-center gap-md pt-md ${packClass("CraftingPanel", "footer")}`}>
                    <View class={`flex-row items-center gap-xs p-xxs ${packClass("CraftingPanel", "stepper")}`} role="group" label={t("rpg.economy.quantity", { quantity: props.quantity ?? 1 })}>
                      <Button size="md" variant="ghost" label={t("rpg.economy.less")} disabled={!(props.canDecrease ?? false) || locked()} onPress={(e) => props.onDecrease?.(e, recipe().id)}>
                        <Text class="font-display text-2xl font-bold leading-none">{t("rpg.economy.minus")}</Text>
                      </Button>
                      <Text class="min-w-control text-center font-display text-2xl font-bold tabular-nums" cue="beat" cueKey={props.quantity}>
                        {`×${formatNumber(props.quantity ?? 1)}`}
                      </Text>
                      <Button size="md" variant="ghost" label={t("rpg.economy.more")} disabled={!(props.canIncrease ?? false) || locked()} onPress={(e) => props.onIncrease?.(e, recipe().id)}>
                        <Text class="font-display text-2xl font-bold leading-none">{t("rpg.economy.plus")}</Text>
                      </Button>
                    </View>
                    <Show when={props.cost}>
                      <View class="flex-row items-center gap-xs">
                        <Icon class="size-icon-lg text-gold" name="coin" />
                        <Text class="font-display text-2xl font-bold tabular-nums text-fg">{props.cost}</Text>
                      </View>
                    </Show>
                    <Button
                      variant="primary"
                      size="lg"
                      class="@Layout.fill min-w-4xl"
                      action="confirm"
                      busy={props.busy}
                      hold={props.hold}
                      disabled={!recipe().canCraft || locked()}
                      label={t("rpg.craft.make")}
                      onPress={(e) => props.onCraft?.(e, recipe().id)}
                    >
                      <Text class="whitespace-nowrap">{(props.hold ?? 0) > 0 ? t("rpg.craft.hold") : t("rpg.craft.make")}</Text>
                    </Button>
                  </View>
                </View>
              );
            }}
          </Show>
        </View>
      </Show>
    </View>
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
      { id: "draught", name: "Greater healing draught", icon: "potion", rarity: "rare", description: "Restores 480 health over 4 seconds.", canCraft: true, reason: "", held: "You hold 5", yield: 2, category: "potions", stats: [{ label: "Heal", value: "+480", trend: "up" }, { label: "Duration", value: "4 s" }, { label: "Cooldown", value: "12 s" }] },
      { id: "tonic", name: "Aether tonic", icon: "drop", rarity: "uncommon", description: "Replenishes 160 mana.", canCraft: true, reason: "", held: "You hold 2", category: "potions" },
      { id: "elixir", name: "Storm elixir", icon: "bolt", rarity: "epic", description: "Lightning damage +35% for 60 s.", canCraft: false, reason: "Missing Storm crystal", held: "", category: "potions" },
      { id: "phial", name: "Phoenix phial", icon: "flame", rarity: "legendary", description: "Revive once with half health.", canCraft: false, reason: "Requires Alchemy 8", held: "", category: "potions" },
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
