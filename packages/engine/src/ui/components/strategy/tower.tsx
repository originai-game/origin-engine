import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { SegmentedControlPrimitive } from "../../controls/segmented-control";
import { EmptyState } from "../base/empty-state";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./strategy.en.strings.ts";

export type TowerTargetPriority = "first" | "last" | "strong" | "close";

export interface StrategyTowerProps {
  class?: string;
  /** The tower's name; empty takes the kit's (Tower). */
  name: string;
  /** An icon of the atlas for the tower, drawn when portrait is 0. */
  icon: string;
  /** A texture of the tower (og.load.texture); 0 draws icon. */
  portrait: Texture | 0;
  /** The tower's level as the game counts it; 0 hides it. */
  level: number;
  /** Current target priority mode ("first" | "last" | "strong" | "close"); omitted hides the targeting bar. */
  targetPriority?: TowerTargetPriority | string;
  /** Optional custom target priority options (defaults to First / Last / Strong / Close). */
  targetOptions?: ReadonlyArray<{ id: string; label?: string }>;
  /** Its current stats, keyed rows of { id, label, value, next }: value as the game words it (42); next the value after the upgrade in focus (51), shown after an arrow, empty none. */
  stats?: ReadonlyArray<{ id: string; label: string; value: string; next: string }>;
  /** Upgrade paths, keyed rows of { id, name, icon, detail, tier, tiers, cost, state, reason }: tier of tiers bought; cost the next tier's price as the game words it (250 gold); state affordable, unaffordable, locked or maxed (data-state and a word; only affordable can be bought); reason why it is locked (Requires tier 3 on another path), empty none. */
  paths?: ReadonlyArray<{ id: string; name: string; icon: string; detail: string; tier: number; tiers: number; cost: string; state: string; reason: string }>;
  /** What selling returns, as the game words it (+180 gold), on the Sell button. */
  sellText: string;
  /** The game allows selling now; false disables Sell. */
  canSell?: boolean;
  /** Target priority changed. */
  onTargetPriority?: (e: UiEvent, priority: string) => void;
  /** Upgrade. */
  onUpgrade?: (e: UiEvent, id: string) => void;
  /** Sell. */
  onSell?: (e: UiEvent) => void;
}

const DEFAULT_PRIORITIES: ReadonlyArray<{ id: TowerTargetPriority; key: string }> = [
  { id: "first", key: "strategy.tower.target.first" },
  { id: "last", key: "strategy.tower.target.last" },
  { id: "strong", key: "strategy.tower.target.strong" },
  { id: "close", key: "strategy.tower.target.close" },
];

/**
 * Tight commercial tower-defense inspector: portrait, name & level crest,
 * target-priority toggle (First / Last / Strong / Close), compact stat pills
 * with upgrade preview deltas, upgrade paths with discrete tier pips, and
 * Sell refund action. Reports upgrade, targetPriority, and sell.
 */
