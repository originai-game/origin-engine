import { For, Icon, Image, Show, Text, View, formatDuration, formatNumber, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { Spinner } from "../base/spinner";
import "./boss-bar.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel } from "./hud-plate";

export interface BossBarPhase {
  id: string;
  label?: string;
  complete?: boolean;
  /** Optional health fraction (0 to 1) where this phase begins; omitted distributes phases evenly. */
  at?: number;
}

export interface BossBarWeakness {
  id: string;
  /** For a reader. */
  name?: string;
  /** A texture (og.load.texture); 0 draws the glyph in its place. */
  icon?: Texture | 0;
  /** An icon name, in art's place. */
  glyph?: string;
  /** Optional colour tone override: fire, frost, shock, poison, arcane, holy, dark. */
  tone?: string;
}

export interface BossBarDebuff {
  id: string;
  icon: string;
  name?: string;
  stacks?: number;
  remaining?: number;
}

export interface BossBarProps {
  class?: string;
  /** The boss name; empty uses Boss. */
  name?: string;
  /** The boss's title as the game words it (Warden of the Ninefold Gate), beside the name; empty hides it. */
  epithet?: string;
  /** Health, clamped to the supplied range for display; its share of max stands in figures at the bar's end. */
  value?: number;
  /** Full health; a nonpositive capacity shows no health instead of dividing by zero. */
  max?: number;
  /** Health before the latest loss, held as long as the game wants it shown: a light ghost behind the fill, the health just lost. Absent, the ghost rests at the fill and lags it on each loss by itself. */
  ghost?: number;
  /** Keyed phases in the fight's order; the game owns phase progression. A diamond on the bar marks each boundary between phases (the first phase is the bar's right end), dimmed once health has passed it. */
  phases?: ReadonlyArray<BossBarPhase>;
  /** The current phase's stable id; read out with the health. */
  phase?: string;
  /** The stagger gauge's fill, 0 to 1 (the boss breaks at 1); negative hides the gauge. */
  stagger?: number;
  /** Cells the stagger gauge is cut into (10). */
  staggerCells?: number;
  /** The elements the boss is weak to, keyed rows. */
  weaknesses?: ReadonlyArray<BossBarWeakness>;
  /** Optional active debuffs afflicted on the boss, shown in a compact row beneath the gauge. */
  debuffs?: ReadonlyArray<BossBarDebuff>;
  /** Health remains visible, greyed, and a worded invulnerability state is shown. */
  invulnerable?: boolean;
  /** The game has confirmed defeat; this does not follow automatically from zero health. */
  defeated?: boolean;
  /** Waiting for boss data; hides stale health and phases. */
  loading?: boolean;
}

function weaknessToneClass(w: BossBarWeakness): string {
  const key = (w.tone || w.glyph || w.id).toLowerCase();
  if (key.includes("fire") || key.includes("flame") || key.includes("burn")) return "bg-danger-surface border-danger-border text-foe-ink";
  if (key.includes("frost") || key.includes("ice") || key.includes("drop") || key.includes("water")) return "bg-info-surface border-info-border text-info";
  if (key.includes("bolt") || key.includes("shock") || key.includes("lightning") || key.includes("light") || key.includes("holy") || key.includes("star")) return "bg-gold-surface border-gold-border text-gold-hi";
  if (key.includes("poison") || key.includes("leaf") || key.includes("nature") || key.includes("wind")) return "bg-success-surface border-success-border text-success";
  if (key.includes("skull") || key.includes("dark") || key.includes("curse")) return "bg-stage-surface border-stage-border text-epic-hi";
  return "bg-accent-surface border-accent-border text-accent-ink";
}

/**
 * A commanding frameless boss bar across the top of the screen: outlined
 * display typography over a soft radial gradient scrim, a distinct crimson
 * health bar with warm damage-drain ghost and phase boundary diamonds, an
 * amber segmented stagger gauge, larger colour-coded weakness crests, and an
 * optional debuff row. Read only.
 */
export function BossBar(props: BossBarProps) {
  const slot = useDockedHudSlot();
  const max = () => props.max ?? 1;
  const share = () => (max() <= 0 || (props.value ?? 0) <= 0 ? 0 : (props.value ?? 0) >= max() ? 1 : (props.value ?? 0) / max());
  const ghost = () => {
    if (max() <= 0) return 0;
    const g = Math.max(props.ghost ?? 0, props.value ?? 0);
    return g <= 0 ? 0 : g >= max() ? 1 : g / max();
  };
  const shown = () => Math.min(Math.max(props.value ?? 0, 0), Math.max(max(), 0));
  const critical = () => !(props.loading ?? false) && !(props.defeated ?? false) && max() > 0 && (props.value ?? 0) / max() <= 0.25;
  const invulnerable = () => (props.invulnerable ?? false) && !(props.defeated ?? false);
  const staggerCells = () => Math.max(props.staggerCells ?? 10, 1);
  const activePhase = () => {
    const id = props.phase ?? "";
    if (!id) return undefined;
    return (props.phases ?? []).find((p) => p.id === id);
  };
  const phaseLabel = () => activePhase()?.label ?? "";
  const phaseAt = (p: BossBarPhase, indexAfterFirst: number, total: number) => {
    if (typeof p.at === "number" && Number.isFinite(p.at)) return Math.min(Math.max(p.at, 0), 1);
    return total > 0 ? (total - (indexAfterFirst + 1)) / total : 0;
  };
  return (
    <View
      class={`@container/boss group/boss relative flex-col items-center w-pane-lg min-w-0 max-w-full px-3 py-1.5 gap-y-1.5 group-data-compact/boss:gap-y-1 ${packClass("BossBar", "root")} ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="region"
      label={(props.name ?? "") !== "" ? props.name : t("hud.boss-bar.name")}
      busy={props.loading}
    >
      {/* Subtle frameless dark stage scrim so outlined boss typography stays high-contrast over bright skies in all themes. */}
      <View class="absolute inset-0 pointer-events-none bg-gradient-to-b from-stage/85 via-stage/60 to-transparent rounded-panel" />
      <View class="relative flex-col items-center w-full gap-y-0.5">
        <View class="flex-row items-center justify-center w-full @Layout.text gap-x-2">
          <View class="flex-row items-center @Layout.content gap-x-1">
            <View class={`@Layout.content size-dot rotate-45 bg-foe ${packClass("BossBar", "mark")}`} />
            <HudLabel class="text-shadow-lift text-stage-muted">{t("hud.boss-bar.tag")}</HudLabel>
          </View>
          <Text class={`@Layout.text text-shadow-soft ${packClass("BossBar", "name")} whitespace-nowrap truncate ${packClass("Hud", "text")} ${packClass("BossBar", "name-small")} text-stage-fg`}>
            {(props.name ?? "") !== "" ? props.name : t("hud.boss-bar.name")}
          </Text>
          <Show when={phaseLabel() !== ""}>
            <Badge tone="danger" variant="soft" class="@Layout.content">
              {phaseLabel()}
            </Badge>
          </Show>
        </View>
        <Show when={(props.epithet ?? "") !== ""}>
          <Text class={`max-w-full text-center text-shadow-lift ${packClass("BossBar", "epithet")} whitespace-nowrap truncate ${packClass("Hud", "text")} ${packClass("BossBar", "epithet-ink")} text-stage-muted @max-sm/boss:hidden group-data-compact/boss:hidden`}>
            {props.epithet}
          </Text>
        </Show>
      </View>
      <Show when={props.loading} fallback={
        <>
          <View
            class={`group/health relative w-full h-meter-thick rounded-control bg-stage/90 border-hairline border-stage-border overflow-hidden shadow-raise ${packClass("Bar", "frame")} ${packClass("Bar", "frame", "thick")} ${critical() ? packClass("Bar", "frame", "low") : ""}`}
            role="meter"
            label={t("hud.boss-bar.health")}
            valueMin={0}
            valueMax={max() > 0 ? max() : 1}
            valueNow={shown()}
            valueText={phaseLabel() ? `${t("hud.boss-bar.value", { value: shown(), max: max() > 0 ? max() : 0 })} · ${phaseLabel()}` : t("hud.boss-bar.value", { value: shown(), max: max() > 0 ? max() : 0 })}
          >
            <Show when={!(props.defeated ?? false)}>
              <View class={`absolute left-0 top-0 h-full bg-gold-hi/75 ${packClass("Bar", "ghost")} ${packClass("Bar", "trail")}`} data-ghost style={{ width: `${ghost() * 100}%` }} />
            </Show>
            <View
              class={`absolute left-0 top-0 h-full ${invulnerable() ? `bg-silver/60 ${packClass("Bar", "tone", "invulnerable")}` : "bg-gradient-to-r from-danger-lo via-danger-hi to-foe"} ${packClass("Bar", "fill")}`}
              style={{ width: `${share() * 100}%` }}
            />
            <View class="absolute inset-x-0 top-0 h-line bg-lit pointer-events-none" />
            <For each={(props.phases ?? []).slice(1)} key={(p) => p.id}>
              {(p, i) => {
                const pos = () => phaseAt(p(), i(), (props.phases ?? []).length);
                return (
                  <View
                    class={`absolute top-1/2 -translate-x-1/2 -translate-y-1/2 size-dot-lg ${packClass("BossBar", "phase")} @max-sm/boss:size-dot group-data-compact/boss:size-dot ${packClass("Boss", "phase")}`}
                    data-passed={p().complete === true || (max() > 0 && (props.value ?? 0) / max() <= pos())}
                    style={{ left: `${pos() * 100}%` }}
                  />
                );
              }}
            </For>
          </View>
          <View class="relative flex-row items-center justify-between w-full @Layout.text gap-x-3">
            <Show when={(props.stagger ?? -1) >= 0}>
              <View class="@Layout.fill flex-row items-center gap-x-1.5 max-w-1/2">
                <HudLabel class="@Layout.content text-shadow-lift text-stage-muted">{t("hud.boss-bar.stagger")}</HudLabel>
                <View
                  class={`relative @Layout.fill min-w-control h-meter rounded-control bg-stage/90 border-hairline border-stage-border overflow-hidden ${packClass("Bar", "frame")}`}
                  role="meter"
                  label={t("hud.boss-bar.stagger")}
                  valueMin={0}
                  valueMax={100}
                  valueNow={(props.stagger ?? 0) >= 1 ? 100 : (props.stagger ?? 0) * 100}
                >
                  <View
                    class="absolute left-0 top-0 h-full bg-gradient-to-r from-warn-lo via-warn-hi to-gold"
                    style={{ width: `${Math.min(Math.max(props.stagger ?? 0, 0), 1) * 100}%` }}
                  />
                  <For each={Array.from({ length: Math.max(staggerCells() - 1, 0) }, (_, n) => n)}>
                    {(n) => <View class={`absolute top-0 bottom-0 -translate-x-full ${packClass("Bar", "tick")}`} style={{ left: `${((n() + 1) / staggerCells()) * 100}%` }} />}
                  </For>
                </View>
              </View>
            </Show>
            <View class="flex-row items-center ms-auto @Layout.text gap-x-1.5">
              <Show when={(props.defeated ?? false) || invulnerable()}>
                <Text class={`@Layout.content whitespace-nowrap text-shadow-lift ${packClass("Boss", "status")} bg-none bg-stage/85 text-stage-fg px-1.5 py-0.5 rounded-control`} role="status">
                  {(props.defeated ?? false) ? t("hud.boss-bar.defeated") : t("hud.boss-bar.invulnerable")}
                </Text>
              </Show>
              <For each={props.weaknesses ?? []} key={(w) => w.id}>
                {(w) => (
                  <View
                    class={`relative @Layout.content size-icon-lg p-0.5 rounded-control border-hairline shadow-raise flex-row items-center justify-center ${weaknessToneClass(w())} ${packClass("BossBar", "icon-frame")} @max-sm/boss:size-icon group-data-compact/boss:size-icon`}
                    role="image"
                    label={t("hud.boss-bar.weak", { name: w().name ?? "" })}
                  >
                    <Show
                      when={w().icon}
                      fallback={
                        <Show when={w().glyph}>
                          <Icon class={`size-icon-sm ${packClass("BossBar", "icon")}`} name={w().glyph} />
                        </Show>
                      }
                    >
                      <Image class={`size-full ${packClass("BossBar", "image")} object-cover`} src={w().icon} />
                    </Show>
                  </View>
                )}
              </For>
              <Text class={`@Layout.content whitespace-nowrap text-shadow-lift font-bold tabular-nums ${packClass("Boss", "figure")} bg-none bg-stage/85 text-stage-fg px-1.5 py-0.5 rounded-control`}>
                {`${formatNumber(share() * 100, { decimals: 0 })}%`}
              </Text>
            </View>
          </View>
          <Show when={(props.debuffs ?? []).length > 0}>
            <View class="relative flex-row flex-wrap items-center justify-start w-full gap-1.5" role="list">
              <For each={props.debuffs ?? []} key={(d) => d.id}>
                {(d) => (
                  <View class="flex-row items-center gap-1 px-1.5 py-0.5 rounded-control bg-stage/90 border-hairline border-danger-border" role="listitem" label={d().name ?? d().id}>
                    <View class="relative flex items-center justify-center size-icon-sm">
                      <Icon class="size-icon-xs text-stage-danger" name={d().icon} />
                    </View>
                    <Show when={(d().stacks ?? 0) > 1}>
                      <Text class="text-2xs font-bold tabular-nums text-fx-gold leading-flat">{`×${formatNumber(d().stacks ?? 0)}`}</Text>
                    </Show>
                    <Show when={(d().remaining ?? 0) > 0}>
                      <Text class="text-2xs font-semibold tabular-nums text-stage-fg leading-flat">
                        {(d().remaining ?? 0) < 10 ? `${formatNumber(d().remaining ?? 0, { decimals: 1 })}s` : formatDuration(d().remaining ?? 0)}
                      </Text>
                    </Show>
                  </View>
                )}
              </For>
            </View>
          </Show>
        </>
      }>
        <View class="relative flex-row items-center gap-x-1">
          <Spinner size="sm" name={t("hud.boss-bar.loading")} />
          <Text class={`whitespace-nowrap text-shadow-lift ${packClass("Hud", "label")} text-stage-fg`} role="status">
            {t("hud.boss-bar.loading")}
          </Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<BossBarProps>> = {
  default: {"name":"Ashen Colossus","epithet":"Warden of the Ninefold Gate","value":5800,"max":10000,"ghost":7100,"phases":[{"id":"shell","label":"Shell","complete":true},{"id":"storm","label":"Storm","complete":false},{"id":"core","label":"Core","complete":false}],"phase":"storm","stagger":0.7,"staggerCells":10,"weaknesses":[{"id":"fire","name":"Fire","icon":0,"glyph":"fire"},{"id":"frost","name":"Frost","icon":0,"glyph":"drop"},{"id":"shock","name":"Shock","icon":0,"glyph":"bolt"}],"debuffs":[{"id":"burn","icon":"fire","name":"Burn","stacks":3,"remaining":6.4},{"id":"sunder","icon":"shield","name":"Sunder","stacks":1,"remaining":12}],"invulnerable":false,"defeated":false,"loading":false},
  critical: {"name":"Ashen Colossus","epithet":"","value":900,"max":10000,"ghost":1600,"phases":[],"phase":"","stagger":0,"staggerCells":10,"weaknesses":[],"invulnerable":false,"defeated":false,"loading":false},
  invulnerable: {"name":"The Glass Warden","value":4000,"max":10000,"invulnerable":true,"defeated":false,"loading":false},
  defeated: {"name":"The Glass Warden","value":0,"max":10000,"defeated":true,"invulnerable":false,"loading":false},
  loading: {"name":"Unknown presence","loading":true,"defeated":false,"invulnerable":false},
  overflow: {"name":"The Warden of the Far Northern Observatory and the Drowned Abbey","epithet":"Keeper of the Seventh Bell beneath the Mere, Last of the Tidebound Choir","value":1,"max":10,"ghost":9,"phases":[{"id":"a","label":"A","complete":true},{"id":"b","label":"B","complete":true},{"id":"c","label":"C","complete":true},{"id":"last","label":"The final defence of the observatory","complete":false}],"phase":"last","stagger":1,"staggerCells":40,"weaknesses":[{"id":"a","name":"A","icon":0,"glyph":"fire"},{"id":"b","name":"B","icon":0,"glyph":"drop"},{"id":"c","name":"C","icon":0,"glyph":"bolt"},{"id":"d","name":"D","icon":0,"glyph":"star"},{"id":"e","name":"E","icon":0,"glyph":"skull"}],"invulnerable":false,"defeated":false,"loading":false},
};
