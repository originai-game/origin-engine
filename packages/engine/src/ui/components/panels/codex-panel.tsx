import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Progress } from "../../controls/progress";
import { Tab, Tabs } from "../../controls/tabs";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { EmptyState } from "../base/empty-state";
import "./codex-panel.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

/** One category tab. */
export interface CodexCategory {
  /** Stable key, matched against each entry's `category`; do not use `"all"`, the built-in first tab. */
  id: string;
  /** Tab text. */
  label: string;
  /** Atlas icon before the label; omitted shows none. */
  icon?: string;
}

/** One figure in an entry's dossier. */
export interface CodexStat {
  /** Stable key. */
  id: string;
  /** What it measures (Health, Armor). */
  label: string;
  /** The figure as the game formats it (18,400). */
  value: string;
  /** Colour of the value: neutral (default), gold, accent, success or danger. */
  tone?: "neutral" | "gold" | "accent" | "success" | "danger";
}

/** One item an entry drops. */
export interface CodexDrop {
  /** Stable key. */
  id: string;
  /** Item name. */
  name: string;
  /** Atlas icon. */
  icon: string;
  /** Item rarity; legendary and epic tint the badge, anything else (or omitted) is plain. */
  rarity?: string;
}

/** One codex entry: a creature, relic, place or anything the game records. */
export interface CodexEntry {
  /** Stable key; `selected` and `onSelect` name the entry by it. */
  id: string;
  /** The id of the category it belongs to. */
  category: string;
  /** Entry name; hidden (shown as a locked name) until discovered. */
  name: string;
  /** A short line under the name (Sunken Colossus · Boss); omitted hides it. */
  subtitle?: string;
  /** Atlas icon; shown as a faint locked silhouette until discovered. */
  icon: string;
  /** Art drawn in place of the icon once discovered; absent or 0 shows the icon. */
  image?: Texture | 0;
  /** Found by the player: false hides the name, art and dossier behind a lock and shows `hint`. */
  discovered: boolean;
  /** Newly discovered: shows a "new" badge on its card (only when discovered). Default false. */
  fresh?: boolean;
  /** Rarity frame: common, uncommon, rare, epic, legendary or mythic; omitted or unknown is common. */
  rarity?: string;
  /** Where it is found, a badge in the dossier; omitted hides it. */
  location?: string;
  /** How many times the player has defeated it, a count; 0 or omitted hides the badge. */
  defeated?: number;
  /** Weaknesses, one badge each (Fire, Frost); empty or omitted hides the section. */
  weaknesses?: ReadonlyArray<string>;
  /** Items it drops; empty or omitted hides the section. */
  drops?: ReadonlyArray<CodexDrop>;
  /** Figures in a two-column grid; empty or omitted hides the section. */
  stats?: ReadonlyArray<CodexStat>;
  /** The lore paragraph, shown once discovered. */
  lore: string;
  /** How to discover it, shown while undiscovered; empty or omitted shows a generic line. */
  hint?: string;
}

export interface CodexPanelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Codex heading (default "Codex"). */
  title?: string;
  /** Optional small kicker above the heading; omitted or empty hides it. */
  kicker?: string;
  /** Category filter tabs (e.g. Bestiary, Relics, Regions), after a built-in "All" tab. */
  categories: ReadonlyArray<CodexCategory>;
  /** Controlled active category id (`"all"` or a category id); omitted, the panel tracks it itself from `"all"`. The discovery bar counts the shown category. */
  category?: string;
  /** All codex entries across categories. */
  entries: ReadonlyArray<CodexEntry>;
  /** Controlled selected entry id; omitted, the panel tracks it itself. An id not in the shown category falls back to its first entry. */
  selected?: string;
  /** A category tab picked: the event and the category id (`"all"` for the All tab). */
  onCategory?: (e: UiEvent, categoryId: string) => void;
  /** An entry card pressed (discovered or not): the event and the entry's id. */
  onSelect?: (e: UiEvent, entryId: string) => void;
}

function statTone(tone: CodexStat["tone"]): string {
  if (tone === "gold") return "text-gold";
  if (tone === "accent") return "text-accent";
  if (tone === "success") return "text-success";
  if (tone === "danger") return "text-danger";
  return "text-fg";
}

/**
 * The player's encyclopaedia of the creatures, relics and places found:
 * entries by category, how much is discovered, and the selected entry's
 * lore, stats, weaknesses and drops. Category tabs, a discovery percentage
 * bar, an entry grid with recessed locked silhouettes for undiscovered
 * entries, and a full dossier inspector (stats, weaknesses, drops and lore).
 *
 * Also known as: bestiary, encyclopedia, lore book, compendium, monster book, collection log, glossary, almanac.
 */
