import { For, Icon, Scroll, Show, Text, View, apiEvent, createMemo, createSignal, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Badge, type BadgeTone } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Progress } from "../../controls/progress";
import { Tab, Tabs } from "../../controls/tabs";
import { AdaptiveSplit } from "../../layout/adaptive-split";
import { EmptyState } from "../base/empty-state";
import { NodeGraph } from "./node-graph";
import "./skill-tree-panel.en.strings.ts";

export interface SkillTreeBranch {
  id: string;
  label: string;
  icon?: string;
  spent: number;
  total: number;
}

export interface SkillTreeNode {
  id: string;
  x: number;
  y: number;
  label: string;
  icon: string;
  state: "locked" | "available" | "active" | "done" | "current";
  shape?: "circle" | "square" | "hex" | "diamond";
  branch?: string;
  tier?: string;
  rank: number;
  maxRank: number;
  cost: number;
  description: string;
  nextRank?: string;
  requires?: ReadonlyArray<string>;
}

export interface SkillTreeLink {
  id: string;
  points: readonly number[];
  active: boolean;
}

export interface SkillTreePanelProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Panel heading (default "Skill tree"). */
  title?: string;
  /** Optional small uppercase kicker above the heading. */
  kicker?: string;
  /** Unspent skill points available to allocate. */
  availablePoints: number;
  /** Optional branches with spent/total progress metadata. */
  branches?: ReadonlyArray<SkillTreeBranch>;
  /** Controlled active branch filter (`"all"` or a branch id). */
  activeBranch?: string;
  /** Graph nodes with RPG rank, cost, and tooltip/inspector descriptions. */
  nodes: ReadonlyArray<SkillTreeNode>;
  /** Connections drawn beneath the nodes. */
  links: ReadonlyArray<SkillTreeLink>;
  /** Logical coordinate viewport `[x, y, width, height]` passed to `NodeGraph`. */
  view: readonly [number, number, number, number];
  /** Controlled selected node id. */
  selected?: string;
  /** Whether the Reset CTA is enabled (default true when any node has rank > 0). */
  canReset?: boolean;
  /** Optional formatted respec cost label (e.g. `"500 Gold"`). */
  resetCost?: string;
  onSelect?: (e: UiEvent, nodeId: string) => void;
  onBranch?: (e: UiEvent, branchId: string) => void;
  onUnlock?: (e: UiEvent, nodeId: string) => void;
  onReset?: (e: UiEvent) => void;
}

function stateBadgeTone(state: SkillTreeNode["state"]): BadgeTone {
  if (state === "done" || state === "active" || state === "current") return "success";
  if (state === "available") return "gold";
  return "neutral";
}

function stateBadgeLabel(node: SkillTreeNode): string {
  if (node.rank >= node.maxRank && node.maxRank > 0) return t("rpg.skillTree.maxed");
  if (node.state === "done" || node.state === "active" || node.state === "current") return t("rpg.skillTree.unlocked");
  if (node.state === "available") return t("rpg.skillTree.available");
  return t("rpg.skillTree.locked");
}

function nodeRarity(node: SkillTreeNode): string {
  if (node.shape === "hex" || node.shape === "diamond") return "legendary";
  if (node.state === "done" || node.state === "active") return "rare";
  if (node.state === "available") return "uncommon";
  return "common";
}

/**
 * Commercial RPG Skill Tree panel wrapping `NodeGraph`: displays unspent
 * skill points, branch mastery progress bar, interactive pan/zoom skill graph,
 * selected node inspector (rank, prerequisites, next-rank preview), and
 * Unlock / Reset CTAs.
 */
