import { Button } from "../../controls/button";
import { SegmentedControlPrimitive } from "../../controls/segmented-control";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./strategy.en.strings.ts";

export type TowerTargetPriority = "first" | "last" | "strong" | "close";

export interface StrategyTowerProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The tower's name; empty takes the kit's (Tower). */
  name: string;
  /** An icon of the atlas for the tower, drawn when portrait is 0. */
  icon: string;
  /** A texture of the tower (og.load.texture); 0 draws icon. */
  portrait: Texture | 0;
  /** The tower's level as the game counts it, on a crest beside the name; 0 or less hides the crest. */
  level: number;
  /** The highest level, drawn as pips under the portrait (lit up to level, at most 10 drawn); 0 or omitted shows the level as a badge only. */
  levelMax?: number;
  /** The current target priority: first, last, strong or close, or a targetOptions id; empty or omitted hides the targeting chips. */
  targetPriority?: TowerTargetPriority | string;
  /** Custom target priority chips, rows of { id, label }: label as the game words it, empty takes the kit's word for a default id. Empty or omitted gives First, Last, Strong and Close. */
  targetOptions?: ReadonlyArray<{ id: string; label?: string }>;
  /** Its current stats, keyed rows of { id, label, value, next }: value as the game words it (42); next the value after the upgrade in focus (51), shown after an arrow, empty none. */
  stats?: ReadonlyArray<{ id: string; label: string; value: string; next: string }>;
  /** Upgrade paths as tiles, keyed rows of { id, name, icon, detail, tier, tiers, cost, state, reason }: name and detail as the game words them, detail empty none; icon an icon of the atlas (a lock while locked); tier of tiers bought (pips, at most 10 drawn); cost the next tier's price as the game words it (250 gold) on the tile's buy plate; state affordable, unaffordable (Too costly), locked or maxed (a Maxed crest; only affordable can be bought; any other word shows like locked without the lock); reason why it is locked, shown on the tile, empty reads Locked. Empty shows No upgrades. */
  paths?: ReadonlyArray<{ id: string; name: string; icon: string; detail: string; tier: number; tiers: number; cost: string; state: string; reason: string }>;
  /** What selling returns, as the game words it (+180 gold), on the Sell button; empty shows Sell alone. */
  sellText: string;
  /** The game allows selling now; false disables Sell. Default false. */
  canSell?: boolean;
  /** Fires with the event and the chosen priority's id when a targeting chip is pressed. */
  onTargetPriority?: (e: UiEvent, priority: string) => void;
  /** Fires with the event and the path's id when an affordable path's buy plate is pressed. */
  onUpgrade?: (e: UiEvent, id: string) => void;
  /** Fires with the event when Sell is pressed, only while canSell. */
  onSell?: (e: UiEvent) => void;
}

const DEFAULT_PRIORITIES: ReadonlyArray<{ id: TowerTargetPriority; key: string }> = [
  { id: "first", key: "strategy.tower.target.first" },
  { id: "last", key: "strategy.tower.target.last" },
  { id: "strong", key: "strategy.tower.target.strong" },
  { id: "close", key: "strategy.tower.target.close" },
];

const range = (n: number) => Array.from({ length: Math.max(0, Math.min(n, 10)) }, (_, i) => i);

/**
 * One tower the player has built: its level, stats, target priority,
 * upgrade paths with their costs and its sell value, to upgrade, retarget or
 * sell it. A tower-defense tower card: a big portrait plate with level pips and the
 * level crest beside the tower's name, targeting chips (First, Last,
 * Strong, Close), its stats as cells with the upgrade's figures after an
 * arrow in the success colour, the upgrade paths as tiles (a glyph plate,
 * name, tier pips and a buy plate with the cost: gold when affordable,
 * steel and red-priced when short, a lock and reason when locked, a gold
 * Maxed crest when full) and Sell as a danger plate with the refund.
 * Reports upgrade, targetPriority and sell.
 *
 * Also known as: tower upgrade, turret panel, tower info, upgrade menu, targeting priority, sell tower, tower defense.
 */
