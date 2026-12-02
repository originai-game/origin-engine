import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t} from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Progress } from "../../controls/progress";
import { Toolbar } from "../../controls/toolbar";
import "./idle.en.strings.ts";

export interface IdlePrestigeProps {
  class?: string;
  /** The panel's heading; empty takes the group's (Prestige). */
  title: string;
  /** The prestige currency's name (Souls). */
  currency: string;
  /** The prestige currency's icon. */
  icon: string;
  /** How much of it the player holds now, as the game formats it. */
  held: string;
  /** How much a reset now would give, as the game formats it. */
  gain: string;
  /** What changes, keyed rows of { id, icon, label, now, after }: now the value before the reset and after the value it would be after, both as the game words them. */
  rows?: ReadonlyArray<{ id: string; icon: string; label: string; now: string; after: string }>;
  /** What a reset needs, as the game words it (Reach 1M gold); empty hides it. */
  requirement: string;
  /** Toward the requirement, 0 to 1, for its bar; negative hides the bar. Default -1. */
  progress?: number;
  /** That progress in words (640K / 1M); empty shows the percent. */
  progressText: string;
  /** The requirement is met: Prestige is enabled and the requirement reads Ready (else Not yet). */
  met?: boolean;
  /** The game is asking the player to confirm (set after request): Reset and Cancel stand in for Prestige. */
  confirming?: boolean;
  /** The cancel event, with the row's key where it comes from a row. */
  onCancel?: (e: UiEvent, key?: string) => void;
  /** The confirm event, with the row's key where it comes from a row. */
  onConfirm?: (e: UiEvent, key?: string) => void;
  /** The request event, with the row's key where it comes from a row. */
  onRequest?: (e: UiEvent, key?: string) => void;
}

/**
 * The prestige panel of an idle game: the currency in a socket glowing in
 * the epic purple, what the player holds and, in that purple, what a reset
 * would give; each changed bonus now and after the reset; and the
 * requirement with its leaning bar, green once met, and Ready or Not yet in
 * words. Prestige reports request; the game then sets confirming and the
 * panel asks inline, Reset (confirm) and Cancel (cancel, or Escape and pad
 * B while asking). Cancel comes first so no key resets by accident. The
 * game decides whether a reset is allowed and what it gives.
 */
