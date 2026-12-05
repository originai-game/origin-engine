import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatNumber, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import "./idle.en.strings.ts";

export interface IdlePrestigeProps {
  /** Classes after the panel's own (a placement, a width): a pane as tall as its contents by default. */
  class?: string;
  /** The panel's heading; empty takes the group's (Prestige). */
  title: string;
  /** The prestige currency's name (Souls), in Souls held and the reset's question. */
  currency: string;
  /** The prestige currency's icon, on the emblem and the Prestige button. */
  icon: string;
  /** How much of it the player holds now, as the game formats it. */
  held: string;
  /** How much a reset now would give, as the game formats it. */
  gain: string;
  /** What changes, keyed rows of { id, icon, label, now, after }: now the value before the reset and after the value it would be after, both as the game words them. Empty or omitted hides the list. */
  rows?: ReadonlyArray<{ id: string; icon: string; label: string; now: string; after: string }>;
  /** What a reset needs, as the game words it (Reach 1M gold); empty hides it with its bar. */
  requirement: string;
  /** Toward the requirement, a 0..1 fraction (clamped), for its bar; negative hides the bar. Default -1. */
  progress?: number;
  /** That progress in words (640K / 1M); empty shows the percent. */
  progressText: string;
  /** The requirement is met: Prestige is enabled and the requirement reads Ready (else Not yet); default false. */
  met?: boolean;
  /** The game is asking the player to confirm (set after request): Reset and Cancel stand in for Prestige; default false. */
  confirming?: boolean;
  /** Fires while confirming when the player presses Cancel, or Back (Escape, pad B) with focus in the question; no key. */
  onCancel?: (e: UiEvent, key?: string) => void;
  /** Fires while confirming when the player presses Reset: the game resets; no key. */
  onConfirm?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Prestige (enabled while met): the game sets confirming; no key. */
  onRequest?: (e: UiEvent, key?: string) => void;
}

/**
 * Offers the player an idle game's prestige reset: the currency held, what a
 * reset now would give, the bonuses it changes and what it needs, then a
 * confirm step. The prestige screen of an idle game, dramatic: a purple burst behind a
 * huge glowing emblem of the currency, what the player holds beside what a
 * reset would give (big, in the epic purple, rolling up), each changed
 * bonus as a card reading now → after, the requirement with a thick bar
 * and Ready or Not yet, and the one big Prestige plate. Prestige reports
 * request; the game then sets confirming and the screen asks inline,
 * shaking in a warning frame: Cancel (cancel, or Escape and pad B) first so
 * no key resets by accident, then Reset (confirm, a danger plate). The game
 * decides whether a reset is allowed and what it gives.
 *
 * Also known as: rebirth, ascension, soft reset, transcend, reincarnation, reset bonus.
 */
