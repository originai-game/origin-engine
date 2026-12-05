import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Icon, Image, packClass, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import { HudDivider, HudLabel, HudPlate } from "./hud-plate";
import "./strategy.en.strings.ts";

export interface ProductionQueueProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** What produces, as the game words it (Barracks queue); empty takes the kit's (Production). */
  title: string;
  /** The queue in the game's order, first in production, keyed rows of { id, name, picture, icon, count, progress, timeText, state, reason }: name for a reader; picture a texture (og.load.texture), 0 draws icon from the atlas; count a stack of the same order (×2, shown above 1); progress the 0..1 fraction done, clamped, a dark sweep over the art for what is still to run on every order not waiting (normally the first, drawn larger); timeText its time left as the game words it (0:08), over the same tile, empty none; state building, waiting, paused or blocked (paused and blocked are also words after the tiles, blocked shades the tile; any other word draws as building); reason why it is blocked (Need 3 supply), after the words and read with the tile, empty none. Empty shows Nothing in production. */
  items?: ReadonlyArray<{ id: string; name: string; picture: Texture | 0; icon: string; count: number; progress: number; timeText: string; state: string; reason: string }>;
  /** The count of orders queued, as the game counts them (stacks included), shown over limit on a tag. */
  queued: number;
  /** The most the queue holds, a count: its free places (limit less queued, at most 12) are drawn as empty tiles after the orders; 0 hides the count and the free places. */
  limit: number;
  /** The game says no more can be queued: the Queue full word on the count's tag (on its own tag when limit is 0) and data-full on the frame. */
  full: boolean;
  /** Fires with the event and the order's id when its tile is pressed, to cancel it. */
  onCancel?: (e: UiEvent, id: string) => void;
}

/**
 * What a building is producing for the player: the order in progress with
 * its time left, the orders waiting, free places and why production is
 * paused or blocked, from `items`. One row: what produces in small capitals, the
 * order in production as a larger tile with a dark sweep for what is still
 * to run and its time left, the orders waiting as smaller tiles (a stack's
 * count on a tag), the free places as empty tiles, the count over the
 * limit, and Paused, Blocked with the reason, or Queue full as words.
 * Reports cancel (a tile's id); the game owns costs, times, refunds and
 * the limit.
 *
 * Also known as: production queue, build queue, training queue, unit queue, research queue, recruitment queue.
 */