export function StrategyTower(props: StrategyTowerProps) {
  const heading = () => (props.name !== "" ? props.name : t("strategy.tower.name"));
  const priorities = () =>
    props.targetOptions && props.targetOptions.length > 0
      ? props.targetOptions.map((o) => ({ id: o.id, label: o.label || t(`strategy.tower.target.${o.id}`) }))
      : DEFAULT_PRIORITIES.map((p) => ({ id: p.id, label: t(p.key) }));
  return (
    <View class={`@container/strategy-tower flex-col w-full max-w-pane-md max-h-full gap-3 @Layout.pane ${packClass("Panel", "frame")} ${packClass("Panel", "frame", "tight")} ${packClass("StrategyTower", "frame")} ${props.class ?? ""}`} label={heading()} sound="open">
      {/* Header: portrait plate with level pips, name and crest */}
      <View class="flex-row items-stretch gap-3 w-full @Layout.content">
        <View class="flex-col items-center gap-1.5 @Layout.content">
          <View class={`relative size-art flex-row items-center justify-center overflow-hidden ${packClass("StrategyTower", "portrait")}`}>
            <Show when={props.portrait} fallback={<Icon class={`size-icon-display ${packClass("StrategyTower", "icon")}`} name={props.icon} />}>
              <Image class="size-full object-cover" src={props.portrait} />
            </Show>
          </View>
          <Show when={(props.levelMax ?? 0) > 0}>
            <View class="flex-row items-center gap-1" role="meter" label={t("strategy.tower.level", { level: props.level })} valueMin={0} valueMax={props.levelMax ?? 0} valueNow={props.level}>
              <For each={range(props.levelMax ?? 0)} key={(i) => i}>
                {(i) => <View class={`size-dot-lg ${packClass("StrategyTower", "level-pip")}`} data-on={i() < props.level} />}
              </For>
            </View>
          </Show>
        </View>
        <View class="flex-col justify-center @Layout.fill gap-1.5">
          <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("StrategyTower", "name")}`} role="heading" level={2}>{heading()}</Text>
          <Show when={props.level > 0}>
            <View class={`self-start flex-row items-center gap-1.5 ${packClass("StrategyTower", "level")}`} cue="stamp" cueKey={props.level}>
              <Icon class="size-icon-sm" name="star" />
              <Text class="whitespace-nowrap">{t("strategy.tower.level", { level: props.level })}</Text>
            </View>
          </Show>
        </View>
      </View>
      {/* Targeting chips */}
      <Show when={props.targetPriority !== undefined && props.targetPriority !== ""}>
        <View class="flex-col gap-1.5 w-full @Layout.content">
          <Text class={packClass("StrategyTower", "section")}>{t("strategy.tower.targeting")}</Text>
          <SegmentedControlPrimitive.Root
            value={props.targetPriority ?? "first"}
            onValueChange={(id, details) => { if (details.event) props.onTargetPriority?.(details.event, id); }}
            class="flex-row items-stretch gap-1.5 w-full"
            label={t("strategy.tower.targeting")}
          >
            <For each={priorities()} key={(p) => p.id}>
              {(p) => (
                <SegmentedControlPrimitive.Item
                  value={p().id}
                  class={`@Layout.fill flex-row items-center justify-center min-h-control px-2 ${packClass("StrategyTower", "target")}`}
                  data-checked={p().id === props.targetPriority}
                  onFocus={() => false}
                  onPress={(e: UiEvent) => { props.onTargetPriority?.(e, p().id); return false; }}
                >
                  <Text class="whitespace-nowrap overflow-hidden text-ellipsis">{p().label}</Text>
                </SegmentedControlPrimitive.Item>
              )}
            </For>
          </SegmentedControlPrimitive.Root>
        </View>
      </Show>
      {/* Stats */}
      <Show when={(props.stats ?? []).length}>
        <View class="@Layout.grid grid-cols-3 gap-2 w-full @Layout.content" role="list" label={t("strategy.tower.stats")}>
          <For each={props.stats ?? []} key={(s) => s.id}>
            {(s) => (
              <View class={`flex-col gap-0.5 px-3 py-2 ${packClass("StrategyTower", "stat-cell")}`} role="listitem" label={`${s().label} ${s().value}`}>
                <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("StrategyTower", "stat-label")}`}>{s().label}</Text>
                <View class="flex-row items-baseline gap-1.5">
                  <Text class={`whitespace-nowrap ${packClass("StrategyTower", "stat")}`} cue="pop" cueKey={s().value}>{s().value}</Text>
                  <Show when={s().next}>
                    <Text class={`whitespace-nowrap ${packClass("StrategyTower", "stat-next")}`} label={t("strategy.tower.nextName", { next: s().next })}>
                      {t("strategy.tower.next", { next: s().next })}
                    </Text>
                  </Show>
                </View>
              </View>
            )}
          </For>
        </View>
      </Show>
      {/* Upgrade path tiles */}
      <Show when={(props.paths ?? []).length} fallback={
        <View class={`flex-row items-center justify-center gap-2 py-4 ${packClass("StrategyTower", "empty")}`} role="status">
          <Icon class="size-icon-xl" name="lock" />
          <Text>{t("strategy.tower.empty")}</Text>
        </View>
      }>
        <View class="flex-col gap-1.5 w-full @Layout.viewport">
          <Text class={`@Layout.content ${packClass("StrategyTower", "section")}`}>{t("strategy.tower.paths")}</Text>
          <Scroll class="@Layout.viewport w-full mask-scroll-y" contentClass="@Layout.content w-full">
          <View class={`@Layout.grid grid-cols-3 gap-2 w-full ${packClass("List", "cascade")}`} role="list" label={t("strategy.tower.paths")}>
            <For each={props.paths ?? []} key={(p) => p.id}>
              {(p) => (
                <View
                  class={`group/path relative flex-col items-center gap-1.5 p-2 ${packClass("StrategyTower", "path")} ${packClass("List", "item")}`}
                  role="listitem"
                  label={p().name}
                  data-affordable={p().state === "affordable"}
                  data-locked={p().state === "locked"}
                  data-maxed={p().state === "maxed"}
                  data-unaffordable={p().state === "unaffordable"}
                >
                  <View class={`relative size-xl flex-row items-center justify-center ${packClass("StrategyTower", "path-plate")}`}>
                    <Icon class={`size-icon-xl ${packClass("StrategyTower", "path-icon")}`} name={p().state === "locked" ? "lock" : p().icon} />
                  </View>
                  <Text class={`max-w-full text-center line-clamp-2 ${packClass("StrategyTower", "path-name")}`}>{p().name}</Text>
                  <View class="flex-row items-center justify-center gap-1 w-full" role="meter" label={t("strategy.tower.tierName", { tier: p().tier, tiers: p().tiers })} valueMin={0} valueMax={Math.max(p().tiers, 1)} valueNow={p().tier}>
                    <For each={range(p().tiers)} key={(i) => i}>
                      {(i) => <View class={`@Layout.fill max-w-md h-meter ${packClass("StrategyTower", "tier-pip")}`} data-on={i() < p().tier} />}
                    </For>
                  </View>
                  <Show when={p().detail}>
                    <Text class={`max-w-full text-center line-clamp-2 ${packClass("StrategyTower", "path-detail")}`}>{p().detail}</Text>
                  </Show>
                  <View class="@Layout.fill" />
                  <Show when={p().state === "affordable" || p().state === "unaffordable"} fallback={
                    <Show when={p().state === "maxed"} fallback={
                      <Text class={`max-w-full text-center line-clamp-2 ${packClass("StrategyTower", "path-reason")}`}>{p().reason || t("strategy.tower.locked")}</Text>
                    }>
                      <View class={`w-full flex-row items-center justify-center gap-1 min-h-control ${packClass("StrategyTower", "maxed")}`}>
                        <Icon class="size-icon-sm" name="crown" />
                        <Text class="whitespace-nowrap">{t("strategy.tower.maxed")}</Text>
                      </View>
                    </Show>
                  }>
                    <Button
                      variant={p().state === "affordable" ? "primary" : "neutral"}
                      class="w-full min-h-control flex-row items-center justify-center gap-1 px-1"
                      label={t("strategy.tower.upgrade", { name: p().name })}
                      description={p().state === "unaffordable" ? t("strategy.tower.short") : p().cost}
                      disabled={p().state !== "affordable"}
                      onPress={(e) => props.onUpgrade?.(e, p().id)}
                    >
                      <Icon class="size-icon-sm @Layout.content" name="coin" />
                      <Text class={`@Layout.text whitespace-nowrap overflow-hidden text-ellipsis ${packClass("StrategyTower", "cost")}`}>{p().cost}</Text>
                    </Button>
                  </Show>
                </View>
              )}
            </For>
          </View>
          </Scroll>
        </View>
      </Show>
      {/* Sell */}
      <Button
        variant="danger"
        class="w-full min-h-control-lg flex-row items-center justify-center gap-2 @Layout.content"
        label={t("strategy.tower.sell")}
        description={props.sellText}
        disabled={!(props.canSell ?? false)}
        onPress={(e) => props.onSell?.(e)}
      >
        <Icon class="size-icon-lg" name="coin" />
        <Text class={packClass("StrategyTower", "sell")}>{t("strategy.tower.sell")}</Text>
        <Show when={props.sellText !== ""}>
          <Text class={`whitespace-nowrap ${packClass("StrategyTower", "sell-value")}`}>{props.sellText}</Text>
        </Show>
      </Button>
    </View>
  );
}