export function IdlePrestige(props: IdlePrestigeProps) {
  const share = () => Math.min(Math.max(props.progress ?? 0, 0), 1);
  return (
    <View class={`@container/prestige-body group/frame @Layout.pane relative flex-col items-center w-full h-auto max-h-full gap-4 overflow-hidden ${packClass("Panel", "frame")} ${packClass("IdlePrestige", "frame")} ${props.class ?? ""}`} label={props.title !== "" ? props.title : t("idle.prestige.name")} data-met={props.met === true}>
      <View class={`absolute inset-x-0 top-0 h-3/5 pointer-events-none ${packClass("IdlePrestige", "burst")}`} />
      <Text class={`relative max-w-full text-center ${packClass("IdlePrestige", "title")}`} role="heading" level={2}>
        {props.title !== "" ? props.title : t("idle.prestige.name")}
      </Text>
      <Scroll class="relative @Layout.viewport w-full mask-scroll-y" contentClass="@Layout.content w-full">
        <View class="flex-col items-center w-full gap-4">
          {/* Emblem flanked by held and gain */}
          <View class="flex-row @max-reflow/prestige-body:flex-col items-center justify-center w-full gap-6 @max-reflow/prestige-body:gap-2">
            <View class="flex-col items-center @Layout.fill gap-0 @max-reflow/prestige-body:order-2">
              <Text class={`max-w-full text-center ${packClass("IdlePrestige", "caption")}`}>{t("idle.prestige.held", { currency: props.currency })}</Text>
              <Text class={`max-w-full text-center whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdlePrestige", "held")}`}>{props.held}</Text>
            </View>
            <View class="relative size-4xl @max-reflow/prestige-body:size-3xl @Layout.content">
              <View class={`absolute -inset-md rounded-full pointer-events-none ${packClass("IdlePrestige", "halo")}`} />
              <View class={`relative size-full flex-row items-center justify-center ${packClass("IdlePrestige", "emblem")}`}>
                <Icon class={`size-art @max-reflow/prestige-body:size-xl ${packClass("IdlePrestige", "icon")}`} name={props.icon} />
              </View>
            </View>
            <View class="flex-col items-center @Layout.fill gap-0 @max-reflow/prestige-body:order-3">
              <Text class={`max-w-full text-center ${packClass("IdlePrestige", "caption")}`}>{t("idle.prestige.gain")}</Text>
              <Text class={`max-w-full text-center whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdlePrestige", "gain")} ${packClass("Count", "roll")}`} cue="pop" cueKey={props.gain}>{props.gain}</Text>
            </View>
          </View>
          <Show when={(props.rows ?? []).length}>
            <View class={`@Layout.grid grid-cols-2 @max-reflow/prestige-body:grid-cols-1 gap-2 w-full ${packClass("List", "cascade")}`} role="list" label={t("idle.prestige.bonus")}>
              <For each={props.rows}>
                {(r) => (
                  <View class={`flex-row items-center gap-3 px-3 py-2 ${packClass("IdlePrestige", "row")} ${packClass("List", "item")}`} role="listitem" label={t("idle.prestige.rowName", { label: r().label, now: r().now, after: r().after })}>
                    <Icon class={`size-icon-xl @Layout.content ${packClass("IdlePrestige", "row-icon")}`} name={r().icon} />
                    <View class="flex-col @Layout.fill gap-0">
                      <Text class={`max-w-full ${packClass("IdlePrestige", "row-label")}`}>{r().label}</Text>
                      <View class="flex-row items-center gap-1.5">
                        <Text class={`whitespace-nowrap ${packClass("IdlePrestige", "row-now")}`}>{r().now}</Text>
                        <Icon class={`size-icon-sm rtl:-scale-x-100 rtl:scale-y-100 ${packClass("IdlePrestige", "row-arrow")}`} name="play" />
                        <Text class={`whitespace-nowrap ${packClass("IdlePrestige", "row-after")}`}>{r().after}</Text>
                      </View>
                    </View>
                  </View>
                )}
              </For>
            </View>
          </Show>
          <Show when={props.requirement !== ""}>
            <View class={`flex-col gap-2 w-full p-3 ${packClass("Well", "frame")}`}>
              <View class="flex-row items-center w-full gap-2">
                <Text class={`@Layout.fill text-start ${packClass("IdlePrestige", "requirement")}`}>{props.requirement}</Text>
                <View class={`flex-row items-center gap-1 @Layout.content ${packClass("IdlePrestige", "status")}`}>
                  <Icon class="size-icon-sm" name={props.met ? "check" : "lock"} />
                  <Text class="whitespace-nowrap">{props.met ? t("idle.prestige.met") : t("idle.prestige.notMet")}</Text>
                </View>
              </View>
              <Show when={(props.progress ?? -1) >= 0}>
                <View class="flex-row items-center w-full gap-2">
                  <View class={`relative @Layout.fill h-meter-thick overflow-hidden ${packClass("IdlePrestige", "track")}`} role="progressbar" label={t("idle.prestige.progress")} valueMin={0} valueMax={100} valueNow={share() * 100}>
                    <View class={`absolute inset-y-0 start-0 ${packClass("IdlePrestige", "fill")}`} style={{ width: `${share() * 100}%` }} />
                  </View>
                  <Text class={`max-w-1/2 whitespace-nowrap text-ellipsis overflow-hidden ${packClass("IdlePrestige", "progress")}`}>
                    {props.progressText !== "" ? props.progressText : `${formatNumber(share() * 100, { decimals: 0 })}%`}
                  </Text>
                </View>
              </Show>
            </View>
          </Show>
        </View>
      </Scroll>
      <Show when={props.confirming} fallback={
        <Button variant="primary" class="relative w-full max-w-pane-sm min-h-control-lg flex-row items-center justify-center gap-2 @Layout.content" disabled={!props.met} onPress={(e) => props.onRequest?.(e)}>
          <Icon class="size-icon-xl" name={props.icon} />
          <Text class={packClass("IdlePrestige", "action")}>{t("idle.prestige.request")}</Text>
        </Button>
      }>
        <View class={`relative flex-col items-center w-full gap-3 p-4 @Layout.content ${packClass("IdlePrestige", "confirm")}`} role="alertdialog" label={t("idle.prestige.ask", { gain: props.gain, currency: props.currency })} onAction={{ back: (e) => props.onCancel?.(e) }} cue="shake" sound="open">
          <Text class={`max-w-full text-center ${packClass("IdlePrestige", "confirm-text")}`}>{t("idle.prestige.ask", { gain: props.gain, currency: props.currency })}</Text>
          <Toolbar class="flex-row flex-wrap items-stretch justify-center w-full gap-3" label={t("idle.prestige.name")}>
            <Button variant="neutral" class="@Layout.fill min-w-action min-h-control-lg" onPress={(e) => props.onCancel?.(e)}>
              <Text class={packClass("IdlePrestige", "action")}>{t("idle.prestige.cancel")}</Text>
            </Button>
            <Button variant="danger" class="@Layout.fill min-w-action min-h-control-lg flex-row items-center justify-center gap-2" onPress={(e) => props.onConfirm?.(e)}>
              <Icon class="size-icon-lg" name="swap" />
              <Text class={packClass("IdlePrestige", "action")}>{t("idle.prestige.confirm")}</Text>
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
