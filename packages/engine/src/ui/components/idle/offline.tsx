import {For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, formatDuration, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import "./idle.en.strings.ts";

export interface IdleOfflineProps {
  class?: string;
  /** The panel's heading; empty takes the group's (Welcome back). */
  title: string;
  /** How long the player was away, as the game words it (it wins; empty shows seconds as a duration: 1h 2m). */
  away: string;
  /** How long the player was away, in seconds, when away is empty. */
  seconds: number;
  /** What was gathered while away, keyed rows of { id, icon, name, amount }: amount as the game formats it (+12.4K). */
  earned?: ReadonlyArray<{ id: string; icon: string; name: string; amount: string }>;
  /** The game offers to double the haul (an ad, a gem); false hides Double. */
  canDouble?: boolean;
  /** What doubling costs or asks, as the game words it (Watch an ad); empty is none. */
  doubleText: string;
  /** The collect event, with the row's key where it comes from a row. */
  onCollect?: (e: UiEvent, key?: string) => void;
  /** The double event, with the row's key where it comes from a row. */
  onDouble?: (e: UiEvent, key?: string) => void;
}

/**
 * The welcome-back panel of an idle game: how long the player was away,
 * large (the game's words, or its seconds as a duration), then what was
 * gathered as sockets glowing gold from their foot, each with its art, the
 * amount and its name. Collect reports collect; Double, the game's gold
 * offer and shown only when it sets canDouble, reports double with what it
 * asks under its word. The game computes the haul and applies it. Many
 * currencies wrap and the haul scrolls.
 */
export function IdleOffline(props: IdleOfflineProps) {
  return (
    <View class={`@container/offline-body @Layout.pane w-full max-w-pane-sm max-h-full gap-3 ${packClass("IdleOffline", "frame")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title !== '' ? props.title : t("idle.offline.name")}>
      <View class={`absolute left-lg right-3/10 top-0 h-line ${packClass("IdleOffline", "sheen")} pointer-events-none`} />
      <View class={`min-h-header ${packClass("IdleOffline", "header")} w-full items-start py-1 px-4 gap-0`}>
        <Text class={`whitespace-nowrap text-ellipsis ${packClass("IdleOffline", "kicker")} overflow-hidden`}>
          {t("idle.offline.kicker")}
        </Text>
        <Text class={`${packClass("IdleOffline", "title")} text-start`}>
          {props.title !== '' ? props.title : t("idle.offline.name")}
        </Text>
      </View>
      <View class={`flex-row flex-wrap items-baseline gap-1`} role="status" label={t("idle.offline.away", { time: props.away !== '' ? props.away : formatDuration(props.seconds) })}>
        <Text class={`${packClass("IdleOffline", "away")}`}>
          {props.away !== '' ? props.away : formatDuration(props.seconds)}
        </Text>
        <Text class={`${packClass("IdleOffline", "away-label")}`}>
          {t("idle.offline.awayLabel")}
        </Text>
      </View>
      <Show when={(props.earned ?? []).length} fallback={
          <EmptyState icon="clock" title={t("idle.offline.empty")} />
      }>
        <Scroll class="mask-scroll-y" contentClass="gap-0">
          <View class={`flex-row flex-wrap items-center w-full p-0 gap-2 ${packClass("List", "cascade")}`} label={t("idle.offline.earned")}>
            <For each={props.earned}>
              {(e) => (
              <View class={`w-full @Layout.fill items-center min-w-xxl max-w-4xl p-2 gap-1 @max-reflow/offline-body:min-w-xl ${packClass("Plate", "frame", "tight")} ${packClass("List", "item")}`} label={t("idle.offline.row", { name: e().name, amount: e().amount })}>
                <View class={`justify-center items-center size-icon-xxl ${packClass("Tile", "frame")}`}>
                  <Icon class={`size-icon-lg ${packClass("IdleOffline", "icon")}`} name={e().icon} />
                </View>
                <Text class={`max-w-full whitespace-nowrap text-ellipsis ${packClass("IdleOffline", "amount")} overflow-hidden`}>
                  {e().amount}
                </Text>
                <Text class={`${packClass("IdleOffline", "name")} max-w-full whitespace-nowrap text-ellipsis overflow-hidden`}>
                  {e().name}
                </Text>
              </View>
              )}
            </For>
          </View>
        </Scroll>
      </Show>
      <Toolbar class="@Layout.content flex-row flex-wrap items-center w-full justify-end gap-2" label={t("idle.offline.name")}>
        <Show when={props.canDouble}>
          <Button variant="warning" class={`min-w-action max-w-full gap-1 @max-reflow/offline-body:@Layout.action pointer-coarse:@Layout.action`} onPress={(e) => props.onDouble?.(e)}>
            <View class="items-center max-w-full gap-0">
              <Text>{t("idle.offline.double")}</Text>
              <Show when={props.doubleText !== ''}>
                <Text class={`whitespace-nowrap text-ellipsis max-w-full ${packClass("IdleOffline", "double")} overflow-hidden`}>
                  {props.doubleText}
                </Text>
              </Show>
            </View>
          </Button>
        </Show>
        <Button variant="primary" class={`min-w-action max-w-full gap-1 @max-reflow/offline-body:@Layout.action pointer-coarse:@Layout.action`} onPress={(e) => props.onCollect?.(e)}>
          <Text>{t("idle.offline.collect")}</Text>
        </Button>
      </Toolbar>
    </View>
  );
}

export const fixtures: Record<string, Partial<IdleOfflineProps>> = {
  default: {"title":"","away":"","seconds":13530,"earned":[{"id":"gold","icon":"coin","name":"Gold","amount":"+1.24M"},{"id":"wood","icon":"tree","name":"Wood","amount":"+5,000"},{"id":"gems","icon":"gem","name":"Gems","amount":"+3"}],"canDouble":true,"doubleText":"Watch an ad"},
  disabled: {"title":"","away":"8h (capped)","seconds":0,"earned":[{"id":"gold","icon":"coin","name":"Gold","amount":"+880K"}],"canDouble":false,"doubleText":""},
  empty: {"title":"","away":"","seconds":42,"earned":[],"canDouble":false,"doubleText":""},
  overflow: {"title":"While You Slumbered, the Clockwork Empire Kept Turning","away":"3 days, 14 hours, 52 minutes and 9 seconds (capped at 72 hours)","seconds":0,"earned":[{"id":"gold","icon":"coin","name":"Gold Sovereigns of the Eastern Treasury","amount":"+123.45 quattuordecillion"},{"id":"wood","icon":"tree","name":"Wood","amount":"+5,000"},{"id":"gems","icon":"gem","name":"Gems","amount":"+99,999"},{"id":"stone","icon":"shield","name":"Stone","amount":"+48K"},{"id":"mana","icon":"drop","name":"Mana","amount":"+250"},{"id":"souls","icon":"skull","name":"Souls","amount":"+7"},{"id":"stars","icon":"star","name":"Stardust","amount":"+1.5B"}],"canDouble":true,"doubleText":"Spend 50 gems to double everything gathered"},
};
