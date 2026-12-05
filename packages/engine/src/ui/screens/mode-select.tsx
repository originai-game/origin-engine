import type { Texture } from "@origingame/engine";
import { Scroll, For, Icon, Show, Text, type UiEvent, View, packClass, t } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Badge } from "../controls/badge";
import { Button } from "../controls/button";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./mode-select.en.strings.ts";

export interface ModeSelectScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The modes as cards: { id, name, line, tag (a badge; empty: none), locked (bool), reason (why locked; empty: none), texture, icon }; without a texture the card shows `icon` on a lit medallion (locked: a lock; absent: map, sword, trophy, star, flag by position). */
  modes: ReadonlyArray<{ id: string; line: string; locked: boolean; name: string; reason: string; tag: string; texture: Texture | 0; icon?: string }>;
  /** The `id` of the mode ringed as selected; Play is disabled while that mode is locked. */
  selected: string;
  /** What the screen stands on, under its veil: the key art's texture (og.load.texture), "scene" for the running scene under the pack's grade, or 0 for whatever is under the screen, veiled. */
  keyArt: Texture | 0 | "scene";
  /** Content under the cards, for the selected mode's detail; absent: none. */
  detail?: (() => JSX.Element) | undefined;
  /** Fires on the Back hint or the `back` action; the key is never given. */
  onBack?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Play or the `confirm` action while the selected mode is not locked; the key is never given. Absent: no Play. */
  onPlay?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires when a mode card is pressed, with the mode's `id`. */
  onSelect?: (e: UiEvent, key?: string) => void;
}

const FALLBACK_ICONS = ["map", "sword", "trophy", "star", "flag"] as const;

/**
 * Lets the player pick a game mode and play it: given the modes with their
 * pictures, lines, tags and lock reasons, and the mode selected.
 * A mode select: the modes as tall cards with their picture (or a lit icon
 * medallion on a coloured glow), name, line and tag, a locked mode's
 * reason, the selected one ringed in gold, its detail, and a gold Play. It reports
 * onSelect and onPlay; the game decides what is locked.
 *
 * Also known as: game modes, play menu, mode picker, playlist select, match type select, mode cards.
 */