export function SkillTreePanel(props: SkillTreePanelProps) {
  const world = useWorld();
  const localBranch = createSignal(props.activeBranch ?? "all");
  const localSelected = createSignal(props.selected ?? props.nodes.find((n) => n.state === "available")?.id ?? props.nodes[0]?.id ?? "");
  const viewport = createSignal({ x: 0, y: 0, zoom: 1 });

  const currentBranch = () => props.activeBranch ?? localBranch();

  const visibleNodes = createMemo(() => {
    const br = currentBranch();
    if (!br || br === "all") return props.nodes;
    return props.nodes.filter((n) => !n.branch || n.branch === br);
  });

  const visibleNodeIds = createMemo(() => new Set(visibleNodes().map((n) => n.id)));

  const activeSelectedId = createMemo(() => {
    const picked = props.selected ?? localSelected();
    if (picked && visibleNodeIds().has(picked)) return picked;
    return visibleNodes()[0]?.id ?? "";
  });

  const selectedNode = createMemo(() => props.nodes.find((n) => n.id === activeSelectedId()));

  const progressSummary = createMemo(() => {
    const br = currentBranch();
    const matchedBranch = (props.branches ?? []).find((b) => b.id === br);
    if (matchedBranch) {
      const pct = matchedBranch.total > 0 ? Math.round((matchedBranch.spent / matchedBranch.total) * 100) : 0;
      return { spent: matchedBranch.spent, total: matchedBranch.total, pct };
    }
    const total = props.nodes.reduce((acc, n) => acc + Math.max(1, n.maxRank), 0);
    const spent = props.nodes.reduce((acc, n) => acc + Math.max(0, n.rank), 0);
    const pct = total > 0 ? Math.round((spent / total) * 100) : 0;
    return { spent, total, pct };
  });

  const hasAnySpent = createMemo(() => props.nodes.some((n) => n.rank > 0));
  const resetEnabled = () => props.canReset ?? hasAnySpent();

  const graphNodes = createMemo(() =>
    visibleNodes().map((n) => ({
      id: n.id,
      x: n.x,
      y: n.y,
      label: `${n.label} (${n.rank}/${n.maxRank})`,
      icon: n.icon,
      state: n.state,
      shape: n.shape ?? "circle",
      team: n.state === "done" || n.state === "active" ? "ally" : "",
    })),
  );

  return (
    <View
      class={`@container/skill-tree @Layout.fill w-full flex-col gap-md p-md ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("rpg.skillTree.title")}
    >
      <View class={`flex-row flex-wrap items-center justify-between gap-md px-md py-sm rounded-card ${packClass("Plate", "frame", "tight")}`}>
        <View class="flex-row items-center gap-md">
          <View class="size-control rounded-card bg-accent text-accent-fg items-center justify-center shadow-glow-sm">
            <Icon class="size-icon" name="skillTree" />
          </View>
          <View class="flex-col gap-0">
            <Show when={props.kicker}>
              <Text class="text-2xs font-bold uppercase tracking-kicker text-fg-muted">
                {props.kicker}
              </Text>
            </Show>
            <Text class="font-display text-xl font-bold text-fg leading-tight">
              {props.title || t("rpg.skillTree.title")}
            </Text>
          </View>
        </View>

        <View class="flex-row flex-wrap items-center gap-md">
          <View class="w-4xl gap-xxs">
            <View class="flex-row items-center justify-between gap-xs">
              <Text class="text-2xs font-semibold uppercase tracking-kicker text-fg-muted">
                {t("rpg.skillTree.branchProgress", {
                  spent: formatNumber(progressSummary().spent),
                  total: formatNumber(progressSummary().total),
                })}
              </Text>
              <Text class="text-2xs font-bold tabular-nums text-fg">
                {`${progressSummary().pct}%`}
              </Text>
            </View>
            <Progress size="sm" value={progressSummary().pct} label={props.title || t("rpg.skillTree.title")} />
          </View>

          <Badge tone="gold" variant="solid" class="px-md py-xs">
            <Icon class="size-icon-xs" name="star" />
            <Text class="font-bold tabular-nums whitespace-nowrap">
              {t("rpg.skillTree.points", { points: formatNumber(props.availablePoints) })}
            </Text>
          </Badge>

          <Show when={props.onReset}>
            <Button
              variant="outline"
              size="sm"
              disabled={!resetEnabled()}
              onPress={(e) => props.onReset?.(e)}
            >
              <Icon class="size-icon-xs" name="refresh" />
              <Text class="whitespace-nowrap">
                {props.resetCost ? `${t("rpg.skillTree.reset")} · ${props.resetCost}` : t("rpg.skillTree.reset")}
              </Text>
            </Button>
          </Show>
        </View>
      </View>

      <Show when={(props.branches ?? []).length > 0}>
        <Tabs
          scrollable
          variant="pills"
          label={props.title || t("rpg.skillTree.title")}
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
                  <Icon class="size-icon-xs" name={b().icon!} />
                </Show>
                <Text class="whitespace-nowrap">{b().label}</Text>
                <Text class={packClass("Tab", "count")}>
                  {`${b().spent}/${b().total}`}
                </Text>
              </Tab>
            )}
          </For>
        </Tabs>
      </Show>

      <Show
        when={visibleNodes().length > 0}
        fallback={
          <View class="@Layout.fill items-center justify-center p-lg">
            <EmptyState icon="skillTree" title={t("rpg.skillTree.empty")} />
          </View>
        }
      >
        <AdaptiveSplit
          at="md"
          proportion="wide-start"
          class="@Layout.fill"
          gridClass="gap-md"
          start={() => (
            <View class="relative @Layout.fill min-h-5xl rounded-card overflow-hidden border border-border flex-col">
              <NodeGraph
                class="@Layout.fill w-full min-h-5xl"
                name={props.title || t("rpg.skillTree.title")}
                nodes={graphNodes()}
                links={props.links}
                view={props.view}
                selected={activeSelectedId()}
                panX={viewport().x}
                panY={viewport().y}
                zoom={viewport().zoom}
                onViewportChange={(_e, next) => viewport.set(next)}
                onPick={(e, id) => {
                  localSelected.set(id);
                  props.onSelect?.(e, id);
                }}
              />
              <View class="flex-row flex-wrap items-center justify-end gap-sm px-md py-xs border-t border-border-muted bg-surface/90">
                <Badge tone="success" variant="soft">
                  <Text class="text-2xs whitespace-nowrap">{t("rpg.skillTree.unlocked")}</Text>
                </Badge>
                <Badge tone="gold" variant="soft">
                  <Text class="text-2xs whitespace-nowrap">{t("rpg.skillTree.available")}</Text>
                </Badge>
                <Badge tone="neutral" variant="soft">
                  <Text class="text-2xs whitespace-nowrap">{t("rpg.skillTree.locked")}</Text>
                </Badge>
              </View>
            </View>
          )}
          end={() => (
            <Show
              when={selectedNode()}
              fallback={
                <View class={`@Layout.fill items-center justify-center p-lg rounded-card ${packClass("Well", "frame")}`}>
                  <EmptyState icon="skillTree" title={t("rpg.skillTree.selectPrompt")} />
                </View>
              }
            >
              {(node) => {
                const isMaxed = () => node().rank >= node().maxRank && node().maxRank > 0;
                const isLocked = () => node().state === "locked";
                const affordable = () => props.availablePoints >= node().cost;
                const canUnlock = () => !isMaxed() && !isLocked() && affordable();
                return (
                  <View class={`@Layout.fill flex-col justify-between gap-md p-md rounded-card ${packClass("Well", "frame")}`}>
                    <Scroll class="@Layout.fill w-full mask-scroll-y" contentClass="gap-md">
                      <View class="flex-row items-center gap-md">
                        <View
                          class={`size-xxl @Layout.content items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", nodeRarity(node()))}`}
                        >
                          <Icon class="size-icon-xxl text-fg" name={node().icon} />
                        </View>
                        <View class="@Layout.fill min-w-0 gap-xxs">
                          <View class="flex-row flex-wrap items-center gap-xs">
                            <Badge tone={stateBadgeTone(node().state)} variant="solid">
                              <Text class="text-2xs uppercase tracking-wide whitespace-nowrap">
                                {stateBadgeLabel(node())}
                              </Text>
                            </Badge>
                            <Badge tone="neutral" variant="soft">
                              <Text class="text-2xs tabular-nums whitespace-nowrap">
                                {t("rpg.skillTree.rank", {
                                  rank: formatNumber(node().rank),
                                  max: formatNumber(node().maxRank),
                                })}
                              </Text>
                            </Badge>
                          </View>
                          <Text class="font-display text-lg font-bold text-fg leading-tight truncate">
                            {node().label}
                          </Text>
                          <Show when={node().tier}>
                            <Text class="text-xs font-semibold uppercase tracking-label text-fg-muted">
                              {node().tier}
                            </Text>
                          </Show>
                        </View>
                      </View>

                      <Text class="text-sm leading-relaxed text-fg">
                        {node().description}
                      </Text>

                      <Show when={node().nextRank && !isMaxed()}>
                        <View class="flex-col gap-xs p-sm rounded-control bg-surface/70 border border-border-muted">
                          <Text class="text-2xs font-bold uppercase tracking-kicker text-gold">
                            {t("rpg.skillTree.nextRank")}
                          </Text>
                          <Text class="text-sm font-medium text-fg">
                            {node().nextRank}
                          </Text>
                        </View>
                      </Show>

                      <Show when={(node().requires ?? []).length > 0}>
                        <View class="flex-col gap-xs">
                          <Text class="text-2xs font-bold uppercase tracking-kicker text-fg-subtle">
                            {t("rpg.skillTree.requires")}
                          </Text>
                          <View class="flex-row flex-wrap gap-xs">
                            <For each={node().requires ?? []}>
                              {(req) => (
                                <Badge tone="neutral" variant="soft">
                                  <Icon class="size-icon-xxs" name="lock" />
                                  <Text class="whitespace-nowrap">{req()}</Text>
                                </Badge>
                              )}
                            </For>
                          </View>
                        </View>
                      </Show>
                    </Scroll>

                    <View class="flex-col gap-sm pt-sm border-t border-border-muted">
                      <Show when={!isMaxed()}>
                        <View class="flex-row items-center justify-between gap-sm">
                          <Text class="text-xs font-semibold uppercase tracking-label text-fg-muted">
                            {t("rpg.skillTree.cost", { cost: formatNumber(node().cost) })}
                          </Text>
                          <Show when={!affordable() && !isLocked()}>
                            <Badge tone="danger" variant="soft">
                              <Text class="whitespace-nowrap">{t("rpg.skillTree.needPoints")}</Text>
                            </Badge>
                          </Show>
                        </View>
                      </Show>
                      <Button
                        variant="primary"
                        size="md"
                        class="w-full justify-center"
                        disabled={!canUnlock()}
                        onPress={(e) => props.onUnlock?.(e, node().id)}
                      >
                        <Icon class="size-icon-xs" name={isMaxed() ? "check" : isLocked() ? "lock" : "unlock"} />
                        <Text class="whitespace-nowrap">
                          {isMaxed()
                            ? t("rpg.skillTree.maxed")
                            : node().rank > 0
                              ? t("rpg.skillTree.upgrade")
                              : t("rpg.skillTree.unlock")}
                        </Text>
                      </Button>
                    </View>
                  </View>
                );
              }}
            </Show>
          )}
        />
      </Show>
    </View>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<SkillTreePanelProps>> = {
  default: {
    title: "Vanguard Arts",
    kicker: "Dawnblade Mastery",
    availablePoints: 3,
    resetCost: "500 Gold",
    branches: [
      { id: "blade", label: "Blademaster", icon: "sword", spent: 4, total: 8 },
      { id: "aegis", label: "Aegis", icon: "shield", spent: 2, total: 6 },
    ],
    activeBranch: "all",
    view: [0, 0, 420, 260],
    selected: "cleave",
    nodes: [
      {
        id: "stance",
        x: 45,
        y: 130,
        label: "Dawn Stance",
        icon: "sword",
        state: "done",
        shape: "circle",
        branch: "blade",
        tier: "Tier 1 · Core Passive",
        rank: 3,
        maxRank: 3,
        cost: 1,
        description: "Increases melee attack power by 12% and grants 8 Vigor on every critical strike.",
      },
      {
        id: "cleave",
        x: 170,
        y: 65,
        label: "Solar Cleave",
        icon: "flame",
        state: "available",
        shape: "hex",
        branch: "blade",
        tier: "Tier 2 · Active Skill",
        rank: 1,
        maxRank: 3,
        cost: 1,
        description: "Sweep a wide arc of searing flame in front of you, dealing 165% weapon damage and applying Burn.",
        nextRank: "Rank 2: Increases arc damage to 205% and extends Burn duration by 2 seconds.",
        requires: ["Dawn Stance"],
      },
      {
        id: "bulwark",
        x: 170,
        y: 195,
        label: "Iron Bulwark",
        icon: "shield",
        state: "active",
        shape: "square",
        branch: "aegis",
        tier: "Tier 2 · Defensive Passive",
        rank: 2,
        maxRank: 3,
        cost: 1,
        description: "Raises block mitigation by 14% and reflects 30% of mitigated melee damage.",
        nextRank: "Rank 3: Raises block mitigation to 20% and grants brief stagger immunity.",
        requires: ["Dawn Stance"],
      },
      {
        id: "tempest",
        x: 310,
        y: 65,
        label: "Ember Nova",
        icon: "sparkles",
        state: "locked",
        shape: "diamond",
        branch: "blade",
        tier: "Tier 3 · Keystone",
        rank: 0,
        maxRank: 1,
        cost: 2,
        description: "Every third Solar Cleave detonates all Burn stacks in an explosive solar ring.",
        requires: ["Solar Cleave (Rank 2)"],
      },
      {
        id: "bastion",
        x: 310,
        y: 195,
        label: "Unbroken Oath",
        icon: "crown",
        state: "locked",
        shape: "diamond",
        branch: "aegis",
        tier: "Tier 3 · Keystone",
        rank: 0,
        maxRank: 1,
        cost: 2,
        description: "Lethal blows leave you at 1 HP with an absorbing barrier for 4 seconds (90 s cooldown).",
        requires: ["Iron Bulwark (Rank 3)"],
      },
    ],
    links: [
      { id: "l1", points: [45, 130, 170, 65], active: true },
      { id: "l2", points: [45, 130, 170, 195], active: true },
      { id: "l3", points: [170, 65, 310, 65], active: false },
      { id: "l4", points: [170, 195, 310, 195], active: false },
    ],
    onSelect: press,
    onBranch: press,
    onUnlock: press,
    onReset: press,
  },
  empty: {
    title: "Vanguard Arts",
    availablePoints: 0,
    nodes: [],
    links: [],
    view: [0, 0, 360, 240],
  },
};

export const actions = { confirm: "Unlock skill", details: "Reset tree" } as const;