export function StrategyTower(props: StrategyTowerProps) {
  const heading = () => (props.name !== "" ? props.name : t("strategy.tower.name"));
  const priorities = () =>
    props.targetOptions && props.targetOptions.length > 0
      ? props.targetOptions.map((o) => ({ id: o.id, label: o.label || t(`strategy.tower.target.${o.id}`) }))
      : DEFAULT_PRIORITIES.map((p) => ({ id: p.id, label: t(p.key) }));
  return (
    <Panel
      variant="tight"
      class={`@container/strategy-tower w-full max-w-pane-sm max-h-full @Layout.pane ${props.class ?? ""}`}
      bodyClass="gap-y-2"
      footer={
        <Button
          variant="neutral"
          size="sm"
          class={`flex-row justify-center items-center gap-x-1.5 min-h-control-sm px-3 ${packClass("StrategyTower", "sell")} @max-reflow/strategy-tower:w-full`}
          label={t("strategy.tower.sell")}
          disabled={!(props.canSell ?? false)}
          onPress={(e) => props.onSell?.(e)}
        >
          <Text>{t("strategy.tower.sell")}</Text>
          <Show when={props.sellText !== ""}>
            <Text class={`@Layout.text whitespace-nowrap truncate ${packClass("StrategyTower", "sell-value")}`}>
              {props.sellText}
            </Text>
          </Show>
        </Button>
      }
    >
      {/* Compact tower header */}
      <View class="flex-row items-center gap-x-2" label={heading()}>
        <View class={`flex-row items-center justify-center p-0.5 size-lg overflow-hidden ${packClass("Tile", "frame")}`}>
          <Show when={props.portrait} fallback={
            <Icon class={`size-7/10 ${packClass("StrategyTower", "icon")}`} name={props.icon} />
          }>
            <Image class="size-full object-cover" src={props.portrait} />
          </Show>
        </View>
        <Text class={`@Layout.fill ${packClass("StrategyTower", "name")} whitespace-nowrap truncate`} role="heading" level={2}>
          {heading()}
        </Text>
        <Show when={props.level > 0}>
          <Badge tone="gold" variant="soft" class={`${packClass("StrategyTower", "level")}`}>
            {t("strategy.tower.level", { level: props.level })}
          </Badge>
        </Show>
      </View>
      {/* Target priority toggle (First / Last / Strong / Close) */}
      <Show when={props.targetPriority !== undefined && props.targetPriority !== ""}>
        <View class="flex-row items-center justify-between gap-2 w-full">
          <Text class={`@Layout.content text-xs font-semibold uppercase tracking-label whitespace-nowrap ${packClass("StrategyTower", "stat-label")}`}>
            {t("strategy.tower.targeting")}
          </Text>
          <SegmentedControlPrimitive.Root
            value={props.targetPriority ?? "first"}
            onValueChange={(id, details) => { if (details.event) props.onTargetPriority?.(details.event, id); }}
            class={`@Layout.fill flex-row items-center p-0.5 gap-0.5 rounded-control ${packClass("Well", "frame")}`}
            label={t("strategy.tower.targeting")}
          >
            <For each={priorities()} key={(p) => p.id}>
              {(p) => {
                const active = () => p().id === props.targetPriority;
                return (
                  <SegmentedControlPrimitive.Item
                    value={p().id}
                    class={`@Layout.fill flex-row items-center justify-center min-h-control-sm px-1.5 rounded-control text-xs font-semibold whitespace-nowrap ${active() ? "bg-accent text-accent-fg shadow-raise" : "text-fg-muted hover:bg-hover"}`}
                    data-checked={active()}
                    onFocus={() => false}
                    onPress={(e: UiEvent) => { props.onTargetPriority?.(e, p().id); return false; }}
                  >
                    <Text class="whitespace-nowrap truncate">{p().label}</Text>
                  </SegmentedControlPrimitive.Item>
                );
              }}
            </For>
          </SegmentedControlPrimitive.Root>
        </View>
      </Show>
      {/* Tight stat grid */}
      <Show when={(props.stats ?? []).length}>
        <View class={`flex-row flex-wrap gap-1.5 p-2 ${packClass("Well", "frame")}`} role="list" label={t("strategy.tower.stats")}>
          <For each={props.stats ?? []} key={(s) => s.id}>
            {(s) => (
              <View class="flex-row items-baseline justify-between gap-x-1.5 flex-1 min-w-3xl px-1.5 py-0.5 rounded-control bg-layer-1/60" role="listitem">
                <Text class={`@Layout.text text-xs ${packClass("StrategyTower", "stat-label")} whitespace-nowrap truncate`}>
                  {s().label}
                </Text>
                <View class="flex-row items-baseline gap-x-1 @Layout.content">
                  <Text class={`text-xs font-bold tabular-nums ${packClass("StrategyTower", "stat")} whitespace-nowrap`}>
                    {s().value}
                  </Text>
                  <Show when={s().next}>
                    <Text class={`text-2xs font-bold tabular-nums text-success ${packClass("StrategyTower", "stat-next")} whitespace-nowrap`} label={t("strategy.tower.nextName", { next: s().next })}>
                      {t("strategy.tower.next", { next: s().next })}
                    </Text>
                  </Show>
                </View>
              </View>
            )}
          </For>
        </View>
      </Show>
      {/* Upgrade paths with discrete tier pips */}
      <Show when={(props.paths ?? []).length} fallback={
        <EmptyState icon="shield" title={t("strategy.tower.empty")} />
      }>
        <Scroll class="@Layout.viewport w-full mask-scroll-y" contentClass="@Layout.content w-full gap-1.5" role="list" label={t("strategy.tower.paths")}>
          <For each={props.paths ?? []} key={(p) => p.id}>
            {(p) => (
              <View
                class={`group/path flex-row flex-wrap items-center gap-2 p-2 ${packClass("Well", "frame")}`}
                role="listitem"
                label={p().name}
                data-affordable={p().state === "affordable"}
                data-locked={p().state === "locked"}
                data-maxed={p().state === "maxed"}
                data-unaffordable={p().state === "unaffordable"}
              >
                <View class={`flex items-center justify-center size-control-lg rounded-control ${packClass("Tile", "frame")}`}>
                  <Icon
                    class={`size-icon-lg ${packClass("StrategyTower", "path-icon")}`}
                    name={p().icon}
                  />
                </View>
                <View class="@Layout.fill overflow-hidden flex-col gap-y-1">
                  <View class="flex-row items-center gap-x-1.5">
                    <Text class={`@Layout.text font-semibold ${packClass("StrategyTower", "path-name")} whitespace-nowrap truncate`}>
                      {p().name}
                    </Text>
                    <Show when={p().state === "unaffordable"}>
                      <Badge tone="danger" variant="soft">{t("strategy.tower.short")}</Badge>
                    </Show>
                  </View>
                  <Show when={p().detail}>
                    <Text class={`text-xs ${packClass("StrategyTower", "path-detail")} whitespace-normal line-clamp-2 overflow-hidden`}>
                      {p().detail}
                    </Text>
                  </Show>
                  {/* Discrete tier pips (falls back to compact progress bar if tiers > 8) */}
                  <View class="flex-row items-center gap-x-1.5 w-full" role="meter" label={t("strategy.tower.tierName", { tier: p().tier, tiers: p().tiers })} valueMin={0} valueMax={Math.max(p().tiers, 1)} valueNow={p().tier}>
                    <Show
                      when={p().tiers > 0 && p().tiers <= 8}
                      fallback={
                        <Progress
                          size="sm"
                          class="@Layout.fill"
                          value={p().tiers > 0 ? (p().tier / p().tiers) * 100 : 0}
                          label={t("strategy.tower.tierName", { tier: p().tier, tiers: p().tiers })}
                        />
                      }
                    >
                      <View class="@Layout.fill flex-row items-center gap-1">
                        <For each={Array.from({ length: p().tiers }, (_, idx) => idx)} key={(idx) => idx}>
                          {(idx) => (
                            <View
                              class={`flex-1 h-meter rounded-capsule border-hairline ${idx() < p().tier ? (p().state === "maxed" ? "bg-gold border-gold-hi" : "bg-accent border-accent-border") : "bg-track border-border-muted"}`}
                            />
                          )}
                        </For>
                      </View>
                    </Show>
                    <Text class={`text-2xs font-bold tabular-nums ${packClass("StrategyTower", "path-tier")} whitespace-nowrap`}>
                      {t("strategy.tower.tier", { tier: p().tier, tiers: p().tiers })}
                    </Text>
                  </View>
                  <Show when={p().state === "locked" && p().reason}>
                    <Text class={`text-xs ${packClass("StrategyTower", "path-reason")} whitespace-normal`}>
                      {p().reason}
                    </Text>
                  </Show>
                </View>
                <Show
                  when={p().state === "affordable" || p().state === "unaffordable"}
                  fallback={
                    <Badge
                      tone={p().state === "maxed" ? "gold" : "danger"}
                      variant={p().state === "maxed" ? "solid" : "soft"}
                      class="@Layout.content"
                    >
                      {p().state === "maxed" ? t("strategy.tower.maxed") : t("strategy.tower.locked")}
                    </Badge>
                  }
                >
                  <Button
                    size="sm"
                    variant={p().state === "affordable" ? "primary" : "neutral"}
                    class="@Layout.content min-w-xxl max-w-2/5 @max-reflow/strategy-tower:w-full @max-reflow/strategy-tower:max-w-none"
                    label={t("strategy.tower.upgrade", { name: p().name })}
                    description={p().cost}
                    disabled={p().state !== "affordable"}
                    onPress={(e) => props.onUpgrade?.(e, p().id)}
                  >
                    <Text class={`max-w-full whitespace-nowrap truncate ${packClass("StrategyTower", "cost")}`}>
                      {p().cost}
                    </Text>
                  </Button>
                </Show>
              </View>
            )}
          </For>
        </Scroll>
      </Show>
    </Panel>
  );
}

