import { Button } from "../../controls/button";
import { For, Icon, Scroll, Show, Text, View, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import "./shooter.en.strings.ts";

export interface LoadoutCategory {
  id: string;
  /** An empty label takes the kit's string for the id (shooter.loadout.category.<id>). */
  label?: string;
}

export interface LoadoutWeaponStat {
  id: string;
  label: string;
  /** Numeric stat value (0..max, default max 100) used for bar fill and comparison delta. */
  value: number;
  /** Maximum scale for this stat bar (default 100). */
  max?: number;
  /** Optional formatted display figure (e.g. "42 dmg"); defaults to formatted value. */
  display?: string;
}

export interface LoadoutSlot {
  id: string;
  /** A category's id. */
  category: string;
  /** What it is. */
  name: string;
  /** An icon of the style's atlas. */
  icon?: string;
  /** A short line under the name (ammunition, damage). */
  detail?: string;
  /** Optional weapon stat rows compared live against the currently equipped item in the same category. */
  stats?: ReadonlyArray<LoadoutWeaponStat>;
  /** It is carried now. */
  equipped?: boolean;
  /** It cannot be chosen yet (shown with its cost). */
  locked?: boolean;
  /** Its cost text; empty is none. */
  cost?: string;
}

export interface LoadoutProps {
  class?: string;
  /** The page's heading; empty takes the kit's (shooter.loadout.title, Loadout). */
  title?: string;
  /** Optional current buy-phase credits displayed in the economy header. */
  credits?: string;
  /** Optional secondary economy note (e.g. "Min next round: 2,400"). */
  minNextRound?: string;
  /** The slot groups in order. */
  categories?: ReadonlyArray<LoadoutCategory>;
  /** What can be carried. */
  slots?: ReadonlyArray<LoadoutSlot>;
  /** The slot id selected now (empty: none). */
  selected?: string;
  /** Choose a slot. */
  onSelect?: (e: UiEvent, id: string) => void;
  /** Equip. */
  onEquip?: (e: UiEvent, id: string) => void;
  /** Back. */
  onBack?: (e: UiEvent) => void;
}

/**
 * Tactical shooter buy/loadout screen: economy header (credits + next-round
 * floor), categorized weapon columns, and a live weapon stat comparison panel
 * showing positive/negative deltas against the currently equipped weapon in
 * the same slot.
 */
export function Loadout(props: LoadoutProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("shooter.loadout.title");
  const selected = () => (props.slots ?? []).find((s) => s.id == props.selected);
  const equippedPeer = () => {
    const sel = selected();
    if (!sel) return undefined;
    return (props.slots ?? []).find((s) => s.category === sel.category && s.equipped && s.id !== sel.id);
  };
  const categoryLabel = (c: LoadoutCategory) => (c.label ?? "") != "" ? c.label : t(`shooter.loadout.category.${c.id}`);
  const KEY = `@Layout.content pointer-coarse:hidden ${packClass("Loadout", "key")}`;
  return (
    <View class={`@Layout.pane @container/loadout-body flex-col w-full h-full max-w-full gap-y-3 ${packClass("Panel", "frame")} ${props.class ?? ""}`} role="group" label={heading()}>
      {/* Header with optional tactical economy strip */}
      <View class="flex-row flex-wrap items-center justify-between gap-2 w-full">
        <Text class={`@Layout.text ${packClass("Loadout", "heading")} whitespace-nowrap truncate`}>{heading()}</Text>
        <Show when={(props.credits ?? "") !== ""}>
          <View class={`flex-row items-center gap-x-2.5 px-3 py-1 rounded-card ${packClass("Well", "frame")}`} role="status" label={t("shooter.loadout.credits")}>
            <View class="flex-row items-center gap-x-1.5">
              <Icon class={`size-icon-sm text-gold ${packClass("Loadout", "cost-icon")}`} name="coin" />
              <Text class={`text-lg font-bold tabular-nums text-gold whitespace-nowrap ${packClass("Loadout", "cost")}`}>{props.credits}</Text>
            </View>
            <Show when={(props.minNextRound ?? "") !== ""}>
              <View class="w-line h-sm bg-border-strong" />
              <Text class="text-xs text-fg-muted whitespace-nowrap">{props.minNextRound}</Text>
            </Show>
          </View>
        </Show>
      </View>
      <View class="@Layout.fill flex-col gap-y-3 min-h-0">
        <View class="@Layout.fill flex-row flex-wrap gap-4 min-h-0">
          <Scroll class={`@Layout.fill min-w-pane-xs ${packClass("Loadout", "list")}`} contentClass="@Layout.content w-full pe-2">
            <View class="flex-row flex-wrap gap-x-4 gap-y-4 content-start">
            <For each={props.categories ?? []} key={(c) => c.id}>
              {(c) => (
                <View class="group/cat w-6xl @Layout.viewport flex-col" label={categoryLabel(c())}>
                  <Text class={`w-full pb-1 ${packClass("Loadout", "category")}`}>{categoryLabel(c())}</Text>
                  <View class={`flex-col gap-y-1.5 pt-2 ${packClass("List", "cascade")}`}>
                    <For each={(props.slots ?? []).filter((s) => s.category == c().id)} key={(s) => s.id}>
                      {(s) => (
                        <Button
                          class={`group/item flex-row items-center gap-x-3 w-full min-h-control py-2 px-3 ${packClass("Loadout", "item")} ${s().id == props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")} ${packClass("Loadout", "item-state")}`}
                          variant="ghost"
                          label={s().name}
                          pressed={s().id == props.selected}
                          disabled={s().locked}
                          onPress={(e) => props.onSelect?.(e, s().id)}
                          data-selected={s().id == props.selected}
                          data-locked={s().locked === true}
                        >
                          <Icon class={`@Layout.content size-icon-lg ${packClass("Loadout", "icon")}`} name={s().locked ? "lock" : s().icon ?? ""} />
                          <View class="@Layout.fill flex-col items-start gap-y-0.25">
                            <Text class={`w-full text-start ${packClass("Loadout", "name")}`}>{s().name}</Text>
                            <Show when={(s().detail ?? "") != "" || s().equipped}>
                              <View class="flex-row flex-wrap items-center gap-x-1.5 gap-y-0.25">
                                <Show when={(s().detail ?? "") != ""}>
                                  <Text class={`text-start ${packClass("Loadout", "detail")} whitespace-nowrap`}>{s().detail}</Text>
                                </Show>
                                <Show when={s().equipped}>
                                  <Badge tone="success" variant="solid">
                                    {t("shooter.loadout.equipped")}
                                  </Badge>
                                </Show>
                              </View>
                            </Show>
                          </View>
                          <Show when={(s().cost ?? "") != ""}>
                            <View class="@Layout.content flex-row items-center gap-x-1">
                              <Icon class={`@Layout.content size-icon-sm ${packClass("Loadout", "cost-icon")}`} name="coin" />
                              <Text class={`${packClass("Loadout", "cost")} whitespace-nowrap`}>{s().cost}</Text>
                            </View>
                          </Show>
                        </Button>
                      )}
                    </For>
                  </View>
                </View>
              )}
            </For>
            <Show when={(props.slots ?? []).length == 0}>
              <EmptyState icon="shield" title={t("shooter.loadout.empty")} />
            </Show>
            </View>
          </Scroll>
          {/* Weapon stat comparison inspector */}
          <Show when={(selected()?.stats ?? []).length > 0}>
            <View class={`@Layout.content w-6xl max-w-full flex-col gap-y-2.5 p-3 rounded-card self-start ${packClass("Well", "frame")}`} role="region" label={t("shooter.loadout.stats")}>
              <View class="flex-row items-center gap-x-2">
                <View class={`flex items-center justify-center size-control-lg rounded-control ${packClass("Tile", "frame")}`}>
                  <Icon class="size-icon-lg text-accent-ink" name={selected()?.icon || "sword"} />
                </View>
                <View class="@Layout.fill flex-col gap-0 min-w-0">
                  <Text class={`text-sm font-bold truncate ${packClass("Loadout", "name")}`}>{selected()?.name}</Text>
                  <Show when={(selected()?.detail ?? "") !== ""}>
                    <Text class={`text-xs truncate ${packClass("Loadout", "detail")}`}>{selected()?.detail}</Text>
                  </Show>
                </View>
              </View>
              <View class="flex-col gap-y-2 w-full" role="list">
                <For each={selected()?.stats ?? []} key={(st) => st.id}>
                  {(st) => {
                    const maxVal = () => Math.max(st().max ?? 100, 1);
                    const valPct = () => Math.min(Math.max(st().value / maxVal(), 0), 1) * 100;
                    const peerVal = () => equippedPeer()?.stats?.find((p) => p.id === st().id)?.value;
                    const delta = () => (peerVal() !== undefined ? st().value - (peerVal() ?? 0) : 0);
                    const basePct = () =>
                      peerVal() !== undefined
                        ? Math.min(Math.max(Math.min(st().value, peerVal()!) / maxVal(), 0), 1) * 100
                        : valPct();
                    const deltaPct = () =>
                      peerVal() !== undefined
                        ? Math.min(Math.max(Math.abs(delta()) / maxVal(), 0), 1) * 100
                        : 0;
                    return (
                      <View class="flex-col gap-y-0.5 w-full" role="listitem">
                        <View class="flex-row items-baseline justify-between gap-2 w-full">
                          <Text class="text-xs text-fg-muted whitespace-nowrap truncate">{st().label}</Text>
                          <View class="flex-row items-baseline gap-x-1 @Layout.content">
                            <Text class="text-xs font-bold tabular-nums text-fg whitespace-nowrap">
                              {st().display ?? formatNumber(st().value)}
                            </Text>
                            <Show when={delta() !== 0}>
                              <Text class={`text-2xs font-bold tabular-nums whitespace-nowrap ${delta() > 0 ? "text-success" : "text-danger"}`}>
                                {delta() > 0 ? `+${formatNumber(delta())}` : formatNumber(delta())}
                              </Text>
                            </Show>
                          </View>
                        </View>
                        <View class="relative w-full h-meter rounded-capsule bg-track overflow-hidden">
                          <View class="absolute inset-y-0 start-0 bg-accent rounded-capsule" style={{ width: `${basePct()}%` }} />
                          <Show when={delta() !== 0}>
                            <View
                              class={`absolute inset-y-0 rounded-capsule ${delta() > 0 ? "bg-success" : "bg-danger"}`}
                              style={{ left: `${basePct()}%`, width: `${deltaPct()}%` }}
                            />
                          </Show>
                        </View>
                      </View>
                    );
                  }}
                </For>
              </View>
            </View>
          </Show>
        </View>
        <View class="flex-row flex-wrap justify-end gap-x-2 gap-y-2">
          <Button class="min-w-xxl @max-reflow/loadout-body:@Layout.action" variant="neutral" label={t("shooter.loadout.back")} onPress={(e) => props.onBack?.(e)}>
            <Text class={KEY} glyph="back" />
            <Text>{t("shooter.loadout.back")}</Text>
          </Button>
          <Show when={selected()}>
            <Button
              class="min-w-xxl @max-reflow/loadout-body:@Layout.action"
              variant="primary"
              label={t("shooter.loadout.equip")}
              disabled={selected()?.locked || selected()?.equipped}
              onPress={(e) => props.onEquip?.(e, props.selected ?? "")}
            >
              <Text class={KEY} glyph="details" />
              <Text>{t("shooter.loadout.equip")}</Text>
            </Button>
          </Show>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<LoadoutProps>> = {
  default: {"title":"","credits":"4,350","minNextRound":"Min next: 2,400","selected":"halcyon","categories":[{"id":"primary","label":""},{"id":"secondary","label":""},{"id":"melee","label":""}],"slots":[{"id":"strider","category":"primary","name":"Strider AR","icon":"sword","detail":"25 / 75","equipped":true,"locked":false,"cost":"2,900","stats":[{"id":"dmg","label":"Damage","value":76},{"id":"rof","label":"Fire Rate","value":68},{"id":"rng","label":"Range","value":80},{"id":"ctl","label":"Control","value":64}]},{"id":"halcyon","category":"primary","name":"Halcyon","icon":"sword","detail":"30 / 90","equipped":false,"locked":false,"cost":"2,900","stats":[{"id":"dmg","label":"Damage","value":68},{"id":"rof","label":"Fire Rate","value":84},{"id":"rng","label":"Range","value":74},{"id":"ctl","label":"Control","value":82}]},{"id":"pike","category":"primary","name":"Pike .50","icon":"sword","detail":"5 / 10","equipped":false,"locked":true,"cost":"4,700","stats":[{"id":"dmg","label":"Damage","value":98},{"id":"rof","label":"Fire Rate","value":22},{"id":"rng","label":"Range","value":96},{"id":"ctl","label":"Control","value":45}]},{"id":"wren","category":"secondary","name":"Wren Pistol","icon":"bolt","detail":"15 / 45","equipped":true,"locked":false,"cost":"500","stats":[{"id":"dmg","label":"Damage","value":44},{"id":"rof","label":"Fire Rate","value":72},{"id":"rng","label":"Range","value":48},{"id":"ctl","label":"Control","value":88}]},{"id":"knife","category":"melee","name":"Field Knife","icon":"sword","detail":"","equipped":true,"locked":false,"cost":""}]},
};
