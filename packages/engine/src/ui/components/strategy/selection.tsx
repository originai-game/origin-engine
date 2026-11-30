import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, formatNumber, Icon, Image, packClass, Scroll, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./strategy.en.strings.ts";

export interface StrategySelectionProps {
  class?: string;
  /** The selected unit's or building's name, or the focused subgroup's (Men-at-Arms); empty shows Nothing selected. */
  name: string;
  /** How many of it are selected (×12, shown above 1). */
  count: number;
  /** unit or building (data-kind on the frame). */
  kind: string;
  /** Its class line as the game words it (Heavy infantry · Veteran II), under the name; empty none. */
  line: string;
  /** What it is doing as the game words it (Holding, Under construction), on a tag before the stats; empty none. */
  status: string;
  /** Its portrait (og.load.texture) in a tile with a lit edge; 0 draws icon instead. */
  portrait: Texture | 0;
  /** An icon of the atlas drawn when portrait is 0. */
  icon: string;
  /** Its health now (the subgroup's together), under the portrait as a bar and in figures. */
  health: number;
  /** Its whole health; 0 hides the bar and the figures. Default 1. */
  healthMax?: number;
  /** Its stats on tags, keyed rows of { id, label, value }: label short as the game words it (ATK), value its figure (12). */
  stats?: ReadonlyArray<{ id: string; label: string; value: string }>;
  /** Each unit or subgroup selected, as cards in the game's order (shown when there are two or more; two rows, then they scroll), keyed rows of { id, name, kind, portrait, icon, count, health, healthMax }: portrait a texture, 0 draws icon from the atlas; count shown above 1 on a tag; health over healthMax a bar on the card, green, gold when hurt and red when low (data-tone). */
  units?: ReadonlyArray<{ id: string; name: string; kind: string; portrait: Texture | 0; icon: string; count: number; health: number; healthMax: number }>;
  /** The card whose unit or subgroup the panel shows (its edge lit, aria-selected); empty none. */
  focused: string;
  /** Choose a card (its key: show that unit or subgroup). */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * The selection panel at the foot: the portrait in a tile with a lit edge,
 * its health as a bar and in figures under it; the name large with how
 * many are selected, its class line in small capitals, what it is doing
 * and its stats on tags; and every unit selected as a card with its health,
 * the focused one lit. Reports choose (a card's key: show that unit or
 * subgroup). The game owns every figure and what the panel shows.
 */
export function StrategySelection(props: StrategySelectionProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-strategy-selection @container/strategy-selection flex-row items-start gap-x-lg w-full @Layout.text text-fg ${props.class ?? ""}`} label={props.name !== "" ? props.name : t("strategy.selection.title")} data-kind-unit={props.kind === "unit"} data-kind-building={props.kind === "building"} data-compact={dock?.().compact}>
      <Show when={props.name !== ""} fallback={
          <Text class={`@Layout.fill py-4 text-center text-xs font-semibold tracking-label uppercase text-fg-muted`} role="status">
            {t("strategy.selection.empty")}
          </Text>
      }>
        <View class={`flex-col gap-y-1.25 min-w-xl @max-reflow/strategy-selection:gap-y-0.75 group-data-compact/dock-strategy-selection:gap-y-0.75 @max-reflow/strategy-selection:min-w-icon-xxl group-data-compact/dock-strategy-selection:min-w-icon-xxl`}>
          <View class={`self-center size-xl @max-reflow/strategy-selection:size-icon-xxl group-data-compact/dock-strategy-selection:size-icon-xxl p-0.5 rounded-card bg-hud-accent`}>
            <View class={`size-full flex-row items-center justify-center overflow-hidden rounded-card bg-plate-hi`}>
              <Show when={props.portrait} fallback={
                  <Icon class={`size-11/20 text-fg`} name={props.icon} />
              }>
                <Image class="size-full" src={props.portrait} />
              </Show>
            </View>
          </View>
          <Show when={(props.healthMax ?? 1) > 0}>
            <View
              class={`group/health relative h-meter @max-reflow/strategy-selection:h-meter-thin group-data-compact/dock-strategy-selection:h-meter-thin overflow-hidden bg-track shadow-raise ring ring-rim`}
              role="meter"
              label={t("strategy.selection.health")}
              valueMin={0}
              valueMax={props.healthMax ?? 1}
              valueNow={props.health <= 0 ? 0 : props.health}
              data-hurt={props.health / (props.healthMax ?? 1) <= 0.6}
              data-low={props.health / (props.healthMax ?? 1) <= 0.3}
            >
              <View class={`absolute inset-y-0 start-0 bg-success bg-linear-to-b from-sheen to-transparent to-50% group-data-hurt/health:bg-gold group-data-low/health:bg-danger`} style={{ width: `${(props.health <= 0 ? 0 : props.health >= (props.healthMax ?? 1) ? 1 : props.health / (props.healthMax ?? 1)) * 100}%` }} />
            </View>
            <View class={`flex-row justify-center items-baseline gap-x-0.75`}>
              <Text class={` text-caption font-bold tabular-nums whitespace-nowrap`}>
                {formatNumber(props.health)}
              </Text>
              <Text class={` text-caption font-bold tabular-nums whitespace-nowrap text-fg-muted @max-reflow/strategy-selection:hidden group-data-compact/dock-strategy-selection:hidden`}>
                {t("strategy.selection.healthMax", { max: props.healthMax ?? 1 })}
              </Text>
            </View>
          </Show>
        </View>
        <View class={`flex-col gap-y-2 @Layout.fill @max-reflow/strategy-selection:gap-y-1.25 group-data-compact/dock-strategy-selection:gap-y-1.25`}>
          <View class={`flex-row flex-wrap items-start justify-between gap-x-3 gap-y-1 @Layout.text`}>
            <View class={`flex-col gap-y-0.25 @Layout.fill`}>
              <View class={`flex-row items-baseline gap-x-1.5 @Layout.text`}>
                <Text class={`@Layout.text text-xl leading-tight font-bold whitespace-nowrap overflow-hidden @max-reflow/strategy-selection:text-base group-data-compact/dock-strategy-selection:text-base`}>
                  {props.name}
                </Text>
                <Show when={props.count > 1}>
                  <Text class={` text-base font-bold tabular-nums whitespace-nowrap text-fg-muted @max-reflow/strategy-selection:text-caption group-data-compact/dock-strategy-selection:text-caption`}>
                    {t("strategy.selection.count", { count: props.count })}
                  </Text>
                </Show>
              </View>
              <Show when={props.line !== ""}>
                <Text class={`@Layout.text text-xs font-semibold tracking-label uppercase whitespace-nowrap overflow-hidden text-fg-muted @max-reflow/strategy-selection:text-xs group-data-compact/dock-strategy-selection:text-xs @max-reflow/strategy-selection:tracking-normal group-data-compact/dock-strategy-selection:tracking-normal`}>
                  {props.line}
                </Text>
              </Show>
            </View>
            <Show when={(props.stats ?? []).length || props.status !== ""}>
              <View class={`flex-row flex-wrap items-center justify-end gap-x-1.25 gap-y-1 @Layout.text`} role="list" label={t("strategy.selection.stats")}>
                <Show when={props.status !== ""}>
                  <Text class={`@Layout.text leading-loose text-xs font-bold whitespace-nowrap overflow-hidden text-gold ${packClass("Chip", "frame")}`} role="status">
                    {props.status}
                  </Text>
                </Show>
                <For each={props.stats ?? []} key={(s) => s.id}>
                  {(s) => (
                  <Text class={`@Layout.text leading-loose text-xs font-bold whitespace-nowrap overflow-hidden ${packClass("Chip", "frame")}`} role="listitem" label={t("strategy.selection.stat", { label: s().label, value: s().value })}>
                    {t("strategy.selection.stat", { label: s().label, value: s().value })}
                  </Text>
                  )}
                </For>
              </View>
            </Show>
          </View>
          <Show when={(props.units ?? []).length > 1}>
            <Scroll class={`@Layout.text w-full max-h-xl @max-reflow/strategy-selection:max-h-none group-data-compact/dock-strategy-selection:max-h-none`} contentClass="@Layout.content w-full" role="listbox" label={t("strategy.selection.units")}>
              <View class={`flex flex-wrap content-start gap-1 @Layout.content w-full @max-reflow/strategy-selection:flex-nowrap group-data-compact/dock-strategy-selection:flex-nowrap`}>
              <For each={props.units ?? []} key={(u) => u.id}>
                {(u, i) => (
                <View
                  class={`flex-row items-center justify-center gap-1 p-0.5 size-sm @max-reflow/strategy-selection:size-md group-data-compact/dock-strategy-selection:size-md @max-reflow/strategy-selection:data-past:hidden group-data-compact/dock-strategy-selection:data-past:hidden ${u().id === props.focused ? "rounded-button bg-hud-accent text-hud-accent-fg shadow-none" : packClass("Button", "plate")}`}
                  role="option"
                  label={u().name}
                  description={t("strategy.selection.unitValue", { count: u().count, now: u().health, max: u().healthMax })}
                  selected={u().id === props.focused}
                  data-kind-unit={u().kind === "unit"}
                  data-kind-building={u().kind === "building"}
                  data-past={i() >= 4}
                  onPress={(e) => props.onChoose?.(e, u().id)}
                >
                  <View class="relative size-full overflow-hidden">
                    <Show when={u().portrait} fallback={
                        <View class="absolute inset-0 flex-row items-center justify-center bg-linear-to-b from-plate-hi to-plate-lo">
                          <Icon class={`size-3/5`} name={u().icon} />
                        </View>
                    }>
                      <Image class="absolute inset-0 size-full" src={u().portrait} />
                    </Show>
                    <Show when={u().count > 1}>
                      <Text class={`absolute end-0 top-0 leading-tight text-xs font-bold whitespace-nowrap ${packClass("Chip", "frame", "tight")}`}>
                        {t("strategy.selection.count", { count: u().count })}
                      </Text>
                    </Show>
                    <View
                      class={`group/meter absolute start-xxs end-xxs bottom-xxs h-indicator overflow-hidden bg-track`}
                      data-hurt={u().healthMax > 0 && u().health / u().healthMax <= 0.6 && u().health / u().healthMax > 0.3}
                      data-low={u().healthMax > 0 && u().health / u().healthMax <= 0.3}
                    >
                      <View class={`absolute inset-y-0 start-0 bg-success group-data-hurt/meter:bg-gold group-data-low/meter:bg-danger`} style={{ width: `${(u().healthMax <= 0 || u().health <= 0 ? 0 : u().health >= u().healthMax ? 1 : u().health / u().healthMax) * 100}%` }} />
                    </View>
                  </View>
                </View>
                )}
              </For>
              <Show when={(props.units ?? []).length > 4}>
                <View class={`hidden @max-reflow/strategy-selection:flex-row group-data-compact/dock-strategy-selection:flex-row @max-reflow/strategy-selection:items-center group-data-compact/dock-strategy-selection:items-center @max-reflow/strategy-selection:justify-center group-data-compact/dock-strategy-selection:justify-center @max-reflow/strategy-selection:size-md group-data-compact/dock-strategy-selection:size-md text-caption font-bold tabular-nums whitespace-nowrap ${packClass("Chip", "frame")}`} role="status" label={t("strategy.selection.more", { n: (props.units ?? []).length - 4 })}>
                  <Text>{t("strategy.selection.moreCount", { n: (props.units ?? []).length - 4 })}</Text>
                </View>
              </Show>
              </View>
            </Scroll>
          </Show>
        </View>
      </Show>
    </View>
  );
}

/** Where it belongs: a piece of the strategy HUD's bottom panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<StrategySelectionProps>> = {
  default: {"name":"Men-at-Arms","count":12,"kind":"unit","line":"Heavy infantry · Veteran II","status":"","portrait":0,"icon":"sword","health":1476,"healthMax":1800,"stats":[{"id":"atk","label":"ATK","value":"12"},{"id":"arm","label":"ARM","value":"4"},{"id":"spd","label":"SPD","value":"3.2"}],"focused":"m1","units":[{"id":"m1","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":90,"healthMax":100},{"id":"m2","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":55,"healthMax":100},{"id":"m3","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"m4","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":25,"healthMax":100},{"id":"m5","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":80,"healthMax":100},{"id":"m6","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"m7","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"a1","name":"Archer","kind":"unit","portrait":0,"icon":"bolt","count":1,"health":70,"healthMax":100},{"id":"a2","name":"Archer","kind":"unit","portrait":0,"icon":"bolt","count":1,"health":100,"healthMax":100},{"id":"a3","name":"Archer","kind":"unit","portrait":0,"icon":"bolt","count":1,"health":45,"healthMax":100},{"id":"a4","name":"Archer","kind":"unit","portrait":0,"icon":"bolt","count":1,"health":100,"healthMax":100},{"id":"a5","name":"Archer","kind":"unit","portrait":0,"icon":"bolt","count":1,"health":95,"healthMax":100}]},
  single: {"name":"Stone Keep","count":1,"kind":"building","line":"Town centre","status":"Training","portrait":0,"icon":"home","health":1850,"healthMax":2400,"stats":[{"id":"arm","label":"ARM","value":"18"},{"id":"gar","label":"GARRISON","value":"10"}],"focused":"","units":[]},
  empty: {"name":"","count":0,"kind":"unit","line":"","status":"","portrait":0,"icon":"","health":0,"healthMax":0,"stats":[],"focused":"","units":[]},
  groups: {"name":"Spearmen","count":6,"kind":"unit","line":"Light infantry","status":"Holding","portrait":0,"icon":"sword","health":340,"healthMax":420,"stats":[{"id":"atk","label":"ATK","value":"6"},{"id":"arm","label":"ARM","value":"1"}],"focused":"spear","units":[{"id":"spear","name":"Spearmen","kind":"unit","portrait":0,"icon":"sword","count":6,"health":340,"healthMax":420},{"id":"archer","name":"Archers","kind":"unit","portrait":0,"icon":"bolt","count":2,"health":150,"healthMax":160},{"id":"captain","name":"Captain Ilse","kind":"unit","portrait":0,"icon":"crown","count":1,"health":96,"healthMax":300}]},
  dense: {"name":"Men-at-Arms","count":40,"kind":"unit","line":"Heavy infantry","status":"","portrait":0,"icon":"sword","health":3610,"healthMax":4000,"stats":[{"id":"atk","label":"ATK","value":"12"},{"id":"arm","label":"ARM","value":"4"}],"focused":"u1","units":[{"id":"u1","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u2","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":90,"healthMax":100},{"id":"u3","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":80,"healthMax":100},{"id":"u4","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":70,"healthMax":100},{"id":"u5","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":60,"healthMax":100},{"id":"u6","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":50,"healthMax":100},{"id":"u7","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":40,"healthMax":100},{"id":"u8","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":30,"healthMax":100},{"id":"u9","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":20,"healthMax":100},{"id":"u10","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":10,"healthMax":100},{"id":"u11","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u12","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u13","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u14","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u15","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u16","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u17","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u18","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u19","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u20","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u21","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u22","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u23","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u24","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u25","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u26","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u27","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u28","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u29","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u30","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u31","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u32","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u33","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u34","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u35","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u36","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u37","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u38","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u39","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100},{"id":"u40","name":"Man-at-Arms","kind":"unit","portrait":0,"icon":"sword","count":1,"health":100,"healthMax":100}]},
  overflow: {"name":"Grand Marshal Aurelia von Hohenstaufen-Wittelsbach the Unyielding","count":1284,"kind":"unit","line":"Hero · Commander of the Northern Expeditionary Host","status":"Channelling the Banner of the Old Kingdom","portrait":0,"icon":"crown","health":2,"healthMax":1800000,"stats":[{"id":"atk","label":"ATTACK","value":"1,240,500"},{"id":"arm","label":"ARMOUR","value":"35"},{"id":"spd","label":"SPEED","value":"3.2"},{"id":"rng","label":"RANGE","value":"14"}],"focused":"u7","units":[{"id":"u1","name":"Spearmen","kind":"unit","portrait":0,"icon":"sword","count":12,"health":900,"healthMax":960},{"id":"u2","name":"Archers","kind":"unit","portrait":0,"icon":"bolt","count":8,"health":500,"healthMax":640},{"id":"u3","name":"Knights","kind":"unit","portrait":0,"icon":"shield","count":6,"health":1100,"healthMax":1500},{"id":"u4","name":"Healers","kind":"unit","portrait":0,"icon":"potion","count":4,"health":220,"healthMax":320},{"id":"u5","name":"Scouts","kind":"unit","portrait":0,"icon":"map","count":3,"health":40,"healthMax":300},{"id":"u6","name":"Rams","kind":"unit","portrait":0,"icon":"bomb","count":2,"health":600,"healthMax":1400},{"id":"u7","name":"Grand Marshal Aurelia","kind":"unit","portrait":0,"icon":"crown","count":1,"health":2,"healthMax":1800},{"id":"u8","name":"Crossbowmen","kind":"unit","portrait":0,"icon":"bolt","count":1284,"health":480,"healthMax":480},{"id":"b1","name":"Watchtower","kind":"building","portrait":0,"icon":"flag","count":2,"health":700,"healthMax":900},{"id":"b2","name":"Barracks","kind":"building","portrait":0,"icon":"home","count":1,"health":1500,"healthMax":1500}]},
};
