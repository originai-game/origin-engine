import { For, Icon, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Switch } from "../../controls/switch";
import { Tab, Tabs } from "../../controls/tabs";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import { Spinner } from "../base/spinner";
import "./economy.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** A binding's key cap: hidden on touch, where no key is pressed. */
const keyCap = `@Layout.content pointer-coarse:hidden size-glyph ${packClass("RpgCrafting", "key-cap")}`;

export interface CraftingStatPreview {
  label: string;
  value: string;
  tone?: "neutral" | "accent" | "success" | "gold";
}

export interface CraftingRecipe {
  id: string;
  name: string;
  icon: string;
  description: string;
  canCraft: boolean;
  reason: string;
  rarity: string;
  held: string;
  /** Optional recipe category id matching `tabs`. */
  category?: string;
  /** Optional output stat preview rows shown in the detail pane. */
  stats?: ReadonlyArray<CraftingStatPreview>;
}

export interface CraftingIngredient {
  id: string;
  name: string;
  quantity: string;
  sufficient: boolean;
  /** Optional atlas icon for the ingredient card. */
  icon?: string;
}

export interface RpgCraftingProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The station name; empty uses Crafting. */
  title?: string;
  /** Optional category tabs; omitted derives tabs when recipes carry `category`. */
  tabs?: ReadonlyArray<{ id: string; label: string; count?: number }>;
  /** Controlled active category tab id (defaults to `"all"`). */
  tab?: string;
  /** Controlled `Craftable only` filter state. */
  craftableOnly?: boolean;
  /** Keyed recipes. Default []. */
  recipes?: ReadonlyArray<CraftingRecipe>;
  /** The selected recipe id, or empty for selection guidance. */
  selected?: string;
  /** Requirements for the selected recipe and quantity. Default []. */
  ingredients?: ReadonlyArray<CraftingIngredient>;
  /** The game-owned batch size. Default 1. */
  quantity?: number;
  /** The game permits a larger batch. Default false. */
  canIncrease?: boolean;
  /** The game permits a smaller batch. Default false. */
  canDecrease?: boolean;
  /** The game permits jumping to max batch (defaults to `canIncrease`). */
  canMax?: boolean;
  /** The complete batch cost as the game words it; empty hides it. */
  cost?: string;
  /** Recipe data is loading; existing recipes remain visible but inactive. Default false. */
  loading?: boolean;
  /** A craft is in progress; selection, quantities and crafting are inactive. Default false. */
  busy?: boolean;
  /** The game's failure message; empty hides it without discarding the selection. */
  error?: string;
  /** Category tab change handler. */
  onChoosetab?: (e: UiEvent, key?: string) => void;
  /** Craftable-only filter toggle handler. */
  onToggleCraftableOnly?: (e: UiEvent, enabled: boolean) => void;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The craft event, with the row's key where it comes from a row. */
  onCraft?: (e: UiEvent, key?: string) => void;
  /** The decrease event, with the row's key where it comes from a row. */
  onDecrease?: (e: UiEvent, key?: string) => void;
  /** The increase event, with the row's key where it comes from a row. */
  onIncrease?: (e: UiEvent, key?: string) => void;
  /** Jump to maximum craftable batch size. */
  onMax?: (e: UiEvent, key?: string) => void;
}

/**
 * Commercial RPG crafting station: category tabs + Craftable only filter,
 * rarity-framed recipe list, hero showcase with output stat preview,
 * icon-backed ingredient cards, `- / qty / + / Max` batch controls, and Craft CTA.
 */
