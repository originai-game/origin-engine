import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { Tab, Tabs } from "../../controls/tabs";
import { GameTile } from "../base/game-tile";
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
  /** Ink of the value: neutral (default), gold, accent, success or danger. */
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
  /** Item rarity, the rim of its slot: common, uncommon, rare, epic, legendary or mythic; omitted or unknown is common. */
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
  /** Newly discovered: a New word at its row's end (only when discovered). Default false. */
  fresh?: boolean;
  /** Rarity rim of its slot and art plate: common, uncommon, rare, epic, legendary or mythic; omitted or unknown is common. */
  rarity?: string;
  /** Where it is found, a line under its name on the page; omitted hides it. */
  location?: string;
  /** How many times the player has defeated it, a count beside where it is found; 0 or omitted hides it. */
  defeated?: number;
  /** Weaknesses, one word each in the danger ink (Fire, Frost); empty or omitted hides the section. */
  weaknesses?: ReadonlyArray<string>;
  /** Items it drops; empty or omitted hides the section. */
  drops?: ReadonlyArray<CodexDrop>;
  /** Figures as ruled rows in two columns; empty or omitted hides the section. */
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
  /** Optional kicker under the heading on the band; omitted or empty hides it. */
  kicker?: string;
  /** Category filter tabs in the strip, each with its count (e.g. Bestiary, Relics, Regions), after a built-in "All" tab. */
  categories: ReadonlyArray<CodexCategory>;
  /** Controlled active category id (`"all"` or a category id); omitted, the panel tracks it itself from `"all"`. The foot band's discovery meter counts the shown category. */
  category?: string;
  /** All codex entries across categories. */
  entries: ReadonlyArray<CodexEntry>;
  /** Controlled selected entry id; omitted, the panel tracks it itself. An id not in the shown category falls back to its first entry. */
  selected?: string;
  /** A category tab picked: the event and the category id (`"all"` for the All tab). */
  onCategory?: (e: UiEvent, categoryId: string) => void;
  /** An entry row pressed (discovered or not): the event and the entry's id. */
  onSelect?: (e: UiEvent, entryId: string) => void;
}

function section(title: string) {
  return (
    <View class="flex-row items-center gap-3" role="heading" level={3}>
      <Text class={`whitespace-nowrap ${packClass("CodexPanel", "section")}`}>{title}</Text>
      <View class={`@Layout.fill ${packClass("CodexPanel", "rule")}`} />
    </View>
  );
}

