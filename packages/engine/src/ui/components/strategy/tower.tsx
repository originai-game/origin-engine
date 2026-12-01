import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { Progress } from "../../controls/progress";
import { EmptyState } from "../base/empty-state";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./strategy.en.strings.ts";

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
  /** Its current stats, keyed rows of { id, label, value, next }: value as the game words it (42); next the value after the upgrade in focus (51), shown after an arrow, empty none. */
  stats?: ReadonlyArray<{ id: string; label: string; value: string; next: string }>;
  /** Upgrade paths, keyed rows of { id, name, icon, detail, tier, tiers, cost, state, reason }: tier of tiers bought; cost the next tier's price as the game words it (250 gold); state affordable, unaffordable, locked or maxed (data-state and a word; only affordable can be bought); reason why it is locked (Requires tier 3 on another path), empty none. */
  paths?: ReadonlyArray<{ id: string; name: string; icon: string; detail: string; tier: number; tiers: number; cost: string; state: string; reason: string }>;
  /** What selling returns, as the game words it (+180 gold), on the Sell button. */
  sellText: string;
  /** The game allows selling now; false disables Sell. */
  canSell?: boolean;
  /** Upgrade. */
  onUpgrade?: (e: UiEvent, id: string) => void;
  /** Sell. */
  onSell?: (e: UiEvent) => void;
}

/**
 * A tower's inspector: its picture, name and level, its current stats with
 * the value after the next upgrade where the game gives one, the upgrade
 * paths (tier of tiers, the next tier's cost, a state word: affordable,
 * too costly, locked with the reason, maxed) and Sell with what it returns.
 * Reports upgrade (the path's key; only an affordable path is enabled) and
 * sell. The game owns prices, refunds, stats and what is unlocked.
 */
