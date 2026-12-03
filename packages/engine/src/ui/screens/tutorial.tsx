import type { Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, createSignal, packClass, type UiEvent, View, t, useViewport } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Button } from "../controls/button";
import "./tutorial.en.strings.ts";

export interface TutorialScreenProps {
  class?: string | undefined;
  /** The step's title. */
  title: string;
  /** What to do. */
  text: string;
  /** The step, from 1. */
  step: number;
  /** Steps in the lesson. */
  steps: number;
  /** The step waits for the player to act (Next hidden). */
  waits?: boolean;
  /** The card's preferred start edge in the safe content area, CSS px (the right, right to left); the drawn card clamps inside the safe viewport. */
  x: number;
  /** The card's preferred top in the safe content area, CSS px; clamped with its start edge. */
  y: number;
  /** The step's art (0: none). */
  texture: Texture | 0;
  /** An icon on the step's badge (dodge, map); default info. */
  icon?: string;
  /** The `name` of the element the step points at, anywhere in the UI (name a `View` around an `Icon`): the rest of the screen dims and takes every press, the element stays lit and takes its own, and the card stands under it in place of x and y. Empty: nothing is dimmed and the card stands at x and y. While no element of that name shows, nothing is dimmed and the card stands at x and y. */
  target?: string;
  /** Content the caller supplies (was the highlight snippet). */
  highlight?: (() => JSX.Element) | undefined;
  /** Content the caller supplies (was the hint snippet). */
  hint?: (() => JSX.Element) | undefined;
  /** The next event, with the row's key where it comes from a row. */
  onNext?: (e: UiEvent, key?: string) => void;
  /** The skip event, with the row's key where it comes from a row. */
  onSkip?: (e: UiEvent, key?: string) => void;
}

/**
 * A tutorial step's card: a single retained card with the step count and
 * progress bar/pips, the step's art, its words, and Skip beside Next. It
 * anchors cleanly below the spotlight target (with offset clearance so it
 * never covers the target) or at the game's x and y when no target is lit.
 */
function StepCard(props: TutorialScreenProps) {
  const target = () => props.target ?? "";
  const origin = createSignal("");
  const viewport = useViewport();
  const margin = () => Math.max(8, ...Object.values(viewport().safeArea));
  const pct = () => Math.min(100, Math.max(0, (props.step / Math.max(props.steps, 1)) * 100));
  return (
    <>
      <View
        ref={(node) => origin.set(`tutorial-origin-${node.id}`)}
        name={origin()}
        class="absolute size-0 pointer-events-none"
        style={{ start: `${props.x}px`, top: `${props.y}px` }}
      />
      <Scroll
        anchor={target() || origin() || undefined}
        lift={target() ? [0, 1, 0] : [0, 0, 0]}
        clamp="edge"
        clampMargin={margin()}
        class={`@container/tutorial-card @Layout.pane w-pane-md max-w-full max-h-full transition duration-base ease-out absolute starting:opacity-0 starting:scale-enter pointer-events-auto data-target:mt-4 ${packClass("Panel", "frame")} ${packClass("Tutorial", "card")}`}
        contentClass="gap-md"
        data-target={target() !== ""}
        style={{
          maxWidth: `${Math.max(0, viewport().width - 2 * margin())}px`,
          maxHeight: `${Math.max(0, viewport().height - 2 * margin())}px`,
        }}
      >
        <View class="flex-row items-center gap-x-md">
          <View class={`size-lg @Layout.content items-center justify-center clip-hex ${packClass("Tutorial", "badge")}`}>
            <Icon class="size-icon-lg" name={props.icon ?? "info"} />
          </View>
          <View class="@Layout.fill min-w-0 gap-xs">
            <Text class="text-sm font-bold tabular-nums text-accent whitespace-nowrap">
              {t("screen.tutorial.Step", { step: props.step, steps: props.steps })}
            </Text>
            <Show when={props.steps > 1}>
              <View class="flex-row items-center gap-xs" role="progressbar" valueText={t("screen.tutorial.Step", { step: props.step, steps: props.steps })} label={`${pct()}%`}>
                <For each={Array.from({ length: props.steps }, (_, i) => i)}>
                  {(i) => <View class={`@Layout.fill h-line-thick rounded-capsule ${packClass("Tutorial", "pip")}`} data-on={i() < props.step} />}
                </For>
              </View>
            </Show>
          </View>
        </View>
        <Show when={props.texture !== 0}>
          <Art kind="tutorial" src={props.texture} />
        </Show>
        <Text class="font-display text-4xl leading-tight font-bold text-fg text-shadow-lift">
          {props.title}
        </Text>
        <Text class="text-lg leading-relaxed text-fg">
          {props.text}
        </Text>
        <Show when={props.hint}>
          <View>{props.hint?.()}</View>
        </Show>
        <View class="flex-row flex-wrap items-center justify-between gap-2 pt-1">
          <Button variant="ghost" size="md" action="back" onPress={(e) => props.onSkip?.(e)}>
            <Text>{t("screen.tutorial.skip")}</Text>
          </Button>
          <Show when={!props.waits}>
            <Button variant="primary" size="lg" action="confirm" class="ms-auto min-w-4xl" onPress={(e) => props.onNext?.(e)}>
              <Text>{t("screen.tutorial.next")}</Text>
            </Button>
          </Show>
        </View>
      </Scroll>
    </>
  );
}

/**
 * A tutorial step: a single card with the step's title, what to do, its art
 * and progress, and Next (hidden while the step waits for the player) and
 * Skip. Given a target that shows, a translucent spotlight scrim dims around
 * that element while keeping the scene visible, and the card anchors cleanly
 * offset below it without duplicating the card subtree.
 */
export function TutorialScreen(props: TutorialScreenProps) {
  return (
    <View class={`absolute inset-0 p-hud pointer-events-none ${packClass("Screen", "frame")} ${props.class ?? ""}`}>
      <View class="relative @Layout.fill">
        <Show when={props.highlight}>
          <View class="absolute inset-0">{props.highlight?.()}</View>
        </Show>
        <View
          class="group/spot absolute inset-0 data-lit:bg-scrim data-lit:pointer-events-auto"
          spotlight={props.target || undefined}
        >
          <StepCard {...props} />
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<TutorialScreenProps>> = {
  default: {"step":2,"steps":5,"target":"","text":"Press the dodge button just before an attack lands to slip past it.","texture":0,"title":"Dodge","icon":"speed","waits":false,"x":64,"y":120},
  spotlight: {"step":3,"steps":5,"target":"dodge-button","text":"This is your dodge. Press it just before an attack lands.","texture":0,"title":"Your dodge","waits":true,"x":64,"y":120},
  targetMissing: {"step":3,"steps":5,"target":"dodge-button-offscreen","text":"This is your dodge. Press it just before an attack lands.","texture":0,"title":"Your dodge","waits":true,"x":64,"y":120},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Next","back":"Skip"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"tutorial","layer":"popover","focus":"","under":"none","input":"all","pause":false,"capture":false,"remember":true,"back":"skip"} as const;