/**
 * The player's encyclopaedia of the creatures, relics and places found:
 * entries by category, how much is discovered, and the selected entry's
 * lore, stats, weaknesses and drops. A window: category tabs with their
 * counts in its strip; its body the entries as rows (a slot with the
 * entry's art, its name and line, the selected one lit by the selection
 * bar; an undiscovered one a sunk slot with a lock and a quiet name) beside
 * the entry's page in a well: an art plate, its name and line, where it is
 * found and how often defeated, its weaknesses in the danger ink, its
 * dossier as ruled figure rows, its lore and its drops as item slots; an
 * undiscovered page only a lock and how to find it. The foot band carries
 * the discovery meter. Narrow, the page falls under the list.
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
  const title = () => props.title || t("rpg.codex.title");

  return (
    <Panel
      class={`@container/codex-panel @Layout.fill w-full ${props.class ?? ""}`}
      variant="flush"
      icon="book"
      title={title()}
      subtitle={props.kicker ?? ""}
      strip={() => (
        <Tabs
          scrollable
          label={title()}
          value={activeCategory()}
          onValueChange={(v, d) => {
            localCategory.set(v);
            props.onCategory?.(d.event ?? apiEvent(world, "select"), v);
          }}
        >
          <Tab value="all" badge={formatNumber(props.entries.length)}>
            <Text>{t("rpg.codex.all")}</Text>
          </Tab>
          <For each={props.categories} key={(c) => c.id}>
            {(c) => (
              <Tab value={c().id} badge={formatNumber(props.entries.filter((e) => e.category === c().id).length)}>
                <Show when={c().icon}>
                  <Icon class="size-icon" name={c().icon!} />
                </Show>
                <Text>{c().label}</Text>
              </Tab>
            )}
          </For>
        </Tabs>
      )}
      footer={() => (
        <>
          <Text class={`whitespace-nowrap ${packClass("CodexPanel", "foot-label")}`}>
            {t("rpg.codex.discovered", { count: formatNumber(discovery().count), total: formatNumber(discovery().total) })}
          </Text>
          <Progress class="w-pane-xs max-w-1/3" value={discovery().pct} label={title()} />
          <Text class={`whitespace-nowrap ${packClass("CodexPanel", "foot-figure")}`}>{`${discovery().pct}%`}</Text>
        </>
      )}
    >
      <Show
        when={visibleEntries().length > 0}
        fallback={
          <View class="@Layout.fill min-h-5xl items-center justify-center p-lg">
            <Text class={packClass("CodexPanel", "empty")}>{t("rpg.codex.empty")}</Text>
          </View>
        }
      >
        <View class="@container/codex-body @Layout.fill min-h-0 w-full">
          <View class="@Layout.fill min-h-0 w-full flex-row gap-5 p-5 @max-xxl/codex-body:flex-col @max-xxl/codex-body:gap-4 @max-xxl/codex-body:p-4">
            <View class="w-1/2 shrink-0 min-h-0 min-w-0 @max-xxl/codex-body:w-full @max-xxl/codex-body:h-2/5">
              <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-0.5 py-1">
                <View class="w-full gap-0.5" role="listbox" label={title()}>
                  <For each={visibleEntries()} key={(entry) => entry.id}>
                    {(entry) => {
                      const isSelected = () => entry().id === activeSelectedId();
                      return (
                        <View
                          role="option"
                          tabIndex={0}
                          selected={isSelected()}
                          label={entry().discovered ? entry().name : t("rpg.codex.undiscovered")}
                          class={`group/row flex-row items-center gap-md ps-2 pe-3 py-2 ${packClass("CodexPanel", "entry")}`}
                          data-locked={!entry().discovered}
                          onPress={(e) => {
                            localSelected.set(entry().id);
                            props.onSelect?.(e, entry().id);
                          }}
                        >
                          <GameTile
                            size="sm"
                            icon={entry().icon}
                            {...((entry().image ?? 0) !== 0 && entry().discovered ? { image: entry().image } : {})}
                            name={entry().discovered ? entry().name : t("rpg.codex.undiscovered")}
                            rarity={entry().discovered ? rarityOf(entry().rarity) : ""}
                            locked={!entry().discovered}
                          />
                          <View class="@Layout.fill min-w-0 gap-1">
                            <Text class={`truncate ${packClass("CodexPanel", "name")}`}>
                              {entry().discovered ? entry().name : t("rpg.codex.lockedName")}
                            </Text>
                            <Text class={`truncate ${packClass("CodexPanel", "line")}`}>
                              {entry().discovered ? (entry().subtitle ?? "") : t("rpg.codex.undiscovered")}
                            </Text>
                          </View>
                          <Show when={entry().discovered && entry().fresh}>
                            <Text class={`@Layout.content ${packClass("CodexPanel", "new")}`}>{t("rpg.codex.new")}</Text>
                          </Show>
                        </View>
                      );
                    }}
                  </For>
                </View>
              </Scroll>
            </View>
            <View class="@Layout.fill min-h-0 min-w-0">
              <Show
                when={selectedEntry()}
                fallback={
                  <View class={`@Layout.fill items-center justify-center p-lg ${packClass("CodexPanel", "page")}`}>
                    <Text class={packClass("CodexPanel", "empty")}>{t("rpg.codex.selectPrompt")}</Text>
                  </View>
                }
              >
                {(entry) => (
                  <View class={`@Layout.fill min-h-0 ${packClass("CodexPanel", "page")}`}>
                    <Show
                      when={entry().discovered}
                      fallback={
                        <View class="@Layout.fill flex-col items-center justify-center text-center gap-md p-lg">
                          <GameTile size="lg" icon={entry().icon} name={t("rpg.codex.undiscovered")} locked />
                          <Text class={packClass("CodexPanel", "kicker")}>{t("rpg.codex.undiscovered")}</Text>
                          <Text class={packClass("CodexPanel", "title")}>{t("rpg.codex.lockedName")}</Text>
                          <Text class={`max-w-pane-sm text-center ${packClass("CodexPanel", "lore")}`}>{entry().hint || t("rpg.codex.lockedBody")}</Text>
                        </View>
                      }
                    >
                      <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-5 p-5">
                        <View class="flex-row items-center gap-md">
                          <View class={`relative size-3xl @Layout.content items-center justify-center overflow-hidden ${packClass("CodexPanel", "art")} ${packClass("Tile", "rarity", rarityOf(entry().rarity))}`}>
                            <Show
                              when={(entry().image ?? 0) !== 0}
                              fallback={<Icon class="size-icon-display" name={entry().icon} />}
                            >
                              <Image class="absolute inset-0 size-full object-cover" src={entry().image} />
                            </Show>
                          </View>
                          <View class="@Layout.fill min-w-0 gap-2">
                            <Show when={entry().subtitle}>
                              <Text class={packClass("CodexPanel", "kicker")}>{entry().subtitle}</Text>
                            </Show>
                            <Text class={packClass("CodexPanel", "title")} role="heading" level={2}>{entry().name}</Text>
                            <View class="flex-row flex-wrap items-center gap-x-md gap-y-xs">
                              <Show when={entry().location}>
                                <View class="flex-row items-center gap-xs">
                                  <Icon class={`size-icon-sm ${packClass("CodexPanel", "fact-icon")}`} name="map" />
                                  <Text class={`whitespace-nowrap ${packClass("CodexPanel", "fact")}`}>{entry().location}</Text>
                                </View>
                              </Show>
                              <Show when={(entry().defeated ?? 0) > 0}>
                                <View class="flex-row items-center gap-xs">
                                  <Icon class={`size-icon-sm ${packClass("CodexPanel", "fact-icon")}`} name="skull" />
                                  <Text class={`whitespace-nowrap ${packClass("CodexPanel", "fact")}`}>{t("rpg.codex.defeated", { count: formatNumber(entry().defeated ?? 0) })}</Text>
                                </View>
                              </Show>
                            </View>
                          </View>
                        </View>

                        <Show when={(entry().weaknesses ?? []).length > 0}>
                          <View class="flex-col gap-2">
                            {section(t("rpg.codex.weaknesses"))}
                            <View class="flex-row flex-wrap gap-x-md gap-y-xs">
                              <For each={entry().weaknesses ?? []}>
                                {(w) => (
                                  <View class="flex-row items-center gap-xs">
                                    <View class={`size-dot-lg ${packClass("CodexPanel", "weakness-mark")}`} />
                                    <Text class={`whitespace-nowrap ${packClass("CodexPanel", "weakness")}`}>{w()}</Text>
                                  </View>
                                )}
                              </For>
                            </View>
                          </View>
                        </Show>

                        <Show when={(entry().stats ?? []).length > 0}>
                          <View class="flex-col gap-2">
                            {section(t("rpg.codex.stats"))}
                            <View class="@Layout.grid grid-cols-2 @max-md/codex-panel:grid-cols-1 gap-x-lg gap-y-0">
                              <For each={entry().stats ?? []} key={(s) => s.id}>
                                {(s) => (
                                  <View class={`flex-row items-baseline justify-between gap-sm py-1.5 min-w-0 ${packClass("CodexPanel", "stat")}`}>
                                    <Text class={`truncate ${packClass("CodexPanel", "stat-label")}`}>{s().label}</Text>
                                    <Text class={`whitespace-nowrap shrink-0 ${packClass("CodexPanel", "stat-value", s().tone ?? "neutral")}`}>{s().value}</Text>
                                  </View>
                                )}
                              </For>
                            </View>
                          </View>
                        </Show>

                        <View class="flex-col gap-2">
                          {section(t("rpg.codex.lore"))}
                          <Text class={packClass("CodexPanel", "lore")}>{entry().lore}</Text>
                        </View>

                        <Show when={(entry().drops ?? []).length > 0}>
                          <View class="flex-col gap-3">
                            {section(t("rpg.codex.drops"))}
                            <View class="flex-row flex-wrap gap-md">
                              <For each={entry().drops ?? []} key={(d) => d.id}>
                                {(d) => (
                                  <View class="w-art items-center">
                                    <GameTile size="sm" icon={d().icon} name={d().name} caption={d().name} showName rarity={rarityOf(d().rarity)} />
                                  </View>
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
            </View>
          </View>
        </View>
      </Show>
    </Panel>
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