export function StrategyTower(props: StrategyTowerProps) {
  const heading = () => (props.name !== "" ? props.name : t("strategy.tower.name"));
  return (
    <Panel
      variant="tight"
      class={`@container/strategy-tower w-full max-w-pane-md max-h-full @Layout.pane ${props.class ?? ""}`}
      bodyClass="gap-y-3"
      footer={
        <Button
          variant="neutral"
          class="flex-row justify-center items-center gap-x-1.5 min-h-control px-3 text-xs font-bold tracking-label uppercase @max-reflow/strategy-tower:w-full"
          label={t("strategy.tower.sell")}
          disabled={!(props.canSell ?? false)}
          onPress={(e) => props.onSell?.(e)}
        >
          <Text>{t("strategy.tower.sell")}</Text>
          <Show when={props.sellText !== ""}>
            <Text class="@Layout.text whitespace-nowrap truncate tracking-normal normal-case">
              {props.sellText}
            </Text>
          </Show>
        </Button>
      }
    >
      <View class="flex-row items-center gap-x-2.5" label={heading()}>
        <View class={`flex-row items-center justify-center p-0.5 size-icon-xxl overflow-hidden ${packClass("Tile", "frame")}`}>
          <Show when={props.portrait} fallback={
            <Icon class="size-7/10 text-accent" name={props.icon} />
          }>
            <Image class="size-full object-cover" src={props.portrait} />
          </Show>
        </View>
        <Text class="@Layout.fill text-xl leading-tight font-bold text-fg whitespace-nowrap truncate" role="heading" level={2}>
          {heading()}
        </Text>
        <Show when={props.level > 0}>
          <Badge tone="gold" variant="soft" class="tabular-nums">
            {t("strategy.tower.level", { level: props.level })}
          </Badge>
        </Show>
      </View>
      <Show when={(props.stats ?? []).length}>
        <View class={`flex-col gap-y-1 p-2.5 ${packClass("Well", "frame")}`} role="list" label={t("strategy.tower.stats")}>
          <For each={props.stats ?? []} key={(s) => s.id}>
            {(s) => (
              <View class="flex-row items-baseline gap-x-2 w-full" role="listitem">
                <Text class="@Layout.fill text-xs font-semibold tracking-label uppercase text-fg-muted whitespace-nowrap truncate">
                  {s().label}
                </Text>
                <Text class="text-base font-bold tabular-nums whitespace-nowrap text-fg">
                  {s().value}
                </Text>
                <Show when={s().next}>
                  <Text class="text-base font-bold tabular-nums whitespace-nowrap text-success" label={t("strategy.tower.nextName", { next: s().next })}>
                    {t("strategy.tower.next", { next: s().next })}
                  </Text>
                </Show>
              </View>
            )}
          </For>
        </View>
      </Show>
      <Show when={(props.paths ?? []).length} fallback={
        <EmptyState icon="shield" title={t("strategy.tower.empty")} />
      }>
        <Scroll class="@Layout.viewport w-full mask-scroll-y" contentClass="@Layout.content w-full gap-2" role="list" label={t("strategy.tower.paths")}>
          <For each={props.paths ?? []} key={(p) => p.id}>
            {(p) => (
              <View
                class={`group/path flex-row flex-wrap items-center gap-2.5 p-2.5 ${packClass("Well", "frame")}`}
                role="listitem"
                label={p().name}
                data-affordable={p().state === "affordable"}
                data-locked={p().state === "locked"}
                data-maxed={p().state === "maxed"}
                data-unaffordable={p().state === "unaffordable"}
              >
                <Icon
                  class="size-icon-xl text-fg group-data-affordable/path:text-accent group-data-unaffordable/path:text-danger group-data-locked/path:text-fg-subtle group-data-maxed/path:text-gold"
                  name={p().icon}
                />
                <View class="@Layout.fill overflow-hidden flex-col gap-y-1">
                  <View class="flex-row items-center gap-x-1.5">
                    <Text class="@Layout.text text-reading font-bold whitespace-nowrap truncate">
                      {p().name}
                    </Text>
                    <Show when={p().state === "unaffordable"}>
                      <Badge tone="danger" variant="soft">{t("strategy.tower.short")}</Badge>
                    </Show>
                  </View>
                  <Show when={p().detail}>
                    <Text class="text-caption leading-snug text-fg-muted whitespace-normal">
                      {p().detail}
                    </Text>
                  </Show>
                  <View class="flex-row items-center gap-x-2 w-full">
                    <Text class="text-xs font-bold tabular-nums whitespace-nowrap text-fg-muted">
                      {t("strategy.tower.tier", { tier: p().tier, tiers: p().tiers })}
                    </Text>
                    <Progress
                      size="sm"
                      class="@Layout.fill"
                      value={p().tiers > 0 ? (p().tier / p().tiers) * 100 : 0}
                      label={t("strategy.tower.tierName", { tier: p().tier, tiers: p().tiers })}
                    />
                  </View>
                  <Show when={p().state === "locked" && p().reason}>
                    <Text class="text-caption leading-snug font-semibold text-danger whitespace-normal">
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
                    class="@Layout.content min-w-action max-w-2/5 @max-reflow/strategy-tower:w-full @max-reflow/strategy-tower:max-w-none"
                    label={t("strategy.tower.upgrade", { name: p().name })}
                    description={p().cost}
                    disabled={p().state !== "affordable"}
                    onPress={(e) => props.onUpgrade?.(e, p().id)}
                  >
                    <Text class="max-w-full whitespace-nowrap truncate text-sm font-bold tabular-nums">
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
  default: {"name":"Arcane Spire","icon":"bolt","portrait":0,"level":3,"canSell":true,"sellText":"+180 gold","stats":[{"id":"dmg","label":"Damage","value":"42","next":"51"},{"id":"range","label":"Range","value":"6.5","next":""},{"id":"rate","label":"Attacks/s","value":"1.2","next":"1.4"}],"paths":[{"id":"focus","name":"Focusing Lens","icon":"gem","detail":"More damage to one target","tier":2,"tiers":4,"cost":"250 gold","state":"affordable","reason":""},{"id":"chain","name":"Chain Lightning","icon":"bolt","detail":"Arcs to nearby enemies","tier":1,"tiers":4,"cost":"420 gold","state":"unaffordable","reason":""},{"id":"frost","name":"Frost Ward","icon":"drop","detail":"Slows what it hits","tier":0,"tiers":4,"cost":"300 gold","state":"locked","reason":"Choose two paths at most"}]},
  maxed: {"name":"Cannon","icon":"bomb","portrait":0,"level":8,"canSell":true,"sellText":"+1,240 gold","stats":[{"id":"dmg","label":"Damage","value":"310","next":""},{"id":"splash","label":"Splash","value":"2.5","next":""}],"paths":[{"id":"big","name":"Big Bertha","icon":"bomb","detail":"","tier":4,"tiers":4,"cost":"","state":"maxed","reason":""},{"id":"cluster","name":"Cluster shot","icon":"fire","detail":"","tier":4,"tiers":4,"cost":"","state":"maxed","reason":""}]},
  disabled: {"name":"Watchtower","icon":"flag","portrait":0,"level":1,"canSell":false,"sellText":"+40 gold","stats":[{"id":"dmg","label":"Damage","value":"8","next":""}],"paths":[{"id":"a","name":"Longbows","icon":"bolt","detail":"","tier":0,"tiers":3,"cost":"90 gold","state":"unaffordable","reason":""},{"id":"b","name":"Hot oil","icon":"fire","detail":"","tier":0,"tiers":3,"cost":"120 gold","state":"locked","reason":"Build a Forge first"}]},
  empty: {"name":"Wall","icon":"shield","portrait":0,"level":0,"canSell":true,"sellText":"+5 gold","stats":[],"paths":[]},
  overflow: {"name":"Grand Celestial Observatory of the Seventh Astral Concord","icon":"star","portrait":0,"level":128,"canSell":true,"sellText":"+1,284,000,000 gold","stats":[{"id":"dmg","label":"Damage per celestial alignment","value":"1,240,500","next":"1,860,750"},{"id":"range","label":"Range","value":"14.0","next":""},{"id":"rate","label":"Attacks/s","value":"0.25","next":"0.3"},{"id":"crit","label":"Critical chance","value":"35%","next":"40%"},{"id":"pierce","label":"Pierce","value":"12","next":""}],"paths":[{"id":"p1","name":"Starfall Convergence of the Eternal Night","icon":"star","detail":"Every fifth shot calls down a meteor that splits into lesser stars","tier":7,"tiers":10,"cost":"12,800,000 gold","state":"affordable","reason":""},{"id":"p2","name":"Nebula","icon":"drop","detail":"Clouds that slow","tier":3,"tiers":10,"cost":"900,000,000 gold","state":"unaffordable","reason":""},{"id":"p3","name":"Gravity Well","icon":"gem","detail":"","tier":0,"tiers":10,"cost":"5,000,000 gold","state":"locked","reason":"Requires Starfall tier 8 and the Astral Library on the eastern isle"},{"id":"p4","name":"Lens","icon":"gem","detail":"","tier":10,"tiers":10,"cost":"","state":"maxed","reason":""}]},
};
