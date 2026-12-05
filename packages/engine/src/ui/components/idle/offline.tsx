import {For, Icon, Show, Text, packClass, type UiEvent, View, formatDuration, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { EmptyState } from "../base/empty-state";
import "./idle.en.strings.ts";

export interface IdleOfflineProps {
  /** Classes after the popup's own (a placement, a width): a pane at most the medium pane width by default. */
  class?: string;
  /** The heading; empty takes the group's (Welcome back). */
  title: string;
  /** How long the player was away, as the game words it (it wins; empty shows seconds as a duration: 1h 2m). */
  away: string;
  /** How long the player was away, in seconds, shown as a duration (1h 2m) when away is empty. */
  seconds: number;
  /** What was gathered while away, keyed rows of { id, icon, name, amount }: amount as the game formats it (+12.4K). The first is the headline reward. Empty or omitted says Nothing was gathered while you were away. */
  earned?: ReadonlyArray<{ id: string; icon: string; name: string; amount: string }>;
  /** The game offers to double the haul (an ad, a gem); false or omitted (the default) hides Double. */
  canDouble?: boolean;
  /** What doubling costs or asks, as the game words it (Watch an ad); empty is none. */
  doubleText: string;
  /** Fires when the player presses Collect, to take the haul; no key. */
  onCollect?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Double (shown while canDouble), to double the haul; no key. */
  onDouble?: (e: UiEvent, key?: string) => void;
}

/**
 * Welcomes the player back to an idle game: how long they were away and what
 * was gathered meanwhile, to collect or, when the game offers it, double.
 * The welcome-back reward popup of an idle game: a gold-lit burst behind
 * the heading, how long the player was away, the headline reward huge in
 * its own glowing medallion with its amount rolling up, the rest of the
 * haul as reward tiles entering one after another, and at the foot the
 * gold Collect plate and, when the game offers it, Double (the warning
 * plate) with what it asks. Sounds a reward on opening. Reports collect
 * and double; the game computes and applies the haul.
 *
 * Also known as: offline earnings, offline progress, welcome back, away rewards, idle rewards, offline income.
 */
export function IdleOffline(props: IdleOfflineProps) {
  const away = () => props.away !== "" ? props.away : formatDuration(props.seconds);
  const lead = () => (props.earned ?? [])[0];
  const rest = () => (props.earned ?? []).slice(1);
  return (
    <View class={`@container/offline-body @Layout.pane relative flex-col items-center w-full max-w-pane-md max-h-full gap-4 overflow-hidden ${packClass("Panel", "frame")} ${packClass("IdleOffline", "frame")} ${props.class ?? ""}`} role="dialog" label={props.title !== "" ? props.title : t("idle.offline.name")} sound="reward">
      <View class={`absolute inset-x-0 top-0 h-1/2 pointer-events-none ${packClass("IdleOffline", "burst")}`} />
      <View class="relative flex-col items-center gap-1 w-full @Layout.content">
        <Text class={`max-w-full text-center ${packClass("IdleOffline", "title")}`} role="heading" level={2}>
          {props.title !== "" ? props.title : t("idle.offline.name")}
        </Text>
        <View class={`flex-row items-center gap-1.5 ${packClass("IdleOffline", "away-chip")}`} role="status" label={t("idle.offline.away", { time: away() })}>
          <Icon class="size-icon-lg" name="clock" />
          <Text class="whitespace-nowrap">{t("idle.offline.away", { time: away() })}</Text>
        </View>
      </View>
      <Show when={lead()} fallback={<EmptyState icon="clock" title={t("idle.offline.empty")} />}>
        {(e) => (
          <View class="relative flex-col items-center gap-1 @Layout.content" label={t("idle.offline.row", { name: e().name, amount: e().amount })}>
            <View class={`relative size-4xl flex-row items-center justify-center ${packClass("IdleOffline", "medallion")}`} cue="pop" cueKey={e().id}>
              <Icon class={`size-art ${packClass("IdleOffline", "medallion-icon")}`} name={e().icon} />
            </View>
            <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleOffline", "lead-amount")} ${packClass("Count", "roll")}`}>{e().amount}</Text>
            <Text class={`max-w-full ${packClass("IdleOffline", "name")}`}>{e().name}</Text>
          </View>
        )}
      </Show>
      <Show when={rest().length}>
        <View class={`relative flex-row flex-wrap items-stretch justify-center w-full gap-3 @Layout.content ${packClass("List", "cascade")}`} role="list" label={t("idle.offline.earned")}>
          <For each={rest()}>
            {(e) => (
              <View class={`flex-col items-center gap-1 w-art ${packClass("List", "item")}`} role="listitem" label={t("idle.offline.row", { name: e().name, amount: e().amount })}>
                <View class={`size-xl flex-row items-center justify-center ${packClass("Tile", "frame")} ${packClass("IdleOffline", "tile")}`}>
                  <Icon class={`size-icon-xxl ${packClass("IdleOffline", "icon")}`} name={e().icon} />
                </View>
                <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleOffline", "amount")} ${packClass("Count", "roll")}`}>{e().amount}</Text>
                <Text class={`max-w-full whitespace-nowrap overflow-hidden text-ellipsis ${packClass("IdleOffline", "name")}`}>{e().name}</Text>
              </View>
            )}
          </For>
        </View>
      </Show>
      <Toolbar class="relative @Layout.content flex-row flex-wrap items-stretch justify-center w-full gap-3" label={t("idle.offline.name")}>
        <Show when={props.canDouble}>
          <Button variant="warning" class="@Layout.fill min-w-action min-h-control-lg flex-row items-center justify-center gap-2" onPress={(e) => props.onDouble?.(e)}>
            <Icon class="size-icon-lg" name="play" />
            <View class="items-center max-w-full gap-0">
              <Text class={packClass("IdleOffline", "action")}>{t("idle.offline.double")}</Text>
              <Show when={props.doubleText !== ""}>
                <Text class={`whitespace-nowrap text-ellipsis max-w-full overflow-hidden ${packClass("IdleOffline", "double")}`}>{props.doubleText}</Text>
              </Show>
            </View>
          </Button>
        </Show>
        <Button variant="primary" class="@Layout.fill min-w-action min-h-control-lg flex-row items-center justify-center gap-2" onPress={(e) => props.onCollect?.(e)}>
          <Icon class="size-icon-lg" name="check" />
          <Text class={packClass("IdleOffline", "action")}>{t("idle.offline.collect")}</Text>
        </Button>
      </Toolbar>
    </View>
  );
}

export const fixtures: Record<string, Partial<IdleOfflineProps>> = {
  default: {"title":"","away":"","seconds":13530,"earned":[{"id":"gold","icon":"coin","name":"Gold","amount":"+1.24M"},{"id":"wood","icon":"tree","name":"Wood","amount":"+5,000"},{"id":"gems","icon":"gem","name":"Gems","amount":"+3"},{"id":"mana","icon":"drop","name":"Mana","amount":"+250"}],"canDouble":true,"doubleText":"Watch an ad"},
  single: {"title":"","away":"8h (capped)","seconds":0,"earned":[{"id":"gold","icon":"coin","name":"Gold","amount":"+880K"}],"canDouble":false,"doubleText":""},
  empty: {"title":"","away":"","seconds":42,"earned":[],"canDouble":false,"doubleText":""},
};
