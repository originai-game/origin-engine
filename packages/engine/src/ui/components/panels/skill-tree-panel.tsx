import { For, Icon, Line, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { Tab, Tabs } from "../../controls/tabs";
import "./skill-tree-panel.en.strings.ts";

/** One branch of the tree, also a filter tab. */
export interface SkillTreeBranch {
  /** Stable key, matched against each node's `branch`; do not use `"all"`, the built-in first tab. */
  id: string;
  /** Tab text. */
  label: string;
  /** Atlas icon before the label; omitted shows none. */
  icon?: string;
  /** Points spent in the branch, from the game; shown as spent/total on its tab. */
  spent: number;
  /** Points the branch can take, from the game. */
  total: number;
}

/** One skill in the tree. */
export interface SkillTreeNode {
  /** Stable key; links, `selected` and the callbacks name the node by it. */
  id: string;
  /** Horizontal centre in the tree's view units (`SkillTreePanelProps.view`). */
  x: number;
  /** Vertical centre in the tree's view units (`SkillTreePanelProps.view`). */
  y: number;
  /** The skill's name, under its medallion and as the detail card's heading. */
  label: string;
  /** Atlas icon on the medallion. */
  icon: string;
  /** `locked` (its requirements are not met), `available` (it can be learned now) or `learned` (at least one rank). */
  state: "locked" | "available" | "learned";
  /** The medallion: `round` a passive, `hex` an active skill, `diamond` a keystone. Default `round`. */
  shape?: "round" | "hex" | "diamond";
  /** The id of its branch; omitted shows the node under every branch. */
  branch?: string;
  /** A short line under the name in the detail card (`Tier 2 · Active`); omitted hides it. */
  tier?: string;
  /** Ranks learned, a count. */
  rank: number;
  /** Ranks it can take, a count; above 1 draws rank pips; reaching it marks the node maxed. */
  maxRank: number;
  /** The next rank's cost in skill points, from the game. */
  cost: number;
  /** The game's verdict: the next rank can be learned now; only `true` enables Learn. Default false. */
  canLearn?: boolean;
  /** Why it cannot be learned, when the game says so (`Requires Solar Cleave rank 2`), in red over Learn; omitted, empty or maxed hides it. */
  blocked?: string;
  /** What the skill does, in the detail card. */
  description: string;
  /** What the next rank adds, as the game words it; omitted, empty or maxed hides it. */
  nextRank?: string;
  /** Its prerequisites as the game words them, one line each with a lock; empty or omitted hides the list. */
  requires?: ReadonlyArray<string>;
}

/** One connector between two nodes. */
export interface SkillTreeLink {
  /** Stable key. A link is drawn only while both its nodes are shown. */
  id: string;
  /** The parent node's id. */
  from: string;
  /** The child node's id. */
  to: string;
  /** Lit: the path is open (the game says which). */
  lit: boolean;
}

export interface SkillTreePanelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Panel heading (default "Skill tree"). */
  title?: string;
  /** A line under the heading (the class or discipline); omitted or empty hides it. */
  subtitle?: string;
  /** Unspent skill points, a count, in a well at the band's end. */
  availablePoints: number;
  /** Optional branches with their spent/total points, as filter tabs after a built-in "All" tab; omitted or empty hides the tabs. */
  branches?: ReadonlyArray<SkillTreeBranch>;
  /** Controlled active branch filter (`"all"` or a branch id); omitted, the panel tracks it itself from `"all"`. */
  activeBranch?: string;
  /** The nodes; none (under the current branch) says No skills available. */
  nodes: ReadonlyArray<SkillTreeNode>;
  /** Connectors between nodes, drawn under them. */
  links: ReadonlyArray<SkillTreeLink>;
  /** The tree's coordinate extent `[x, y, width, height]`; the tree stretches it over the whole stage. */
  view: readonly [number, number, number, number];
  /** Controlled selected node id; omitted, the panel tracks it itself, starting at the first available node. An id not shown falls back to the first shown node. */
  selected?: string;
  /** Whether Reset is enabled (the game's verdict); only `false` disables it. Default true. */
  canReset?: boolean;
  /** Formatted respec cost (`"500 Gold"`), after the Reset hint's label; omitted or empty shows the label alone. */
  resetCost?: string;
  /** A node pressed: the event and the node's id. */
  onSelect?: (e: UiEvent, nodeId: string) => void;
  /** A branch tab picked: the event and the branch id (`"all"` for the All tab). */
  onBranch?: (e: UiEvent, branchId: string) => void;
  /** Learn (or rank up) the node: the detail's Learn button (when `canLearn` and not maxed), with the event and the node's id. */
  onUnlock?: (e: UiEvent, nodeId: string) => void;
  /** Reset pressed in the foot band, or the `details` action (X, pad Y) anywhere on the panel while Reset is enabled: the event. The Reset hint is only shown when this is given. */
  onReset?: (e: UiEvent) => void;
}