export function RpgCrafting(props: RpgCraftingProps) {
  const world = useWorld();
  const localTab = createSignal("all");
  const localCraftableOnly = createSignal(false);

  const activeTab = () => props.tab ?? localTab();
  const craftableOnly = () => props.craftableOnly ?? localCraftableOnly();

  const resolvedTabs = createMemo(() => {
    if (props.tabs && props.tabs.length > 0) return props.tabs;
    const cats = new Map<string, number>();
    for (const r of props.recipes ?? []) {
      if (r.category) cats.set(r.category, (cats.get(r.category) ?? 0) + 1);
    }
    if (cats.size === 0) return [];
    const list: Array<{ id: string; label: string; count?: number }> = [
      { id: "all", label: t("rpg.craft.all"), count: (props.recipes ?? []).length },
    ];
    for (const [id, count] of cats) {
      list.push({ id, label: id.charAt(0).toUpperCase() + id.slice(1), count });
    }
    return list;
  });

  const filteredRecipes = createMemo(() => {
    const tab = activeTab();
    const only = craftableOnly();
    return (props.recipes ?? []).filter((r) => {
      if (only && !r.canCraft) return false;
      if (tab && tab !== "all" && r.category && r.category !== tab) return false;
      return true;
    });
  });

  const selectedRecipe = createMemo(() =>
    (props.recipes ?? []).find((r) => r.id === props.selected),
  );

  return (
    <View
      class={`@container/crafting-body @Layout.fill w-full gap-md ${packClass("RpgCrafting", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.craft.title")}
      busy={(props.loading ?? false) || (props.busy ?? false)}
    >
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("RpgCrafting", "sheen")} pointer-events-none`} />

      <View class={`flex-row flex-wrap items-end justify-between min-h-control ${packClass("RpgCrafting", "header")} w-full py-xs px-lg gap-md`}>
        <View class="gap-xxs">
          <Text class={`${packClass("RpgCrafting", "kicker")} whitespace-nowrap`}>
            {t("rpg.craft.title")}
          </Text>
          <Text class={packClass("RpgCrafting", "title")}>
            {props.title || t("rpg.craft.title")}
          </Text>
        </View>

        <Show when={(props.recipes ?? []).length > 0}>
          <View class="flex-row items-center gap-xs">
            <Text class="text-xs font-semibold uppercase tracking-kicker text-fg-muted whitespace-nowrap">
              {t("rpg.craft.craftableOnly")}
            </Text>
            <Switch
              checked={craftableOnly()}
              label={t("rpg.craft.craftableOnly")}
              disabled={(props.loading ?? false) || (props.busy ?? false)}
              onCheckedChange={(checked, d) => {
                localCraftableOnly.set(checked);
                props.onToggleCraftableOnly?.(d.event ?? apiEvent(world, "select"), checked);
              }}
            />
          </View>
        </Show>
      </View>

      <Show when={resolvedTabs().length > 0}>
        <View class="w-full px-lg">
          <Tabs
            scrollable
            label={t("rpg.craft.tabs")}
            value={activeTab()}
            onValueChange={(v, d) => {
              localTab.set(v);
              props.onChoosetab?.(d.event ?? apiEvent(world, "select"), v);
            }}
          >
            <For each={resolvedTabs()} key={(c) => c.id}>
              {(c) => (
                <Tab class="@Layout.content px-sm gap-xs" value={c().id}>
                  <Text class="whitespace-nowrap">{c().label}</Text>
                  <Show when={(c().count ?? 0) > 0}>
                    <Text class={packClass("Tab", "count")}>{formatNumber(c().count ?? 0)}</Text>
                  </Show>
                </Tab>
              )}
            </For>
          </Tabs>
        </View>
      </Show>

      <Show when={props.error}>
        <Text class={`${packClass("RpgCrafting", "error")} py-xs px-sm`} role="alert">
          {props.error}
        </Text>
      </Show>

      <Show when={(props.loading ?? false) || (props.busy ?? false)}>
        <View class={`flex-row items-center p-sm gap-sm ${packClass("Well", "frame")}`} role="status">
          <Spinner name={(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")} />
          <Text>{(props.busy ?? false) ? t("rpg.economy.busy") : t("rpg.economy.loading")}</Text>
        </View>
      </Show>

      <Show
        when={(props.recipes ?? []).length}
        fallback={
          <Show when={!(props.loading ?? false)}>
            <EmptyState icon="gear" title={t("rpg.craft.empty")} />
          </Show>
        }
      >
        <View class="@Layout.fill @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)] gap-x-lg gap-y-md w-full @max-reflow/crafting-body:flex @max-reflow/crafting-body:flex-col">
          <Scroll
            class="@Layout.fill mask-scroll-y @max-reflow/crafting-body:@Layout.pane @max-reflow/crafting-body:max-h-2/5"
            contentClass={`gap-sm ${packClass("List", "cascade")}`}
            role="listbox"
            label={t("rpg.craft.title")}
          >
            <Show
              when={filteredRecipes().length > 0}
              fallback={<EmptyState icon="gear" title={t("rpg.craft.empty")} />}
            >
              <For each={filteredRecipes()} key={(recipe) => recipe.id}>
                {(recipe) => {
                  const tier = () => rarityOf(recipe().rarity);
                  return (
                    <View
                      class={`flex-row items-center justify-start gap-xs group/row relative ${packClass("RpgCrafting", "recipe")} w-full min-h-control pe-sm ps-md py-xs ${recipe().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")} ${packClass("RpgCrafting", "recipe-state")}`}
                      role="option"
                      tabIndex={0}
                      selected={recipe().id === props.selected}
                      disabled={(props.loading ?? false) || (props.busy ?? false)}
                      onPress={(e) => props.onChoose?.(e, recipe().id)}
                      data-not-can={!recipe().canCraft}
                      data-selected={recipe().id === props.selected}
                      data-tier-uncommon={tier() === "uncommon"}
                      data-tier-rare={tier() === "rare"}
                      data-tier-epic={tier() === "epic"}
                      data-tier-legendary={tier() === "legendary"}
                      data-tier-mythic={tier() === "mythic"}
                    >
                      <View class={`absolute start-0 inset-y-xs w-indicator hidden group-data-tier-uncommon/row:block ${packClass("RpgCrafting", "tier-rail")} group-data-tier-rare/row:block group-data-tier-epic/row:block group-data-tier-legendary/row:block group-data-tier-mythic/row:block`} />
                      <View class={`absolute start-0 inset-y-0 w-indicator ${packClass("RpgCrafting", "indicator")} hidden group-data-selected/row:block`} />
                      <View class="flex-row items-center w-full gap-sm">
                        <View class={`justify-center items-center size-control @Layout.content ${packClass("RpgCrafting", "icon-well")} ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                          <Icon class={`size-icon-lg ${packClass("RpgCrafting", "icon")}`} name={recipe().icon} />
                        </View>
                        <View class="items-start text-start gap-xxs @Layout.text">
                          <Text class={packClass("RpgCrafting", "name")}>
                            {recipe().name}
                          </Text>
                          <Show when={!recipe().canCraft}>
                            <Text class={packClass("RpgCrafting", "reason")}>
                              {recipe().reason || t("rpg.economy.unavailable")}
                            </Text>
                          </Show>
                        </View>
                      </View>
                    </View>
                  );
                }}
              </For>
            </Show>
          </Scroll>

          <Show
            when={selectedRecipe()}
            fallback={<EmptyState icon="gear" title={t("rpg.craft.choose")} />}
          >
            {(recipe) => {
              const tier = () => rarityOf(recipe().rarity);
              return (
                <View
                  class={`group/tier gap-0 @max-reflow/crafting-body:@Layout.fill ${packClass("RpgCrafting", "hero")}`}
                  label={recipe().name}
                  data-tier-uncommon={tier() === "uncommon"}
                  data-tier-rare={tier() === "rare"}
                  data-tier-epic={tier() === "epic"}
                  data-tier-legendary={tier() === "legendary"}
                  data-tier-mythic={tier() === "mythic"}
                >
                  <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-md">
                    <View class={`flex-row items-center gap-md p-md rounded-card ${packClass("Well", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                      <View class={`relative size-xxl @Layout.content items-center justify-center overflow-hidden ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`}>
                        <View class={`absolute inset-0 ${packClass("RpgCrafting", "hero-glow")}`} />
                        <Icon class="relative size-icon-xxl" name={recipe().icon} />
                      </View>
                      <View class="@Layout.fill min-w-0 gap-xs">
                        <View class="flex-row flex-wrap items-center justify-between gap-xs">
                          <Text class={`${packClass("RpgCrafting", "hero-name")} truncate`}>{recipe().name}</Text>
                          <Show when={recipe().held}>
                            <Badge tone="neutral" variant="soft" class={packClass("RpgCrafting", "held")}>
                              {recipe().held}
                            </Badge>
                          </Show>
                        </View>
                        <Show when={recipe().description}>
                          <Text class={`${packClass("RpgCrafting", "description")} line-clamp-2`}>
                            {recipe().description}
                          </Text>
                        </Show>
                      </View>
                    </View>

                    <Show when={(recipe().stats ?? []).length > 0}>
                      <View class="gap-xs">
                        <Text class={`${packClass("RpgCrafting", "section")} whitespace-nowrap`}>
                          {t("rpg.craft.stats")}
                        </Text>
                        <View class={`@Layout.grid grid-cols-2 gap-x-md gap-y-xs p-sm ${packClass("Well", "frame")} rounded-card`}>
                          <For each={recipe().stats ?? []}>
                            {(s) => (
                              <View class="flex-row items-baseline justify-between gap-sm px-sm py-xs rounded-control bg-surface/60 border border-border-muted/60 min-w-0">
                                <Text class="text-xs text-fg-muted truncate">{s().label}</Text>
                                <Text
                                  class={`text-sm font-bold tabular-nums whitespace-nowrap shrink-0 ${
                                    s().tone === "gold"
                                      ? "text-gold"
                                      : s().tone === "success"
                                        ? "text-success"
                                        : s().tone === "accent"
                                          ? "text-accent"
                                          : "text-fg"
                                  }`}
                                >
                                  {s().value}
                                </Text>
                              </View>
                            )}
                          </For>
                        </View>
                      </View>
                    </Show>

                    <Show when={(props.ingredients ?? []).length}>
                      <View class="gap-xs">
                        <Text class={`${packClass("RpgCrafting", "section")} whitespace-nowrap`}>
                          {t("rpg.craft.ingredients")}
                        </Text>
                        <View class="@Layout.grid grid-cols-fill-card p-0 gap-sm">
                          <For each={props.ingredients ?? []} key={(ingredient) => ingredient.id}>
                            {(ingredient) => (
                              <View
                                class={`group/ingredient flex-row items-center py-sm px-sm gap-sm ${packClass("Well", "frame")} ${packClass("RpgCrafting", "ingredient-row")}`}
                                data-not-sufficient={!ingredient().sufficient}
                              >
                                <View class={`size-control-sm @Layout.content items-center justify-center ${packClass("Tile", "frame")}`}>
                                  <Icon class="size-icon-sm text-fg" name={ingredient().icon || "gem"} />
                                </View>
                                <View class="@Layout.text gap-xxs">
                                  <Text class={`${packClass("RpgCrafting", "ingredient")} text-xs truncate`}>
                                    {ingredient().name}
                                  </Text>
                                  <Text class={`${packClass("RpgCrafting", "quantity")} text-sm whitespace-nowrap`}>
                                    {ingredient().quantity}
                                  </Text>
                                  <Show when={!ingredient().sufficient}>
                                    <Badge tone="danger" variant="soft" class="self-start">
                                      {t("rpg.craft.missing")}
                                    </Badge>
                                  </Show>
                                </View>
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

                  <View class={`w-full pt-sm ${packClass("RpgCrafting", "footer")} gap-sm`}>
                    <View class="flex-row items-center justify-between flex-wrap gap-sm">
                      <Toolbar
                        class="flex-row items-center gap-xs"
                        label={t("rpg.economy.quantity", { quantity: props.quantity ?? 1 })}
                      >
                        <Button
                          size="sm"
                          class="min-w-control min-h-control"
                          label={t("rpg.economy.less")}
                          disabled={!(props.canDecrease ?? false) || (props.loading ?? false) || (props.busy ?? false)}
                          onPress={(e) => props.onDecrease?.(e, recipe().id)}
                        >
                          <Text>{t("rpg.economy.minus")}</Text>
                        </Button>
                        <View
                          class={`flex-row items-center justify-center min-w-control min-h-control px-sm ${packClass("RpgCrafting", "stepper")}`}
                          label={t("rpg.economy.quantity", { quantity: props.quantity ?? 1 })}
                        >
                          <Text class={`${packClass("RpgCrafting", "stepper-value")} leading-none`}>
                            {formatNumber(props.quantity ?? 1)}
                          </Text>
                        </View>
                        <Button
                          size="sm"
                          class="min-w-control min-h-control"
                          label={t("rpg.economy.more")}
                          disabled={!(props.canIncrease ?? false) || (props.loading ?? false) || (props.busy ?? false)}
                          onPress={(e) => props.onIncrease?.(e, recipe().id)}
                        >
                          <Text>{t("rpg.economy.plus")}</Text>
                        </Button>
                        <Button
                          variant="outline"
                          size="sm"
                          class="min-h-control px-md"
                          label={t("rpg.craft.max")}
                          disabled={!(props.canMax ?? props.canIncrease ?? false) || (props.loading ?? false) || (props.busy ?? false)}
                          onPress={(e) => {
                            if (props.onMax) props.onMax(e, recipe().id);
                            else props.onIncrease?.(e, recipe().id);
                          }}
                        >
                          <Text class="whitespace-nowrap">{t("rpg.craft.max")}</Text>
                        </Button>
                      </Toolbar>
                      <Show when={props.cost}>
                        <Text class={`${packClass("RpgCrafting", "cost")} whitespace-nowrap`}>
                          {props.cost}
                        </Text>
                      </Show>
                    </View>
                    <Button
                      variant="primary"
                      size="lg"
                      class="w-full"
                      disabled={!recipe().canCraft || (props.loading ?? false) || (props.busy ?? false)}
                      label={t("rpg.craft.make")}
                      onPress={(e) => props.onCraft?.(e, recipe().id)}
                      onAction={{ details: (e) => props.onCraft?.(e, recipe().id) }}
                    >
                      <Text glyph="details" class={keyCap} />
                      <Text>{t("rpg.craft.make")}</Text>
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

export const fixtures: Record<string, Partial<RpgCraftingProps>> = {
  default: {
    title: "Alchemist’s bench",
    tabs: [
      { id: "all", label: "All", count: 3 },
      { id: "potions", label: "Potions", count: 2 },
      { id: "elixirs", label: "Elixirs", count: 1 },
    ],
    tab: "all",
    recipes: [
      {
        id: "draught",
        name: "Healing draught",
        icon: "potion",
        description: "Restores 240 health over 4 s. Produces 2 draughts.",
        canCraft: true,
        reason: "",
        rarity: "uncommon",
        held: "You hold 5",
        category: "potions",
        stats: [
          { label: "Heal", value: "+240 HP", tone: "success" },
          { label: "Duration", value: "4.0 s", tone: "neutral" },
          { label: "Yield", value: "×2", tone: "gold" },
          { label: "Cooldown", value: "12 s", tone: "neutral" },
        ],
      },
      {
        id: "tonic",
        name: "Aether tonic",
        icon: "drop",
        description: "Replenishes mana and sharpens spell focus.",
        canCraft: true,
        reason: "",
        rarity: "rare",
        held: "You hold 2",
        category: "potions",
        stats: [
          { label: "Mana", value: "+160 MP", tone: "accent" },
          { label: "Spell power", value: "+15%", tone: "gold" },
        ],
      },
      {
        id: "elixir",
        name: "Storm elixir",
        icon: "bolt",
        description: "A rare catalyst is needed.",
        canCraft: false,
        reason: "Requires Alchemy 4",
        rarity: "epic",
        held: "",
        category: "elixirs",
        stats: [
          { label: "Lightning", value: "+35%", tone: "gold" },
          { label: "Duration", value: "60 s", tone: "neutral" },
        ],
      },
    ],
    selected: "draught",
    ingredients: [
      { id: "herb", name: "Silverleaf", icon: "leaf", quantity: "6 / 2", sufficient: true },
      { id: "water", name: "Pure water", icon: "drop", quantity: "4 / 1", sufficient: true },
      { id: "dust", name: "Crystal dust", icon: "gem", quantity: "3 / 1", sufficient: true },
    ],
    quantity: 1,
    canIncrease: true,
    canDecrease: false,
    canMax: true,
    cost: "10 gold",
    loading: false,
    busy: false,
    error: "",
  },
  empty: {},
  loading: { loading: true },
  busy: {
    busy: true,
    selected: "p",
    recipes: [{ id: "p", name: "Healing draught", icon: "potion", description: "Brewing a batch.", canCraft: true, reason: "", rarity: "uncommon", held: "" }],
  },
  missing: {
    selected: "e",
    recipes: [{ id: "e", name: "Storm elixir", icon: "bolt", description: "A rare catalyst is needed.", canCraft: false, reason: "Missing ingredients", rarity: "legendary", held: "" }],
    ingredients: [{ id: "c", name: "Storm crystal", icon: "gem", quantity: "0 / 1", sufficient: false }],
    error: "Not enough ingredients.",
  },
};