export const fixtures: Record<string, Partial<StrategyTowerProps>> = {
  default: {"name":"Arcane Spire","icon":"bolt","portrait":0,"level":3,"levelMax":5,"targetPriority":"first","canSell":true,"sellText":"+180 gold","stats":[{"id":"dmg","label":"Damage","value":"42","next":"51"},{"id":"range","label":"Range","value":"6.5","next":""},{"id":"rate","label":"Attacks/s","value":"1.2","next":"1.4"}],"paths":[{"id":"focus","name":"Focusing Lens","icon":"gem","detail":"More damage to one target","tier":2,"tiers":4,"cost":"250","state":"affordable","reason":""},{"id":"chain","name":"Chain Lightning","icon":"bolt","detail":"Arcs to nearby enemies","tier":1,"tiers":4,"cost":"420","state":"unaffordable","reason":""},{"id":"frost","name":"Frost Ward","icon":"drop","detail":"Slows what it hits","tier":0,"tiers":4,"cost":"300","state":"locked","reason":"Two paths at most"}]},
  maxed: {"name":"Cannon","icon":"bomb","portrait":0,"level":5,"levelMax":5,"targetPriority":"strong","canSell":true,"sellText":"+1,240 gold","stats":[{"id":"dmg","label":"Damage","value":"310","next":""},{"id":"splash","label":"Splash","value":"2.5","next":""},{"id":"rate","label":"Attacks/s","value":"0.6","next":""}],"paths":[{"id":"big","name":"Big Bertha","icon":"bomb","detail":"","tier":4,"tiers":4,"cost":"","state":"maxed","reason":""},{"id":"cluster","name":"Cluster shot","icon":"fire","detail":"","tier":4,"tiers":4,"cost":"","state":"maxed","reason":""}]},
  disabled: {"name":"Watchtower","icon":"flag","portrait":0,"level":1,"levelMax":3,"targetPriority":"close","canSell":false,"sellText":"+40 gold","stats":[{"id":"dmg","label":"Damage","value":"8","next":""}],"paths":[{"id":"a","name":"Longbows","icon":"bolt","detail":"","tier":0,"tiers":3,"cost":"90","state":"unaffordable","reason":""},{"id":"b","name":"Hot oil","icon":"fire","detail":"","tier":0,"tiers":3,"cost":"120","state":"locked","reason":"Build a Forge first"}]},
  empty: {"name":"Wall","icon":"shield","portrait":0,"level":0,"canSell":true,"sellText":"+5 gold","stats":[],"paths":[]},
};