/** The node's medallion slot: round, hex or diamond (unknown is round). */
const nodeClass = (n: SkillTreeNode) => packClass("SkillTree", "node", n.shape === "hex" || n.shape === "diamond" ? n.shape : "round");

function stateLabel(node: SkillTreeNode): string {
  if (node.maxRank > 0 && node.rank >= node.maxRank) return t("rpg.skillTree.maxed");
  if (node.state === "learned") return t("rpg.skillTree.unlocked");
  if (node.state === "available") return t("rpg.skillTree.available");
  return t("rpg.skillTree.locked");
}

/**
 * The player's skills as a tree to spend points in: which are learned, open
 * or locked, their ranks, the unspent points, and the chosen skill's details
 * with Learn. A window: the band with the tree's name and the unspent points
 * in a well at its end, the branch tabs (spent / total raised after each) in
 * the strip; the body a stage recess where each skill is an outlined slot
 * (round passives, hex actives, diamond keystones; locked sunk, available
 * steel and pulsing, learned gilt) with diamond rank pips, joined by links
 * gilt where the path is open; beside it the chosen skill's detail in a
 * well: its slot large, name, tier, state in words and rank, what it does,
 * its next rank, what it needs, and a gold Learn with the cost; and the foot
 * band's hints (Learn, Reset with its cost). Narrow, the detail stacks under
 * the stage. Every verdict (state, canLearn, cost) comes from the game; the
 * panel reports select, branch, learn and reset.
 *
 * Also known as: talent tree, skill screen, perk tree, ability tree, passive tree, upgrade tree, tech tree.
 */