export function ModeSelectScreen(props: ModeSelectScreenProps) {
  const selectedMode = () => props.modes.find((m) => m.id === props.selected);
  const canPlay = () => props.modes.length > 0 && !selectedMode()?.locked;
  return (
    <ScreenStage
      stageClass="@container/mode-select-stage"
      screen="mode-select"
      class={props.class}
      keyArt={props.keyArt !== 0 ? props.keyArt : undefined}
      glass
      mainClass="@container/mode-select-body @Layout.fill gap-y-4"
      onAction={{ back: (e) => props.onBack?.(e) }}
      header={() => (
        <ScreenHeader
          title={t("screen.mode-select.title")}
          divider
        />
      )}
      footer={() => (
              <ScreenFooter
                hints={[
                  ...(props.onPlay ? [{ action: "confirm", label: t("screen.mode-select.play") }] : []),
                  { action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) },
                ]}
                actions={props.onPlay ? () => (
                  
                  <Button
                    variant="primary"
                    size="lg"
                    leadingIcon="play"
                    class="min-w-5xl @max-reflow/mode-select-stage:@Layout.action"
                    disabled={!canPlay()}
                    onPress={(e) => { if (canPlay()) props.onPlay?.(e); }}
                    onAction={{ confirm: (e) => { if (canPlay()) props.onPlay?.(e); } }}
                  >
                    <Text>{t("screen.mode-select.play")}</Text>
                  </Button>
                ) : undefined}
              />
      )}
    >
      <Scroll class="p-2 -m-2 mask-scroll-y @max-reflow/mode-select-body:pb-6">
        <View
          class="@Layout.grid grid-cols-3 auto-rows-[1fr] h-full gap-5 @max-reflow/mode-select-body:grid-cols-1 @max-reflow/mode-select-body:auto-rows-auto @max-reflow/mode-select-body:h-auto @max-reflow/mode-select-body:gap-3"
          focusGroup="stop"
        >
          <For each={props.modes}>
            {(mode, idx) => (
              <View
                role="option"
                tabIndex={0}
                selected={mode().id === props.selected}
                label={mode().name}
                description={mode().locked ? mode().reason : mode().line}
                class="group/mode relative flex-col items-stretch p-0 min-h-pane-xs @max-reflow/mode-select-body:min-h-tile rounded-panel overflow-hidden text-start text-stage-fg bg-stage transition duration-control focus-visible:@Focus.ring hover:-translate-y-xxs active:scale-press data-locked:hover:translate-y-0"
                onPress={(e) => props.onSelect?.(e, mode().id)}
                data-selected={mode().id === props.selected}
                data-locked={mode().locked}
              >
                <View class="@Layout.viewport relative justify-end size-full rounded-panel overflow-hidden bg-linear-to-b from-stage-raised via-stage-surface to-stage">
                  <Show
                    when={mode().texture !== 0}
                    fallback={
                      <View class={`absolute inset-0 items-center justify-center pb-4xl @max-reflow/mode-select-body:pb-0 @max-reflow/mode-select-body:items-end @max-reflow/mode-select-body:pe-lg ${packClass("ModeSelect", "art")}`}>
                        <View class={`size-4xl @max-reflow/mode-select-body:size-xl items-center justify-center clip-hex ${packClass("ModeSelect", "medallion")}`}>
                          <Icon
                            class="size-icon-display @max-reflow/mode-select-body:size-icon-xl"
                            name={mode().locked ? "lock" : mode().icon ?? FALLBACK_ICONS[idx() % FALLBACK_ICONS.length]!}
                          />
                        </View>
                      </View>
                    }
                  >
                    <Art class="absolute object-cover inset-0 size-full group-data-locked/mode:opacity-dim group-data-locked/mode:grayscale" kind="levelThumb" src={mode().texture} />
                  </Show>
                  <View class="absolute inset-0 bg-linear-to-b from-transparent from-40% via-stage/70 via-70% to-stage pointer-events-none" />
                  <Show when={mode().tag !== "" || mode().locked}>
                    <View class="absolute top-md end-md flex-row items-center gap-xs @max-reflow/mode-select-body:top-sm @max-reflow/mode-select-body:end-sm">
                      <Show when={mode().tag !== ""}>
                        <Badge tone={mode().locked ? "neutral" : "accent"} variant="solid">
                          {mode().tag}
                        </Badge>
                      </Show>
                      <Show when={mode().locked}>
                        <Badge tone="warn" variant="solid">
                          <Icon class="size-icon-xxs" name="lock" />
                        </Badge>
                      </Show>
                    </View>
                  </Show>
                  <View class="relative gap-y-1 p-5 @max-reflow/mode-select-body:gap-y-0.5 @max-reflow/mode-select-body:p-3">
                    <Text class="font-display text-shadow-lift text-display-md leading-tight font-bold text-stage-fg @max-reflow/mode-select-body:text-title">
                      {mode().name}
                    </Text>
                    <Text class="text-base leading-snug text-stage-fg line-clamp-2">
                      {mode().line}
                    </Text>
                    <Show when={mode().locked && mode().reason !== ""}>
                      <Badge tone="warn" variant="solid" class="self-start mt-1 max-w-full gap-1.5">
                        <Icon class="size-icon-xs shrink-0" name="lock" />
                        <Text class="truncate">{mode().reason}</Text>
                      </Badge>
                    </Show>
                  </View>
                  <View class={`absolute inset-0 rounded-panel pointer-events-none ${packClass("ModeSelect", "rim")}`} />
                </View>
              </View>
            )}
          </For>
        </View>
      </Scroll>
      <Show when={props.detail}>
        <View class="@Layout.content">{props.detail?.()}</View>
      </Show>
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<ModeSelectScreenProps>> = {
  default: {"keyArt":0,"modes":[{"id":"story","line":"The campaign, alone or with a friend.","locked":false,"name":"Story","reason":"","tag":"","texture":0,"icon":"map"},{"id":"arena","line":"Ranked fights, one life.","locked":false,"name":"Arena","reason":"","tag":"Ranked","texture":0,"icon":"sword"},{"id":"trials","line":"Hard challenges for the brave.","locked":true,"name":"Trials","reason":"Finish chapter 2","tag":"New","texture":0,"icon":"trophy"}],"selected":"story","onBack":press,"onPlay":press},
  four: {"keyArt":0,"modes":[{"id":"story","line":"The campaign.","locked":false,"name":"Story","reason":"","tag":"","texture":0,"icon":"map"},{"id":"arena","line":"Ranked fights, one life.","locked":false,"name":"Arena","reason":"","tag":"Ranked","texture":0,"icon":"sword"},{"id":"coop","line":"Four heroes, one raid.","locked":false,"name":"Raid","reason":"","tag":"Event","texture":0,"icon":"shield"},{"id":"trials","line":"Hard challenges.","locked":true,"name":"Trials","reason":"Reach level 20","tag":"","texture":0,"icon":"trophy"}],"selected":"arena","onBack":press,"onPlay":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Play","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"mode-select","layer":"menu","focus":"Modes","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