export function CodexPanel(props: CodexPanelProps) {
  const world = useWorld();
  const localCategory = createSignal(props.category ?? "all");
  const localSelected = createSignal(props.selected ?? props.entries[0]?.id ?? "");

  const activeCategory = () => props.category ?? localCategory();

  const visibleEntries = createMemo(() => {
    const cat = activeCategory();
    if (!cat || cat === "all") return props.entries;
    return props.entries.filter((e) => e.category === cat);
  });

  const activeSelectedId = createMemo(() => {
    const picked = props.selected ?? localSelected();
    if (picked && visibleEntries().some((e) => e.id === picked)) return picked;
    return visibleEntries()[0]?.id ?? "";
  });

  const selectedEntry = createMemo(() => props.entries.find((e) => e.id === activeSelectedId()));

  const discovery = createMemo(() => {
    const list = visibleEntries();
    const total = list.length;
    const count = list.filter((e) => e.discovered).length;
    const pct = total > 0 ? Math.round((count / total) * 100) : 0;
    return { count, total, pct };
  });

  return (
    <View
      class={`@container/codex-panel @Layout.fill w-full flex-col gap-md p-md ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.codex.title")}
    >
      <View class={`flex-row flex-wrap items-center justify-between gap-md px-md py-sm rounded-card ${packClass("Plate", "frame", "tight")}`}>
        <View class="flex-row items-center gap-md">
          <View class="size-control rounded-card bg-accent text-accent-fg items-center justify-center shadow-glow-sm">
            <Icon class="size-icon" name="book" />
          </View>
          <View class="flex-col gap-0">
            <Show when={props.kicker}>
              <Text class="font-display text-lg font-bold text-fg-muted">
                {props.kicker}
              </Text>
            </Show>
            <Text class="font-display text-xl font-bold text-fg leading-tight">
              {props.title || t("rpg.codex.title")}
            </Text>
          </View>
        </View>

        <View class="flex-row flex-wrap items-center gap-md">
          <View class="w-4xl gap-xxs">
            <View class="flex-row items-center justify-between gap-xs">
              <Text class="text-sm font-semibold text-fg-muted">
                {t("rpg.codex.discovered", {
                  count: formatNumber(discovery().count),
                  total: formatNumber(discovery().total),
                })}
              </Text>
              <Text class="text-sm font-bold tabular-nums text-gold">
                {`${discovery().pct}%`}
              </Text>
            </View>
            <Progress size="sm" value={discovery().pct} label={props.title || t("rpg.codex.title")} />
          </View>

          <Tabs
            scrollable
            variant="pills"
            label={props.title || t("rpg.codex.title")}
            value={activeCategory()}
            onValueChange={(v, d) => {
              localCategory.set(v);
              props.onCategory?.(d.event ?? apiEvent(world, "select"), v);
            }}
          >
            <Tab class="@Layout.content px-sm gap-xs" value="all">
              <Text class="whitespace-nowrap">{t("rpg.codex.all")}</Text>
            </Tab>
            <For each={props.categories} key={(c) => c.id}>
              {(c) => (
                <Tab class="@Layout.content px-sm gap-xs" value={c().id}>
                  <Show when={c().icon}>
                    <Icon class="size-icon-xs" name={c().icon!} />
                  </Show>
                  <Text class="whitespace-nowrap">{c().label}</Text>
                </Tab>
              )}
            </For>
          </Tabs>
        </View>
      </View>

      <Show
        when={visibleEntries().length > 0}
        fallback={
          <View class="@Layout.fill items-center justify-center p-lg">
            <EmptyState icon="book" title={t("rpg.codex.empty")} />
          </View>
        }
      >
        <AdaptiveSplit
          at="md"
          proportion="even"
          class="@Layout.fill"
          gridClass="gap-md"
          start={() => (
            <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="p-xxs">
              <View class="@Layout.grid grid-cols-3 @max-md/codex-panel:grid-cols-2 auto-rows-auto content-start gap-sm w-full" role="listbox" label={props.title || t("rpg.codex.title")}>
                <For each={visibleEntries()} key={(entry) => entry.id}>
                  {(entry) => {
                    const isSelected = () => entry().id === activeSelectedId();
                    const tier = () => rarityOf(entry().rarity);
                    return (
                      <View
                        role="option"
                        tabIndex={0}
                        selected={isSelected()}
                        label={entry().discovered ? entry().name : t("rpg.codex.undiscovered")}
                        class={`relative flex-col items-center text-center p-sm gap-xs rounded-card transition duration-control focus-visible:@Focus.ring ${
                          entry().discovered
                            ? `${packClass("Plate", "frame", "tight")} ${isSelected() ? "ring-regular ring-focus bg-surface-raised" : "hover:bg-surface-hover"}`
                            : `bg-well/80 border border-border shadow-sunk ${isSelected() ? "ring-regular ring-focus" : "hover:bg-surface-hover/50"}`
                        }`}
                        onPress={(e) => {
                          localSelected.set(entry().id);
                          props.onSelect?.(e, entry().id);
                        }}
                      >
                        <View
                          class={`relative size-xxl items-center justify-center overflow-hidden ${
                            entry().discovered
                              ? `${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())}`
                              : "rounded-control bg-surface-sunk border border-border-muted"
                          }`}
                        >
                          <Show
                            when={entry().discovered}
                            fallback={
                              <>
                                <Icon class="size-icon-xxl text-fg-subtle opacity-20" name={entry().icon} />
                                <View class="absolute inset-0 items-center justify-center pointer-events-none">
                                  <Icon class="size-icon text-fg-muted" name="lock" />
                                </View>
                              </>
                            }
                          >
                            <Show
                              when={(entry().image ?? 0) !== 0}
                              fallback={<Icon class="size-icon-xxl text-fg" name={entry().icon} />}
                            >
                              <Image class="absolute inset-0 size-full object-cover" src={entry().image} />
                            </Show>
                          </Show>
                        </View>

                        <Text class={`text-sm font-bold line-clamp-1 max-w-full ${entry().discovered ? "text-fg" : "text-fg-subtle"}`}>
                          {entry().discovered ? entry().name : t("rpg.codex.lockedName")}
                        </Text>

                        <Show when={entry().discovered && entry().subtitle}>
                          <Text class="text-sm text-fg-muted line-clamp-1 max-w-full">
                            {entry().subtitle}
                          </Text>
                        </Show>
                        <Show when={!entry().discovered}>
                          <Text class="text-sm text-fg-subtle">
                            {t("rpg.codex.undiscovered")}
                          </Text>
                        </Show>

                        <Show when={entry().discovered && entry().fresh}>
                          <Badge tone="gold" variant="solid" class="absolute top-xs end-xs pointer-events-none">
                            <Text class="text-sm whitespace-nowrap">
                              {t("rpg.codex.new")}
                            </Text>
                          </Badge>
                        </Show>
                      </View>
                    );
                  }}
                </For>
              </View>
            </Scroll>
          )}
          end={() => (
            <Show
              when={selectedEntry()}
              fallback={
                <View class={`@Layout.fill items-center justify-center p-lg rounded-card ${packClass("Well", "frame")}`}>
                  <EmptyState icon="book" title={t("rpg.codex.selectPrompt")} />
                </View>
              }
            >
              {(entry) => (
                <View class={`@Layout.fill flex-col gap-md p-md rounded-card ${packClass("Well", "frame")}`}>
                  <Show
                    when={entry().discovered}
                    fallback={
                      <View class="@Layout.fill flex-col items-center justify-center text-center gap-md p-lg">
                        <View class="relative size-3xl rounded-capsule bg-surface-sunk border border-border items-center justify-center shadow-sunk">
                          <Icon class="size-icon-display text-fg-subtle opacity-20" name={entry().icon} />
                          <View class="absolute inset-0 items-center justify-center">
                            <Icon class="size-icon-xl text-fg-muted" name="lock" />
                          </View>
                        </View>
                        <Badge tone="neutral" variant="soft">
                          <Text class="whitespace-nowrap">
                            {t("rpg.codex.undiscovered")}
                          </Text>
                        </Badge>
                        <Text class="font-display text-xl font-bold text-fg-muted">
                          {t("rpg.codex.lockedName")}
                        </Text>
                        <Text class="text-sm text-fg-muted max-w-md text-center">
                          {entry().hint || t("rpg.codex.lockedBody")}
                        </Text>
                      </View>
                    }
                  >
                    <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-md">
                      <View class="flex-row items-center gap-md pb-sm border-b border-border-muted">
                        <View
                          class={`relative size-3xl @Layout.content items-center justify-center overflow-hidden ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", rarityOf(entry().rarity))}`}
                        >
                          <Show
                            when={(entry().image ?? 0) !== 0}
                            fallback={<Icon class="size-icon-display text-fg" name={entry().icon} />}
                          >
                            <Image class="absolute inset-0 size-full object-cover" src={entry().image} />
                          </Show>
                        </View>
                        <View class="@Layout.fill min-w-0 gap-xs">
                          <Text class="font-display text-xl font-bold text-fg leading-tight truncate">
                            {entry().name}
                          </Text>
                          <Show when={entry().subtitle}>
                            <Text class="text-sm font-semibold text-fg-muted">
                              {entry().subtitle}
                            </Text>
                          </Show>
                          <View class="flex-row flex-wrap items-center gap-xs">
                            <Show when={entry().location}>
                              <Badge tone="neutral" variant="soft">
                                <Icon class="size-icon-xxs" name="map" />
                                <Text class="whitespace-nowrap">{entry().location}</Text>
                              </Badge>
                            </Show>
                            <Show when={(entry().defeated ?? 0) > 0}>
                              <Badge tone="gold" variant="soft">
                                <Icon class="size-icon-xxs" name="skull" />
                                <Text class="tabular-nums whitespace-nowrap">
                                  {t("rpg.codex.defeated", { count: formatNumber(entry().defeated ?? 0) })}
                                </Text>
                              </Badge>
                            </Show>
                          </View>
                        </View>
                      </View>

                      <Show when={(entry().weaknesses ?? []).length > 0}>
                        <View class="flex-col gap-xs">
                          <Text class="font-display text-lg font-bold text-gold">
                            {t("rpg.codex.weaknesses")}
                          </Text>
                          <View class="flex-row flex-wrap gap-xs">
                            <For each={entry().weaknesses ?? []}>
                              {(w) => (
                                <Badge tone="danger" variant="soft">
                                  <Icon class="size-icon-xxs" name="flame" />
                                  <Text class="whitespace-nowrap">{w()}</Text>
                                </Badge>
                              )}
                            </For>
                          </View>
                        </View>
                      </Show>

                      <Show when={(entry().stats ?? []).length > 0}>
                        <View class="flex-col gap-xs">
                          <Text class="font-display text-lg font-bold text-gold">
                            {t("rpg.codex.stats")}
                          </Text>
                          <View class="@Layout.grid grid-cols-2 gap-x-md gap-y-xs">
                            <For each={entry().stats ?? []} key={(s) => s.id}>
                              {(s) => (
                                <View class="flex-row items-baseline justify-between gap-sm px-sm py-xs rounded-control bg-surface/65 border border-border-muted/70 min-w-0">
                                  <Text class="text-sm text-fg-muted truncate">{s().label}</Text>
                                  <Text class={`text-sm font-bold tabular-nums whitespace-nowrap shrink-0 ${statTone(s().tone)}`}>
                                    {s().value}
                                  </Text>
                                </View>
                              )}
                            </For>
                          </View>
                        </View>
                      </Show>

                      <View class="flex-col gap-xs">
                        <Text class="font-display text-lg font-bold text-gold">
                          {t("rpg.codex.lore")}
                        </Text>
                        <Text class="text-sm leading-relaxed text-fg">
                          {entry().lore}
                        </Text>
                      </View>

                      <Show when={(entry().drops ?? []).length > 0}>
                        <View class="flex-col gap-xs">
                          <Text class="font-display text-lg font-bold text-gold">
                            {t("rpg.codex.drops")}
                          </Text>
                          <View class="flex-row flex-wrap gap-xs">
                            <For each={entry().drops ?? []} key={(d) => d.id}>
                              {(d) => (
                                <Badge tone={d().rarity === "legendary" ? "gold" : d().rarity === "epic" ? "epic" : "neutral"} variant="soft">
                                  <Icon class="size-icon-xxs" name={d().icon} />
                                  <Text class="whitespace-nowrap">{d().name}</Text>
                                </Badge>
                              )}
                            </For>
                          </View>
                        </View>
                      </Show>
                    </Scroll>
                  </Show>
                </View>
              )}
            </Show>
          )}
        />
      </Show>
    </View>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<CodexPanelProps>> = {
  default: {
    title: "Chronicle of the Reach",
    kicker: "Bestiary & Lore",
    category: "all",
    categories: [
      { id: "bestiary", label: "Bestiary", icon: "skull" },
      { id: "relics", label: "Relics", icon: "gem" },
      { id: "regions", label: "Regions", icon: "castle" },
    ],
    selected: "warden",
    entries: [
      {
        id: "warden",
        category: "bestiary",
        name: "Harbor Warden",
        subtitle: "Sunken Colossus · Boss",
        icon: "skull",
        discovered: true,
        fresh: false,
        rarity: "legendary",
        location: "Ninefold Breakwater",
        defeated: 3,
        weaknesses: ["Fire", "Lightning"],
        stats: [
          { id: "hp", label: "Health", value: "18,400", tone: "danger" },
          { id: "armor", label: "Armor", value: "420", tone: "neutral" },
          { id: "poise", label: "Stagger", value: "160", tone: "gold" },
          { id: "xp", label: "Bounty", value: "4,800 XP", tone: "accent" },
        ],
        drops: [
          { id: "d1", name: "Ember Core", icon: "flame", rarity: "legendary" },
          { id: "d2", name: "Tidal Plate", icon: "shield", rarity: "epic" },
        ],
        lore: "Built by the coastal guild to raise the harbor chains against storm tides, the Warden still patrols the drowned sea-wall centuries after its keepers vanished.",
      },
      {
        id: "wisp",
        category: "bestiary",
        name: "Lantern Wisp",
        subtitle: "Aether Spirit",
        icon: "sparkles",
        discovered: true,
        fresh: true,
        rarity: "rare",
        location: "Fog Causeway",
        defeated: 27,
        weaknesses: ["Frost"],
        stats: [
          { id: "hp", label: "Health", value: "1,120", tone: "danger" },
          { id: "xp", label: "Bounty", value: "340 XP", tone: "accent" },
        ],
        drops: [{ id: "w1", name: "Wisp Ash", icon: "gem", rarity: "rare" }],
        lore: "Drawn to unlit braziers at dusk, these glowing wisps mimic harbor signal lamps to lure ships onto the basalt reef.",
      },
      {
        id: "astrolabe",
        category: "relics",
        name: "Brass Astrolabe",
        subtitle: "Astral Relic",
        icon: "compass",
        discovered: true,
        rarity: "epic",
        location: "Sunken Archive",
        lore: "Calibrated for stars no longer visible above the Reach, its inner ring turns toward sealed vaults beneath the tide.",
      },
      {
        id: "archive",
        category: "regions",
        name: "Sunken Archive",
        subtitle: "Flooded Citadel",
        icon: "castle",
        discovered: true,
        rarity: "rare",
        location: "Northern Reach",
        lore: "Once the grand conservatory of tides, now half-submerged beneath salt marshes and ringing with bronze bell echoes.",
      },
      {
        id: "drake",
        category: "bestiary",
        name: "Reef Drake",
        subtitle: "Coastal Predator",
        icon: "fire",
        discovered: true,
        rarity: "rare",
        location: "Outer Reef",
        lore: "Nests in the wrecks along the reef and breathes a brine-steam that blinds lookouts before it strikes.",
      },
      {
        id: "tidekey",
        category: "relics",
        name: "Tide Key",
        subtitle: "Vault Relic",
        icon: "key",
        discovered: true,
        rarity: "uncommon",
        location: "Gull Point",
        lore: "Cast from harbor-chain iron, it opens the sea gates only while the tide is at its lowest ebb.",
      },
      {
        id: "saltmarsh",
        category: "regions",
        name: "Saltmarsh",
        subtitle: "Drowned Fields",
        icon: "leaf",
        discovered: true,
        rarity: "common",
        location: "Southern Reach",
        lore: "Orchards and barley once grew here; now silverleaf and salt apples crowd the flooded lanes.",
      },
      {
        id: "leviathan",
        category: "bestiary",
        name: "Abyssal Leviathan",
        icon: "skull",
        discovered: false,
        hint: "Venture past the Outer Reef at midnight to encounter this apex threat.",
        lore: "",
      },
      {
        id: "crown",
        category: "relics",
        name: "Crown of First Dawn",
        icon: "crown",
        discovered: false,
        hint: "Complete the Ninefold Gate expedition to recover this relic.",
        lore: "",
      },
    ],
    onCategory: press,
    onSelect: press,
  },
  locked: {
    title: "Chronicle of the Reach",
    kicker: "Bestiary & Lore",
    category: "all",
    categories: [{ id: "bestiary", label: "Bestiary", icon: "skull" }],
    selected: "leviathan",
    entries: [
      {
        id: "leviathan",
        category: "bestiary",
        name: "Abyssal Leviathan",
        icon: "skull",
        discovered: false,
        hint: "Venture past the Outer Reef at midnight to encounter this apex threat.",
        lore: "",
      },
    ],
  },
};

export const actions = { confirm: "Inspect entry" } as const;
