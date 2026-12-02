import { Badge } from "../../controls/badge";
import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, t, Text, View } from "@origingame/engine/ui";
import { HudCounter, HudDivider, HudLabel, HudPlate } from "../hud/hud-plate";
import "./strategy.en.strings.ts";

export interface StrategyResourcesProps {
  class?: string;
  /** The stockpiles in the game's order, keyed rows of { id, name, icon, glyph, amount, cap, rate, trend, note, warn }: name for a reader (Gold); icon its picture (og.load.texture), 0 draws glyph (an icon of the atlas) instead; amount the store as the game words it (1,250); cap a ceiling shown after it (/ 50, the population's), empty none; rate the income as the game words it (+12/s), under the amount, inked by trend (gain, loss or none: data-trend); note a word in place of the rate (Near cap), empty none; warn marks a store at its limit in gold (data-warn). */
  resources?: ReadonlyArray<{ id: string; name: string; icon: Texture | 0; glyph: string; amount: string; cap: string; rate: string; trend: string; note: string; warn: boolean }>;
  /** The age or tier as the game words it (Castle Age), on a lit tag after the stockpiles; empty hides it. */
  tier: string;
}

/**
 * The resource bar at the top left: each stockpile's picture in a cut tile,
 * its amount large (a ceiling after it, dim, as the population's), and its
 * income under it, green while it grows and red while it drains, or the
 * game's word (Near cap) in gold at a limit; the age or tier on a lit tag.
 * The game owns every figure, rate and limit; read only.
 */