export function ProductionQueue(props: ProductionQueueProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-strategy-queue @container/strategy-queue flex-col items-start max-w-full @Layout.text ${packClass("ProductionQueue", "frame")} ${props.class ?? ""}`} label={props.title !== "" ? props.title : t("strategy.queue.title")} data-compact={dock?.().compact} data-full={props.full}>
      <HudPlate variant="ribbon" accent={props.full ? "start" : "none"} tone="gold" class="flex-wrap gap-x-2.5 gap-y-1.5 group-data-compact/dock-strategy-queue:gap-x-1.5">
      <HudLabel class={`@Layout.text truncate overflow-hidden ${packClass("ProductionQueue", "label")}`}>
        {props.title !== "" ? props.title : t("strategy.queue.title")}
      </HudLabel>
      <HudDivider class=" group-data-compact/dock-strategy-queue:hidden" />
      <View class={`flex-row items-center gap-x-1.5 @Layout.text overflow-hidden group-data-compact/dock-strategy-queue:gap-x-1`} role="group" label={t("strategy.queue.items")}>
        <For each={props.items ?? []} key={(q) => q.id}>
          {(q, i) => (
          <Button
            class={`flex-row items-center justify-center gap-1 size-xl group-data-compact/dock-strategy-queue:size-lg p-0.5 ${packClass("ProductionQueue", "item")} data-first:size-xxl group-data-compact/dock-strategy-queue:data-first:size-xxl`}
            variant="neutral"
            label={t("strategy.queue.cancel", { name: q().name })}
            description={q().reason !== "" ? q().reason : q().timeText}
            data-first={i() === 0}
            data-state-blocked={q().state === "blocked"}
            onPress={(e) => props.onCancel?.(e, q().id)}
          >
            <View class={`relative size-full overflow-hidden ${packClass("ProductionQueue", "tile")}`}>
              <Show when={q().picture} fallback={
                  <View class={`absolute inset-0 flex-row items-center justify-center ${packClass("ProductionQueue", "ground")}`}>
                    <Icon class={`size-3/5`} name={q().icon} />
                  </View>
              }>
                <Image class="absolute inset-0 size-full object-cover" src={q().picture} />
              </Show>
              <Show when={q().state === "blocked"}>
                <View class={`absolute inset-0 ${packClass("ProductionQueue", "shade")}`} />
              </Show>
              <Show when={q().state !== "waiting"}>
                <View
                  class={`absolute inset-0 ${packClass("ProductionQueue", "progress")}`}
                  wipe={1 - Math.min(1, Math.max(0, q().progress))}
                  wipeStart={Math.min(1, Math.max(0, q().progress)) * 2 * Math.PI}
                />
              </Show>
              <Show when={q().state !== "waiting" && q().timeText !== ""}>
                <View class="absolute inset-0 flex-row items-center justify-center px-0.5">
                  <Text class={`px-1 py-0.5 ${packClass("ProductionQueue", "time")} whitespace-nowrap`}>
                    {q().timeText}
                  </Text>
                </View>
              </Show>
              <Show when={q().count > 1}>
                <Text class={`absolute end-0 top-0 ${packClass("ProductionQueue", "count")} whitespace-nowrap ${packClass("Chip", "frame", "tight")}`}>
                  {t("strategy.queue.stack", { count: q().count })}
                </Text>
              </Show>
            </View>
          </Button>
          )}
        </For>
        <Show when={props.limit > props.queued}>
          <For each={Array.from({ length: Math.min(12, props.limit - props.queued) }, (_, i) => i)} key={(i) => i}>
            {() => (
              <View class={`size-xl group-data-compact/dock-strategy-queue:size-lg p-0 ${packClass("Well", "frame")}`} />
            )}
          </For>
        </Show>
      </View>
      <Show when={props.limit > 0} fallback={
          <Show when={props.full}>
            <Badge tone="gold" variant="soft" label={t("strategy.queue.capacityName", { count: props.queued, limit: props.limit })}>
              {t("strategy.queue.full")}
            </Badge>
          </Show>
      }>
        <Badge tone={props.full ? "gold" : "neutral"} variant="soft" class={`${packClass("ProductionQueue", "capacity")}`} label={t("strategy.queue.capacityName", { count: props.queued, limit: props.limit })}>
          {props.full ? t("strategy.queue.fullCount", { count: props.queued, limit: props.limit }) : t("strategy.queue.capacity", { count: props.queued, limit: props.limit })}
        </Badge>
      </Show>
      <For each={props.items ?? []} key={(q) => q.id}>
        {(q) => (
        <Show when={q().state === "paused" || q().state === "blocked"}>
          <Badge tone={q().state === "paused" ? "gold" : "danger"} variant="soft">
            {q().state === "paused" ? t("strategy.queue.paused") : t("strategy.queue.blocked")}
          </Badge>
          <Show when={q().reason !== ""}>
            <Text class={`@Layout.text ${packClass("ProductionQueue", "blocked")} truncate whitespace-nowrap overflow-hidden`}>
              {q().reason}
            </Text>
          </Show>
        </Show>
        )}
      </For>
      <Show when={!(props.items ?? []).length}>
        <Text class={`@Layout.text ${packClass("ProductionQueue", "empty")} truncate whitespace-nowrap overflow-hidden`} role="status">
          {t("strategy.queue.empty")}
        </Text>
      </Show>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<ProductionQueueProps>> = {
  default: {"title":"Barracks queue","queued":3,"limit":5,"full":false,"items":[{"id":"o1","name":"Man-at-Arms","picture":0,"icon":"sword","count":1,"progress":0.64,"timeText":"0:08","state":"building","reason":""},{"id":"o2","name":"Archer","picture":0,"icon":"bolt","count":1,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o3","name":"Archer","picture":0,"icon":"bolt","count":1,"progress":0,"timeText":"","state":"waiting","reason":""}]},
  blocked: {"title":"","queued":4,"limit":5,"full":false,"items":[{"id":"o1","name":"Ballista","picture":0,"icon":"bomb","count":1,"progress":0,"timeText":"","state":"blocked","reason":"Need 3 supply"},{"id":"o2","name":"Archer","picture":0,"icon":"bolt","count":2,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o3","name":"Spearman","picture":0,"icon":"sword","count":1,"progress":0,"timeText":"","state":"waiting","reason":""}]},
  empty: {"title":"","queued":0,"limit":5,"full":false,"items":[]},
  full: {"title":"","queued":5,"limit":5,"full":true,"items":[{"id":"o1","name":"Knight","picture":0,"icon":"shield","count":1,"progress":0.18,"timeText":"0:33","state":"building","reason":""},{"id":"o2","name":"Knight","picture":0,"icon":"shield","count":2,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o3","name":"Healer","picture":0,"icon":"potion","count":2,"progress":0,"timeText":"","state":"waiting","reason":""}]},
  paused: {"title":"Barracks","queued":2,"limit":5,"full":false,"items":[{"id":"o1","name":"Pikeman","picture":0,"icon":"sword","count":1,"progress":0.4,"timeText":"0:11","state":"paused","reason":""},{"id":"o2","name":"Pikeman","picture":0,"icon":"sword","count":1,"progress":0,"timeText":"","state":"waiting","reason":""}]},
  overflow: {"title":"Royal Academy of Siegecraft and Applied Alchemy","queued":12,"limit":12,"full":true,"items":[{"id":"o1","name":"Trebuchet of the Burning Dawn, Masterwork Edition","picture":0,"icon":"bomb","count":1,"progress":0.91,"timeText":"10:00:00","state":"blocked","reason":"Requires the Engineers Guild and a free building plot near the wall"},{"id":"o2","name":"Ram","picture":0,"icon":"bomb","count":3,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o3","name":"Siege Tower","picture":0,"icon":"home","count":1,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o4","name":"Alchemist","picture":0,"icon":"potion","count":2,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o5","name":"Mortar","picture":0,"icon":"fire","count":1,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o6","name":"Sapper","picture":0,"icon":"gear","count":2,"progress":0,"timeText":"","state":"waiting","reason":""},{"id":"o7","name":"Bombard","picture":0,"icon":"bomb","count":2,"progress":0,"timeText":"","state":"waiting","reason":""}]},
};
