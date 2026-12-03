import {For, Icon, Show, Text, type UiEvent, View, formatNumber, t, packClass} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudLabel } from "../hud/hud-plate";
import "./card.en.strings.ts";

export interface CardPilesProps {
  class?: string;
  /** The piles in the game's order, keyed rows of { id, kind, label, icon, count, enabled }: kind is draw, discard, exhaust or the game's own word (it reaches the pile as data-kind); count the game's number; enabled false when the game will not open it. */
  piles?: ReadonlyArray<{ id: string; kind: string; label: string; icon: string; count: number; enabled: boolean }>;
  /** What a screen reader calls the group; empty is Piles. */
  label: string;
  /** The open event, with the row's key where it comes from a row. */
  onOpen?: (e: UiEvent, key?: string) => void;
}

/**
 * The draw, discard and exhaust piles as buttons: a stack of card backs
 * (one when it is empty) with the pile's icon on top, the game's count on
 * a tag at its corner and a label under it. A pile at 0 carries data-empty;
 * one the game will not open is disabled. Reports open (a pile's key). The
 * piles sit in a row spread across the width they are given; a page that
 * wants the draw pile in one corner and the discard in the other mounts two.
 */
export function CardPiles(props: CardPilesProps) {
  const slot = useDockedHudSlot();
  return (
    <Toolbar class={`@container/piles-body group/piles @Layout.content max-w-full flex-row flex-wrap items-end ${packClass("CardPiles", "frame")} w-full justify-between p-0 gap-2 ${props.class ?? ""}`} label={props.label || t("card.piles.name")} data-compact={slot?.().compact}>
      <For each={props.piles}>
        {(p) => (
        <Button variant="ghost" class={`flex-row gap-1 group/pile min-w-control min-h-control h-auto items-center justify-center px-1 py-1.5`} disabled={!p().enabled} label={t("card.piles.count", { label: p().label, count: p().count })} onPress={(e) => props.onOpen?.(e, p().id)} data-kind-discard={(p().kind) === 'discard'} data-empty={p().count === 0}>
          <View class="items-center gap-0.5">
            <View class={`group/stack w-xl aspect-7/10 @max-reflow/piles-body:w-lg group-data-compact/piles:w-lg me-1 mt-1`}>
              <Show when={p().count > 1}>
                <View class={`absolute ${packClass("CardPiles", "under")} -translate-x-xs -translate-y-xs inset-0`} />
              </Show>
              <Show when={p().count > 0}>
                <View class={`absolute ${packClass("CardPiles", "under-near")} -translate-x-xxs -translate-y-xxs inset-0`} />
              </Show>
              <View class={`flex-row items-center absolute ${packClass("CardPiles", "top")} justify-center inset-0 gap-0`}>
                <Icon class={`${packClass("CardPiles", "icon")} size-14/25`} name={p().icon} />
              </View>
              <Text class={`absolute -end-xs -bottom-xxs min-w-xs text-center whitespace-nowrap ${packClass("CardPiles", "count")} py-0 px-0.5`}>
                {formatNumber(p().count)}
              </Text>
            </View>
            <HudLabel class="max-w-4xl text-ellipsis text-center overflow-hidden">
              {p().label}
            </HudLabel>
          </View>
        </Button>
        )}
      </For>
    </Toolbar>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<CardPilesProps>> = {
  default: {"label":"","piles":[{"id":"draw","kind":"draw","label":"Draw","icon":"bag","count":14,"enabled":true},{"id":"discard","kind":"discard","label":"Discard","icon":"back","count":3,"enabled":true},{"id":"exhaust","kind":"exhaust","label":"Exhaust","icon":"fire","count":1,"enabled":true}]},
  empty: {"label":"","piles":[{"id":"draw","kind":"draw","label":"Draw","icon":"bag","count":0,"enabled":true},{"id":"discard","kind":"discard","label":"Discard","icon":"back","count":0,"enabled":true},{"id":"exhaust","kind":"exhaust","label":"Exhaust","icon":"fire","count":0,"enabled":false}]},
  overflow: {"label":"","piles":[{"id":"draw","kind":"draw","label":"Remaining in the draw pile","icon":"bag","count":1284,"enabled":true},{"id":"discard","kind":"discard","label":"Discarded this combat","icon":"back","count":312,"enabled":true},{"id":"exhaust","kind":"exhaust","label":"Exhausted for good","icon":"fire","count":96,"enabled":false}]},
};