export const fixtures: Record<string, Partial<StrategyTowerProps>> = {
  default: {"name":"Arcane Spire","icon":"bolt","portrait":0,"level":3,"targetPriority":"first","canSell":true,"sellText":"+180 gold","stats":[{"id":"dmg","label":"Damage","value":"42","next":"51"},{"id":"range","label":"Range","value":"6.5","next":""},{"id":"rate","label":"Attacks/s","value":"1.2","next":"1.4"}],"paths":[{"id":"focus","name":"Focusing Lens","icon":"gem","detail":"More damage to one target","tier":2,"tiers":4,"cost":"250 gold","state":"affordable","reason":""},{"id":"chain","name":"Chain Lightning","icon":"bolt","detail":"Arcs to nearby enemies","tier":1,"tiers":4,"cost":"420 gold","state":"unaffordable","reason":""},{"id":"frost","name":"Frost Ward","icon":"drop","detail":"Slows what it hits","tier":0,"tiers":4,"cost":"300 gold","state":"locked","reason":"Choose two paths at most"}]},
  maxed: {"name":"Cannon","icon":"bomb","portrait":0,"level":8,"targetPriority":"strong","canSell":true,"sellText":"+1,240 gold","stats":[{"id":"dmg","label":"Damage","value":"310","next":""},{"id":"splash","label":"Splash","value":"2.5","next":""}],"paths":[{"id":"big","name":"Big Bertha","icon":"bomb","detail":"","tier":4,"tiers":4,"cost":"","state":"maxed","reason":""},{"id":"cluster","name":"Cluster shot","icon":"fire","detail":"","tier":4,"tiers":4,"cost":"","state":"maxed","reason":""}]},
  disabled: {"name":"Watchtower","icon":"flag","portrait":0,"level":1,"targetPriority":"close","canSell":false,"sellText":"+40 gold","stats":[{"id":"dmg","label":"Damage","value":"8","next":""}],"paths":[{"id":"a","name":"Longbows","icon":"bolt","detail":"","tier":0,"tiers":3,"cost":"90 gold","state":"unaffordable","reason":""},{"id":"b","name":"Hot oil","icon":"fire","detail":"","tier":0,"tiers":3,"cost":"120 gold","state":"locked","reason":"Build a Forge first"}]},
  empty: {"name":"Wall","icon":"shield","portrait":0,"level":0,"canSell":true,"sellText":"+5 gold","stats":[],"paths":[]},
  overflow: {"name":"Grand Celestial Observatory of the Seventh Astral Concord","icon":"star","portrait":0,"level":128,"targetPriority":"last","canSell":true,"sellText":"+1,284,000,000 gold","stats":[{"id":"dmg","label":"Damage per celestial alignment","value":"1,240,500","next":"1,860,750"},{"id":"range","label":"Range","value":"14.0","next":""},{"id":"rate","label":"Attacks/s","value":"0.25","next":"0.3"},{"id":"crit","label":"Critical chance","value":"35%","next":"40%"},{"id":"pierce","label":"Pierce","value":"12","next":""}],"paths":[{"id":"p1","name":"Starfall Convergence of the Eternal Night","icon":"star","detail":"Every fifth shot calls down a meteor that splits into lesser stars","tier":7,"tiers":10,"cost":"12,800,000 gold","state":"affordable","reason":""},{"id":"p2","name":"Nebula","icon":"drop","detail":"Clouds that slow","tier":3,"tiers":10,"cost":"900,000,000 gold","state":"unaffordable","reason":""},{"id":"p3","name":"Gravity Well","icon":"gem","detail":"","tier":0,"tiers":10,"cost":"5,000,000 gold","state":"locked","reason":"Requires Starfall tier 8 and the Astral Library on the eastern isle"},{"id":"p4","name":"Lens","icon":"gem","detail":"","tier":10,"tiers":10,"cost":"","state":"maxed","reason":""}]},
};