export function SkillTreePanel(props: SkillTreePanelProps) {
  const world = useWorld();
  const localBranch = createSignal(props.activeBranch ?? "all");
  const localSelected = createSignal(props.selected ?? props.nodes.find((n) => n.state === "available")?.id ?? props.nodes[0]?.id ?? "");
  const currentBranch = () => props.activeBranch ?? localBranch();
  const title = () => props.title || t("rpg.skillTree.title");

  const visibleNodes = createMemo(() => {
    const br = currentBranch();
    if (!br || br === "all") return props.nodes;
    return props.nodes.filter((n) => !n.branch || n.branch === br);
  });
  const byId = createMemo(() => new Map(visibleNodes().map((n) => [n.id, n])));
  const visibleLinks = createMemo(() => props.links.filter((l) => byId().has(l.from) && byId().has(l.to)));
  const activeSelectedId = createMemo(() => {
    const picked = props.selected ?? localSelected();
    if (picked && byId().has(picked)) return picked;
    return visibleNodes()[0]?.id ?? "";
  });
  const selectedNode = createMemo(() => props.nodes.find((n) => n.id === activeSelectedId()));
  const left = (x: number) => `${((x - props.view[0]) / Math.max(props.view[2], 1)) * 100}%`;
  const top = (y: number) => `${((y - props.view[1]) / Math.max(props.view[3], 1)) * 100}%`;
  const pick = (e: UiEvent, id: string) => {
    localSelected.set(id);
    props.onSelect?.(e, id);
  };
  const learnable = () => {
    const n = selectedNode();
    return Boolean(n) && n!.canLearn === true && !(n!.maxRank > 0 && n!.rank >= n!.maxRank);
  };

  return (
    <Panel
      class={`@Layout.fill w-full ${props.class ?? ""}`}
      variant="tight"
      icon="skillTree"
      title={title()}
      subtitle={props.subtitle ?? ""}
      headerActions={() => (
        <View class={`@Layout.content ${packClass("SkillTree", "points")}`} role="status" label={t("rpg.skillTree.points", { points: formatNumber(props.availablePoints) })}>
          <Text class={packClass("SkillTree", "points-label")}>{t("rpg.skillTree.pointsLabel")}</Text>
          <Text class={packClass("SkillTree", "points-figure")} cue="beat" cueKey={props.availablePoints}>{formatNumber(props.availablePoints)}</Text>
        </View>
      )}
      strip={(props.branches ?? []).length > 0 ? () => (
        <Tabs
          scrollable
          class="@Layout.text"
          label={title()}
          value={currentBranch()}
          onValueChange={(v, d) => {
            localBranch.set(v);
            props.onBranch?.(d.event ?? apiEvent(world, "select"), v);
          }}
        >
          <Tab class="@Layout.content px-sm gap-xs" value="all">
            <Text class="whitespace-nowrap">{t("rpg.skillTree.all")}</Text>
          </Tab>
          <For each={props.branches ?? []} key={(b) => b.id}>
            {(b) => (
              <Tab class="@Layout.content px-sm gap-xs" value={b().id}>
                <Show when={b().icon}>
                  <Icon class="size-icon" name={b().icon!} />
                </Show>
                <Text class="whitespace-nowrap">{b().label}</Text>
                <Text class={packClass("Tab", "count")}>{`${formatNumber(b().spent)}/${formatNumber(b().total)}`}</Text>
              </Tab>
            )}
          </For>
        </Tabs>
      ) : undefined}
      footer={() => (
        <HintBar
          class="ms-auto"
          hints={[
            ...(learnable() ? [{ action: "confirm", label: selectedNode()!.rank > 0 ? t("rpg.skillTree.upgrade") : t("rpg.skillTree.unlock"), onPress: (e: UiEvent) => props.onUnlock?.(e, selectedNode()!.id) }] : []),
            ...(props.onReset && props.canReset !== false
              ? [{ action: "details", label: props.resetCost ? `${t("rpg.skillTree.reset")} · ${props.resetCost}` : t("rpg.skillTree.reset"), onPress: (e: UiEvent) => props.onReset?.(e) }]
              : []),
          ]}
        />
      )}
    >
      <View
        class="@container/skill-tree @Layout.fill w-full"
        onAction={props.onReset && props.canReset !== false ? { details: (e) => props.onReset?.(e) } : undefined}
      >
        <Show
          when={visibleNodes().length > 0}
          fallback={
            <View class={`@Layout.fill items-center justify-center p-lg ${packClass("SkillTree", "stage")}`} role="status">
              <Text class={packClass("SkillTree", "empty")}>{t("rpg.skillTree.empty")}</Text>
            </View>
          }
        >
          <View class="@Layout.fill min-h-0 flex-row gap-md @max-xxl/skill-tree:flex-col">
            <View class={`relative @Layout.fill min-w-0 min-h-6xl overflow-hidden ${packClass("SkillTree", "stage")}`}>
              <View class="absolute inset-xxl @max-md/skill-tree:inset-xl">
                <For each={visibleLinks()} key={(l) => l.id}>
                  {(l) => {
                    const a = () => byId().get(l().from)!;
                    const b = () => byId().get(l().to)!;
                    return (
                      <Line
                        class={`absolute inset-0 size-full ${packClass("SkillTree", "link")}`}
                        points={[a().x, a().y, b().x, b().y]}
                        viewBox={props.view}
                        fit="fill"
                        data-lit={l().lit}
                      />
                    );
                  }}
                </For>
                <For each={visibleNodes()} key={(n) => n.id}>
                  {(n) => (
                    <View
                      class="group/node absolute -translate-x-1/2 -translate-y-1/2 items-center gap-xs w-action"
                      style={{ left: left(n().x), top: top(n().y) }}
                    >
                      <View
                        class={`relative size-xl @max-md/skill-tree:size-lg items-center justify-center focus-visible:@Focus.ring ${nodeClass(n())}`}
                        role="button"
                        tabIndex={0}
                        label={n().label}
                        valueText={`${stateLabel(n())}, ${t("rpg.skillTree.rank", { rank: formatNumber(n().rank), max: formatNumber(n().maxRank) })}`}
                        selected={n().id === activeSelectedId()}
                        onPress={(e) => pick(e, n().id)}
                        data-locked={n().state === "locked"}
                        data-available={n().state === "available"}
                        data-learned={n().state === "learned"}
                      >
                        <Icon class={`size-icon-xl @max-md/skill-tree:size-icon-lg ${packClass("SkillTree", "node-icon")}`} name={n().state === "locked" ? "lock" : n().icon} data-locked={n().state === "locked"} />
                      </View>
                      <Show when={n().maxRank > 1}>
                        <View class="flex-row items-center gap-1" label={t("rpg.skillTree.rank", { rank: formatNumber(n().rank), max: formatNumber(n().maxRank) })}>
                          <For each={Array.from({ length: n().maxRank }, (_, i) => i)}>
                            {(i) => <View class={`size-dot ${packClass("SkillTree", "pip")}`} data-on={i() < n().rank} />}
                          </For>
                        </View>
                      </Show>
                      <Text class={`text-center ${packClass("SkillTree", "label")}`} data-locked={n().state === "locked"} data-selected={n().id === activeSelectedId()}>{n().label}</Text>
                    </View>
                  )}
                </For>
              </View>
            </View>

            <Show
              when={selectedNode()}
              fallback={
                <View class={`w-pane-xs @max-xxl/skill-tree:w-full items-center justify-center p-lg ${packClass("SkillTree", "detail")}`}>
                  <Text class={`text-center ${packClass("SkillTree", "empty")}`}>{t("rpg.skillTree.selectPrompt")}</Text>
                </View>
              }
            >
              {(node) => {
                const maxed = () => node().maxRank > 0 && node().rank >= node().maxRank;
                return (
                  <View class={`w-pane-xs @max-xxl/skill-tree:w-full @Layout.content flex-col gap-md p-lg @max-xxl/skill-tree:p-md ${packClass("SkillTree", "detail")}`}>
                    <View class="flex-row items-center gap-md" cue="pop" cueKey={node().id}>
                      <View
                        class={`@Layout.content size-xxl @max-xxl/skill-tree:size-xl items-center justify-center ${nodeClass(node())}`}
                        data-locked={node().state === "locked"}
                        data-available={node().state === "available"}
                        data-learned={node().state === "learned"}
                      >
                        <Icon class={`size-icon-display @max-xxl/skill-tree:size-icon-xl ${packClass("SkillTree", "node-icon")}`} name={node().icon} data-locked={node().state === "locked"} />
                      </View>
                      <View class="@Layout.fill gap-xs">
                        <Show when={node().tier}>
                          <Text class={packClass("SkillTree", "tier")}>{node().tier}</Text>
                        </Show>
                        <Text class={packClass("SkillTree", "name")}>{node().label}</Text>
                        <View class="flex-row flex-wrap items-center gap-x-sm gap-y-xxs">
                          <Text class={packClass("SkillTree", "state")} data-state={node().state}>{stateLabel(node())}</Text>
                          <Text class={packClass("SkillTree", "rank")}>
                            {t("rpg.skillTree.rank", { rank: formatNumber(node().rank), max: formatNumber(node().maxRank) })}
                          </Text>
                        </View>
                      </View>
                    </View>
                    <View class={`w-full ${packClass("SkillTree", "rule")}`} />
                    <Scroll class="@Layout.fill w-full min-h-0 mask-scroll-y" contentClass="w-full gap-md">
                      <Text class={packClass("SkillTree", "description")}>{node().description}</Text>
                      <Show when={node().nextRank && !maxed()}>
                        <View class="flex-col gap-xs">
                          <Text class={packClass("SkillTree", "kicker")}>{t("rpg.skillTree.nextRank")}</Text>
                          <Text class={packClass("SkillTree", "description")}>{node().nextRank}</Text>
                        </View>
                      </Show>
                      <Show when={(node().requires ?? []).length > 0}>
                        <View class="flex-col gap-xs">
                          <Text class={packClass("SkillTree", "kicker", "muted")}>{t("rpg.skillTree.requires")}</Text>
                          <For each={node().requires ?? []}>
                            {(req) => (
                              <View class="flex-row items-center gap-sm">
                                <View class={`@Layout.content size-dot ${packClass("SkillTree", "bullet")}`} />
                                <Text class={packClass("SkillTree", "description")}>{req()}</Text>
                              </View>
                            )}
                          </For>
                        </View>
                      </Show>
                    </Scroll>
                    <View class="flex-col gap-sm">
                      <Show when={node().blocked && !maxed()}>
                        <Text class={`text-center ${packClass("SkillTree", "blocked")}`}>{node().blocked}</Text>
                      </Show>
                      <Button
                        variant="primary"
                        size="lg"
                        class="w-full"
                        action="confirm"
                        disabled={maxed() || node().canLearn !== true}
                        cost={maxed() ? undefined : t("rpg.skillTree.cost", { cost: formatNumber(node().cost) })}
                        onPress={(e) => props.onUnlock?.(e, node().id)}
                      >
                        <Text class="whitespace-nowrap">
                          {maxed() ? t("rpg.skillTree.maxed") : node().rank > 0 ? t("rpg.skillTree.upgrade") : t("rpg.skillTree.unlock")}
                        </Text>
                      </Button>
                    </View>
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

export const fixtures: Record<string, Partial<SkillTreePanelProps>> = {
  default: {
    title: "Vanguard Arts",
    subtitle: "Dawnblade · Level 24",
    availablePoints: 3,
    resetCost: "500 Gold",
    canReset: true,
    branches: [
      { id: "blade", label: "Blademaster", icon: "sword", spent: 6, total: 12 },
      { id: "aegis", label: "Aegis", icon: "shield", spent: 3, total: 10 },
    ],
    activeBranch: "all",
    view: [0, 0, 400, 300],
    selected: "cleave",
    nodes: [
      { id: "stance", x: 200, y: 270, label: "Dawn Stance", icon: "sword", state: "learned", shape: "round", tier: "Tier 1 · Passive", rank: 3, maxRank: 3, cost: 1, description: "Melee attack power +12%. Critical strikes restore 8 Vigor." },
      { id: "cleave", x: 100, y: 180, label: "Solar Cleave", icon: "flame", state: "learned", shape: "hex", branch: "blade", tier: "Tier 2 · Active", rank: 1, maxRank: 3, cost: 1, canLearn: true, description: "Sweep a wide arc of searing flame, dealing 165% weapon damage and applying Burn.", nextRank: "Rank 2: arc damage 205%, Burn lasts 2 s longer.", requires: ["Dawn Stance"] },
      { id: "riposte", x: 200, y: 160, label: "Riposte", icon: "bolt", state: "available", shape: "round", tier: "Tier 2 · Passive", rank: 0, maxRank: 2, cost: 1, canLearn: true, description: "After a perfect block, your next strike deals 40% more damage.", nextRank: "Rank 1: +40% damage on the strike after a perfect block.", requires: ["Dawn Stance"] },
      { id: "bulwark", x: 300, y: 180, label: "Iron Bulwark", icon: "shield", state: "learned", shape: "round", branch: "aegis", tier: "Tier 2 · Passive", rank: 2, maxRank: 3, cost: 1, canLearn: true, description: "Block mitigation +14%; reflect 30% of mitigated melee damage.", nextRank: "Rank 3: mitigation 20% and brief stagger immunity.", requires: ["Dawn Stance"] },
      { id: "flare", x: 60, y: 80, label: "Sunflare", icon: "sparkles", state: "available", shape: "hex", branch: "blade", tier: "Tier 3 · Active", rank: 0, maxRank: 3, cost: 2, canLearn: true, description: "Hurl a lance of light that pierces up to three enemies.", requires: ["Solar Cleave"] },
      { id: "nova", x: 150, y: 40, label: "Ember Nova", icon: "fire", state: "locked", shape: "diamond", branch: "blade", tier: "Tier 4 · Keystone", rank: 0, maxRank: 1, cost: 3, blocked: "Requires Solar Cleave rank 2", description: "Every third Solar Cleave detonates all Burn stacks in a ring of fire.", requires: ["Solar Cleave rank 2", "Sunflare"] },
      { id: "ward", x: 340, y: 80, label: "Warding Light", icon: "heart", state: "available", shape: "round", branch: "aegis", tier: "Tier 3 · Passive", rank: 0, maxRank: 2, cost: 2, canLearn: false, blocked: "Not enough skill points", description: "Blocking heals you for 3% of maximum health.", requires: ["Iron Bulwark"] },
      { id: "oath", x: 260, y: 40, label: "Unbroken Oath", icon: "crown", state: "locked", shape: "diamond", branch: "aegis", tier: "Tier 4 · Keystone", rank: 0, maxRank: 1, cost: 3, blocked: "Requires Iron Bulwark rank 3", description: "A lethal blow leaves you at 1 HP behind a barrier for 4 s (90 s cooldown).", requires: ["Iron Bulwark rank 3"] },
    ],
    links: [
      { id: "l1", from: "stance", to: "cleave", lit: true },
      { id: "l2", from: "stance", to: "riposte", lit: true },
      { id: "l3", from: "stance", to: "bulwark", lit: true },
      { id: "l4", from: "cleave", to: "flare", lit: true },
      { id: "l5", from: "cleave", to: "nova", lit: false },
      { id: "l6", from: "flare", to: "nova", lit: false },
      { id: "l7", from: "bulwark", to: "ward", lit: true },
      { id: "l8", from: "bulwark", to: "oath", lit: false },
    ],
    onSelect: press,
    onBranch: press,
    onUnlock: press,
    onReset: press,
  },
  keystone: {
    title: "Vanguard Arts",
    subtitle: "Dawnblade · Level 24",
    availablePoints: 0,
    view: [0, 0, 400, 300],
    selected: "nova",
    nodes: [
      { id: "stance", x: 200, y: 260, label: "Dawn Stance", icon: "sword", state: "learned", rank: 3, maxRank: 3, cost: 1, description: "Melee attack power +12%." },
      { id: "cleave", x: 120, y: 150, label: "Solar Cleave", icon: "flame", state: "learned", shape: "hex", rank: 3, maxRank: 3, cost: 1, description: "Sweep a wide arc of searing flame." },
      { id: "nova", x: 200, y: 50, label: "Ember Nova", icon: "fire", state: "locked", shape: "diamond", rank: 0, maxRank: 1, cost: 3, blocked: "Not enough skill points", tier: "Tier 4 · Keystone", description: "Every third Solar Cleave detonates all Burn stacks.", requires: ["Solar Cleave rank 3"] },
      { id: "bulwark", x: 280, y: 150, label: "Iron Bulwark", icon: "shield", state: "available", rank: 0, maxRank: 3, cost: 1, canLearn: false, description: "Block mitigation +14%." },
    ],
    links: [
      { id: "a", from: "stance", to: "cleave", lit: true },
      { id: "b", from: "cleave", to: "nova", lit: true },
      { id: "c", from: "stance", to: "bulwark", lit: false },
    ],
    onUnlock: press,
  },
  empty: { title: "Vanguard Arts", availablePoints: 0, nodes: [], links: [], view: [0, 0, 360, 240] },
};

export const actions = { confirm: "Learn skill", details: "Reset tree" } as const;