export function IdlePrestige(props: IdlePrestigeProps) {
  return (
    <View class={`@container/prestige-body @Layout.pane w-full h-auto max-h-full gap-3 ${packClass("IdlePrestige", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title !== '' ? props.title : t("idle.prestige.name")}>
      <View class={`absolute left-lg right-3/10 top-0 h-line ${packClass("IdlePrestige", "sheen")} pointer-events-none`} />
      <View class={`min-h-header ${packClass("IdlePrestige", "header")} w-full items-start py-1 px-4 gap-0`}>
        <Text class={`whitespace-nowrap text-ellipsis ${packClass("IdlePrestige", "kicker")} overflow-hidden`}>
          {t("idle.prestige.kicker")}
        </Text>
        <Text class={`${packClass("IdlePrestige", "title")} max-w-full`}>
          {props.title !== '' ? props.title : t("idle.prestige.name")}
        </Text>
      </View>
      <Scroll class="mask-scroll-y" contentClass="gap-0">
        <View class="w-full gap-3">
          <View class="flex-row items-center w-full gap-3">
            <View class={`justify-center items-center size-xl ${packClass("IdlePrestige", "emblem")} ${packClass("Tile", "frame")}`}>
              <Icon class={`size-7/10 ${packClass("IdlePrestige", "icon")}`} name={props.icon} />
            </View>
            <View class="@Layout.fill gap-0">
              <Text class={`${packClass("IdlePrestige", "caption")} max-w-full`}>
                {t("idle.prestige.held", { currency: props.currency })}
              </Text>
              <Text class={`${packClass("IdlePrestige", "held")} max-w-full`}>
                {props.held}
              </Text>
            </View>
            <View class="items-end max-w-1/2 gap-0 ">
              <Text class={`${packClass("IdlePrestige", "caption")} max-w-full`}>
                {t("idle.prestige.gain")}
              </Text>
              <Text class={`${packClass("IdlePrestige", "gain")} text-end max-w-full`}>
                {props.gain}
              </Text>
            </View>
          </View>
          <Show when={(props.rows ?? []).length}>
            <View class={`w-full p-0 gap-1 ${packClass("List", "cascade")}`} label={t("idle.prestige.bonus")}>
              <For each={props.rows}>
                {(r) => (
                <View class={`flex-row items-center ${packClass("IdlePrestige", "row")} w-full min-h-control-sm py-1 px-sm gap-1.5 @max-reflow/prestige-body:flex-wrap ${packClass("Row", "frame")} ${packClass("List", "item")}`} label={t("idle.prestige.rowName", { label: r().label, now: r().now, after: r().after })}>
                  <Icon class="size-icon-lg" name={r().icon} />
                  <Text class={`@Layout.fill ${packClass("IdlePrestige", "row-label")} text-start`}>
                    {r().label}
                  </Text>
                  <View class="flex-row items-center justify-end gap-1 @max-reflow/prestige-body:@Layout.content @max-reflow/prestige-body:@Layout.break">
                    <Text class={`whitespace-nowrap ${packClass("IdlePrestige", "row-now")}`}>
                      {r().now}
                    </Text>
                    <Icon class={`${packClass("IdlePrestige", "row-arrow")} size-icon-sm rtl:-scale-x-100 rtl:scale-y-100`} name="play" />
                    <Text class={`whitespace-nowrap ${packClass("IdlePrestige", "row-after")}`}>
                      {r().after}
                    </Text>
                  </View>
                </View>
                )}
              </For>
            </View>
          </Show>
          <Show when={props.requirement !== ''}>
            <View class={`p-2.5 gap-1.5 ${packClass("Well", "frame")}`}>
              <View class="flex-row items-center w-full gap-1.5">
                <Text class={`@Layout.fill text-start ${packClass("IdlePrestige", "requirement")}`}>{props.requirement}</Text>
                <Badge tone={props.met ? "success" : "neutral"} variant="soft" class="gap-0.5">
                  <Icon class="size-icon-xxs" name={props.met ? 'check' : 'lock'} />
                  <Text class="whitespace-nowrap">
                    {props.met ? t("idle.prestige.met") : t("idle.prestige.notMet")}
                  </Text>
                </Badge>
              </View>
              <Show when={(props.progress ?? -1) >= 0}>
                <View class="flex-row items-center w-full gap-1.5">
                  <Progress
                    size="sm"
                    class="@Layout.fill min-w-lg"
                    value={(props.progress ?? -1) > 1 ? 1 : (props.progress ?? -1)}
                    label={t("idle.prestige.progress")}
                  />
                  <Text class={`max-w-1/2 whitespace-nowrap text-ellipsis ${packClass("IdlePrestige", "progress")} overflow-hidden`}>
                    {props.progressText !== '' ? props.progressText : `${formatNumber((props.progress ?? -1) * 100, { decimals: 0 })}%`}
                  </Text>
                </View>
              </Show>
            </View>
          </Show>
        </View>
      </Scroll>
      <Show when={props.confirming} fallback={
          <View class="@Layout.content flex-row flex-wrap items-center w-full justify-end gap-2">
            <Button variant="primary" class={`min-w-action gap-1 @max-reflow/prestige-body:@Layout.action pointer-coarse:@Layout.action`} disabled={!props.met} onPress={(e) => props.onRequest?.(e)}>
              <Icon class="size-icon-sm" name={props.icon} />
              <Text>{t("idle.prestige.request")}</Text>
            </Button>
          </View>
      }>
        <View class={`${packClass("IdlePrestige", "confirm")} p-3 gap-3 ${packClass("Plate", "frame")}`} role="alertdialog" label={t("idle.prestige.ask", { gain: props.gain, currency: props.currency })} onAction={{ back: (e) => props.onCancel?.(e) }}>
          <Text class={`${packClass("IdlePrestige", "confirm-text")}`}>{t("idle.prestige.ask", { gain: props.gain, currency: props.currency })}</Text>
          <Toolbar class="@Layout.content flex-row flex-wrap items-center w-full justify-end gap-2" label={t("idle.prestige.name")}>
            <Button class={`min-w-action gap-1 @max-reflow/prestige-body:@Layout.action pointer-coarse:@Layout.action`} onPress={(e) => props.onCancel?.(e)}>
              <Text>{t("idle.prestige.cancel")}</Text>
            </Button>
            <Button variant="danger" class={`min-w-action gap-1 @max-reflow/prestige-body:@Layout.action pointer-coarse:@Layout.action`} onPress={(e) => props.onConfirm?.(e)}>
              <Text>{t("idle.prestige.confirm")}</Text>
            </Button>
          </Toolbar>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<IdlePrestigeProps>> = {
  default: {"title":"","currency":"Souls","icon":"skull","held":"12","gain":"+48","rows":[{"id":"income","icon":"coin","label":"Income bonus","now":"×1.12","after":"×1.60"},{"id":"speed","icon":"bolt","label":"Cycle speed","now":"+5%","after":"+24%"}],"requirement":"Reach 1M gold","progress":1,"progressText":"1.2M / 1M","met":true,"confirming":false},
  disabled: {"title":"","currency":"Souls","icon":"skull","held":"0","gain":"+0","rows":[{"id":"income","icon":"coin","label":"Income bonus","now":"×1.00","after":"×1.00"}],"requirement":"Reach 1M gold","progress":0.64,"progressText":"640K / 1M","met":false,"confirming":false},
  confirming: {"title":"","currency":"Souls","icon":"skull","held":"12","gain":"+48","rows":[{"id":"income","icon":"coin","label":"Income bonus","now":"×1.12","after":"×1.60"},{"id":"speed","icon":"bolt","label":"Cycle speed","now":"+5%","after":"+24%"}],"requirement":"Reach 1M gold","progress":1,"progressText":"1.2M / 1M","met":true,"confirming":true},
  empty: {"title":"","currency":"Souls","icon":"skull","held":"0","gain":"+1","rows":[],"requirement":"","progress":-1,"progressText":"","met":true,"confirming":false},
  overflow: {"title":"Ascension Beyond the Veil of the Seventh Celestial Sphere","currency":"Fragments of Forgotten Eternity","icon":"star","held":"1.234 quattuordecillion","gain":"+98.76 quindecillion","rows":[{"id":"r1","icon":"coin","label":"Multiplier applied to every single generator in every realm","now":"×1,234,567","after":"×98,765,432,100"},{"id":"r2","icon":"bolt","label":"Speed","now":"+5%","after":"+24%"},{"id":"r3","icon":"gem","label":"Gem chance","now":"1%","after":"3%"},{"id":"r4","icon":"heart","label":"Offline cap","now":"8h","after":"12h"},{"id":"r5","icon":"crown","label":"Starting gold","now":"0","after":"1M"}],"requirement":"Reach one undecillion gold in a single run without prestiging","progress":0.42,"progressText":"420 decillion / 1 undecillion","met":false,"confirming":false},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"back":"Cancel"} as const;
