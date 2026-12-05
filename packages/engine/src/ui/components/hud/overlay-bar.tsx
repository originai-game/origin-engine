import { For, Icon, Image, Scroll, Show, Text, View, packClass, type UiEvent, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import "./overlay-bar.en.strings.ts";
import { Button } from "../../controls/button";

export interface OverlayBarOverlay {
  /** A stable key; what selected and onChoose name. */
  id: string;
  /** Its name (Heat). */
  name: string;
  /** An icon name shown when there is no image; empty is none. */
  icon?: string;
  /** A texture handle (0: none), drawn on its button in place of the icon. */
  image?: Texture | 0;
  /** The legend's gradient stops low to high, CSS colours separated by commas (#2b6cb0, #f6e05e, #e53e3e). */
  ramp?: string;
  /** The word at the ramp's low end. */
  low?: string;
  /** The word at the ramp's high end. */
  high?: string;
}

export interface OverlayBarProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The map overlays, keyed rows, one button each in order. */
  overlays?: ReadonlyArray<OverlayBarOverlay>;
  /** The id of the overlay shown (its legend over the bar, its button lit and named); empty is none. */
  selected?: string;
  /** What a screen reader calls the bar; empty is Overlays. */
  label?: string;
  /** Fires when the player presses an overlay's button (the selected one too), with the press event and that overlay's id; the game sets selected. */
  onChoose?: (e: UiEvent, id: string) => void;
}

/**
 * The map overlays the player can switch between (heat, water, crime),
 * one button each, with the shown overlay's legend from low to high.
 * Over the scene: a legend for the selected overlay (its
 * name, its ramp low to high and the words at its ends) over a bar of
 * buttons, one per overlay, its picture or icon beside its name; the bar
 * scrolls along when the buttons run over. Read only; the buttons report
 * their choice. The buttons' pressed state is worded, as the style words
 * it; a pack's picture fills the button's face.
 *
 * Also known as: map overlay, data layer, view mode, map legend, info layer, map lens, heat map toggle.
 */
export function OverlayBar(props: OverlayBarProps) {
  return (
    <View class={`flex-col items-center min-w-0 max-w-full gap-y-2 ${props.class ?? ""}`}>
      <For each={props.overlays ?? []} key={(o) => o.id}>
        {(o) => (
          <Show when={o().id === (props.selected ?? "")}>
            <View
              class={`flex-col w-full min-w-0 max-w-sm gap-y-1 ${packClass("Plate", "frame")}`}
              role="status"
              label={`${o().name}: ${o().low ?? ""} – ${o().high ?? ""}`}
            >
              <Text class={`${packClass("OverlayBar", "name")} whitespace-nowrap`}>{o().name}</Text>
              <View class={`h-meter w-full ${packClass("OverlayBar", "track")}`} style={{ backgroundImage: `linear-gradient(90deg, ${o().ramp ?? ""})` }} />
              <View class="flex-row w-full gap-x-3">
                <Text class={`@Layout.text ${packClass("OverlayBar", "low")}`}>{o().low ?? ""}</Text>
                <Text class={`@Layout.fill text-end ${packClass("OverlayBar", "high")}`}>{o().high ?? ""}</Text>
              </View>
            </View>
          </Show>
        )}
      </For>
      <Scroll class="@Layout.viewport max-w-full" role="toolbar" label={(props.label ?? "") !== "" ? props.label : t("component.overlay-bar.name")}>
        <View class={`flex-row gap-2 w-fit ${packClass("Plate", "frame")} ${packClass("Plate", "frame", "tight")}`}>
          <For each={props.overlays ?? []} key={(o) => o.id}>
            {(o) => (
              <Button
                class={`@Layout.content flex-row items-center min-h-control-lg py-1 pe-3 ps-1 gap-x-2 ${packClass("OverlayBar", "option")}`}
                label={o().name}
                pressed={o().id === (props.selected ?? "")}
                data-selected={o().id === (props.selected ?? "")}
                onPress={(e) => props.onChoose?.(e, o().id)}
              >
                <Show when={o().image} fallback={
                  <View class={`size-icon-xxl flex-col items-center justify-center ${packClass("OverlayBar", "option-icon-frame")}`}>
                    <Show when={o().icon}>
                      <Icon class={`size-icon-lg ${packClass("OverlayBar", "option-icon")}`} name={o().icon} />
                    </Show>
                  </View>
                }>
                  <Image class={`size-icon-xxl ${packClass("OverlayBar", "option-image")}`} src={o().image} />
                </Show>
                <Text class={`${packClass("OverlayBar", "option-name")} whitespace-nowrap`}>{o().name}</Text>
              </Button>
            )}
          </For>
        </View>
      </Scroll>
    </View>
  );
}

export const fixtures: Record<string, Partial<OverlayBarProps>> = {
  default: {"selected":"heat","label":"","overlays":[{"id":"heat","name":"Heat","icon":"fire","image":0,"ramp":"#2b6cb0, #f6e05e, #e53e3e","low":"Cold","high":"Hot"},{"id":"water","name":"Water","icon":"drop","image":0,"ramp":"#d9e8f5, #2b6cb0","low":"Dry","high":"Flooded"},{"id":"crime","name":"Crime","icon":"skull","image":0,"ramp":"#38a169, #e53e3e","low":"Safe","high":"Dangerous"},{"id":"land","name":"Land value","icon":"coin","image":0,"ramp":"#4a5568, #ecc94b","low":"Low","high":"High"}]},
  none: {"selected":"","overlays":[{"id":"heat","name":"Heat","icon":"fire","image":0,"ramp":"#2b6cb0, #f6e05e, #e53e3e","low":"Cold","high":"Hot"}]},
};