export function StrategyResources(props: StrategyResourcesProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-strategy-resources @container/strategy-resources flex-col items-start max-w-full @Layout.text ${props.class ?? ""}`} role="group" label={t("strategy.resources.name")} data-compact={dock?.().compact}>
      <HudPlate variant="ribbon" class="flex-wrap gap-x-3.5 gap-y-1.5 group-data-compact/dock-strategy-resources:w-full group-data-compact/dock-strategy-resources:justify-between group-data-compact/dock-strategy-resources:gap-x-2 group-data-compact/dock-strategy-resources:gap-y-1">
      <For each={props.resources ?? []} key={(r) => r.id}>
        {(r, i) => (
        <>
        <Show when={i() > 0}>
          <HudDivider class="@max-reflow/strategy-resources:hidden group-data-compact/dock-strategy-resources:hidden" />
        </Show>
        <View class={`group/res flex-row items-center gap-x-sm @Layout.text`} role="group" label={t("strategy.resources.value", { name: r().name, amount: r().amount })} data-warn={r().warn}>
          <Show when={r().icon} fallback={
              <Icon class={` size-icon-lg text-fg group-data-warn/res:text-gold @max-reflow/strategy-resources:size-icon-sm group-data-compact/dock-strategy-resources:size-icon-sm`} name={r().glyph} />
          }>
            <Image class={` size-icon rounded-control @max-reflow/strategy-resources:size-icon-xs group-data-compact/dock-strategy-resources:size-icon-xs`} src={r().icon} />
          </Show>
          <View class="flex-col @Layout.text">
            <View class="flex-row items-baseline gap-x-0.75 @Layout.text">
              <HudCounter class="@Layout.text text-xl truncate group-data-warn/res:text-gold @max-reflow/strategy-resources:text-reading group-data-compact/dock-strategy-resources:text-reading">
                {r().amount}
              </HudCounter>
              <Show when={r().cap}>
                <Text class={` text-caption leading-tight font-bold tabular-nums whitespace-nowrap text-fg-muted @max-reflow/strategy-resources:text-xs group-data-compact/dock-strategy-resources:text-xs`}>
                  {t("strategy.resources.cap", { cap: r().cap })}
                </Text>
              </Show>
            </View>
            <Show when={r().note} fallback={
                <Show when={r().rate}>
                  <Text class={`leading-tight text-xs font-semibold tabular-nums whitespace-nowrap text-fg-muted data-gain:text-success data-loss:text-danger data-note:text-gold @max-reflow/strategy-resources:text-xs group-data-compact/dock-strategy-resources:text-xs`} data-gain={r().trend === "gain"} data-loss={r().trend === "loss"} data-note={r().trend === "note"}>
                    {r().rate}
                  </Text>
                </Show>
            }>
              <Text class={`leading-tight text-xs font-semibold tabular-nums whitespace-nowrap text-gold @max-reflow/strategy-resources:text-xs group-data-compact/dock-strategy-resources:text-xs`}>
                {r().note}
              </Text>
            </Show>
          </View>
        </View>
        </>
        )}
      </For>
      <Show when={props.tier !== ""}>
        <Show when={(props.resources ?? []).length}>
          <HudDivider class="@max-reflow/strategy-resources:hidden group-data-compact/dock-strategy-resources:hidden" />
        </Show>
        <Badge tone="accent" variant="solid" class="max-w-full truncate">
          {props.tier}
        </Badge>
      </Show>
      <Show when={!(props.resources ?? []).length && props.tier === ""}>
        <View role="status">
          <HudLabel>{t("strategy.resources.empty")}</HudLabel>
        </View>
      </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<StrategyResourcesProps>> = {
  default: {"tier":"","resources":[{"id":"gold","name":"Gold","icon":0,"glyph":"coin","amount":"1,250","cap":"","rate":"+12/s","trend":"gain","note":"","warn":false},{"id":"wood","name":"Wood","icon":0,"glyph":"leaf","amount":"840","cap":"","rate":"+6/s","trend":"gain","note":"","warn":false},{"id":"food","name":"Food","icon":0,"glyph":"apple","amount":"615","cap":"","rate":"−2/s","trend":"loss","note":"","warn":false},{"id":"crystal","name":"Crystal","icon":0,"glyph":"gem","amount":"90","cap":"","rate":"+0/s","trend":"none","note":"","warn":false},{"id":"pop","name":"Population","icon":0,"glyph":"person","amount":"47","cap":"50","rate":"","trend":"none","note":"Near cap","warn":true}]},
  tier: {"tier":"Castle Age","resources":[{"id":"food","name":"Food","icon":0,"glyph":"apple","amount":"2,410","cap":"","rate":"+31/s","trend":"gain","note":"","warn":false},{"id":"wood","name":"Wood","icon":0,"glyph":"leaf","amount":"1,180","cap":"","rate":"+18/s","trend":"gain","note":"","warn":false},{"id":"gold","name":"Gold","icon":0,"glyph":"coin","amount":"960","cap":"","rate":"+9/s","trend":"gain","note":"","warn":false},{"id":"stone","name":"Stone","icon":0,"glyph":"shield","amount":"350","cap":"","rate":"+2/s","trend":"gain","note":"","warn":false},{"id":"pop","name":"Population","icon":0,"glyph":"person","amount":"112","cap":"200","rate":"","trend":"none","note":"","warn":false}]},
  capped: {"tier":"","resources":[{"id":"gold","name":"Gold","icon":0,"glyph":"coin","amount":"0","cap":"","rate":"−8/s","trend":"loss","note":"","warn":true},{"id":"pop","name":"Population","icon":0,"glyph":"person","amount":"50","cap":"50","rate":"","trend":"none","note":"Housed out","warn":true}]},
  empty: {"tier":"","resources":[]},
  overflow: {"tier":"Imperial Age of the Unconquered Sun","resources":[{"id":"gold","name":"Gold","icon":0,"glyph":"coin","amount":"1,284,000,000","cap":"","rate":"+125,000/s","trend":"gain","note":"","warn":false},{"id":"wood","name":"Wood","icon":0,"glyph":"leaf","amount":"98,765,432","cap":"","rate":"−4,500/s","trend":"loss","note":"","warn":false},{"id":"food","name":"Food","icon":0,"glyph":"apple","amount":"12,000,000","cap":"","rate":"+0/s","trend":"none","note":"","warn":false},{"id":"crystal","name":"Crystal","icon":0,"glyph":"gem","amount":"4,096","cap":"","rate":"+64/s","trend":"gain","note":"","warn":false},{"id":"stone","name":"Stone","icon":0,"glyph":"shield","amount":"55,555","cap":"","rate":"+1/s","trend":"gain","note":"","warn":false},{"id":"favour","name":"Favour","icon":0,"glyph":"star","amount":"999","cap":"","rate":"","trend":"none","note":"Storage full","warn":true},{"id":"pop","name":"Population","icon":0,"glyph":"person","amount":"1,000","cap":"1,000","rate":"","trend":"none","note":"Housed out","warn":true}]},
};
