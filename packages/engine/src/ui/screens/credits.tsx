import {For, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Art } from "../controls/art";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import { engineCredits } from "./engine-credits";
import "./credits.en.strings.ts";

export interface CreditsScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The sections in order: { id, title, names: [{ id, name, role }] } (role empty: the name alone; more than three names: two columns). The engine's own credits (its art's authors) follow them. */
  sections: ReadonlyArray<{ id: string; names: ReadonlyArray<{ id: string; name: string; role: string }>; title: string }>;
  /** How far the roll has run upward, in CSS pixels; 0 is its start. */
  offset: number;
  /** What the roll stands on, under its veil: the key art's texture (og.load.texture), 0 for the pack's designed ground, or "scene" for the running scene. */
  keyArt: Texture | 0 | "scene";
  /** The game's logo texture at the head of the roll (og.load.texture; 0: the name set as a wordmark). */
  logo: Texture | 0;
  /** The game's name, set as the pack's wordmark at the head of the roll where there is no logo; empty or absent: none. */
  name?: string | undefined;
  /** Content after the last section; absent: none. */
  end?: (() => JSX.Element) | undefined;
  /** Content after `end`, for licence texts; absent: none. */
  licences?: (() => JSX.Element) | undefined;
  /** Fires on the Back hint or the `back` action; the key is never given. */
  onBack?: (e: UiEvent, key?: string) => void;
  /** Fires on a press anywhere on the screen or the `confirm` action, asking the game to speed the roll; the key is never given. */
  onFaster?: (e: UiEvent, key?: string) => void;
}

/**
 * Rolls the game's credits, which the player can speed up or leave: given
 * the sections of names and roles, how far the roll has run, and the logo.
 * The credits: a roll over the key art's veil, the logo or wordmark at its
 * head, each section's heading in large display type between gold rules and
 * its people beneath (role over name, two columns for a long section), then
 * the end and licences the caller supplies.
 * The game moves the roll (offset); it reports onBack and onFaster.
 *
 * Also known as: end credits, credits roll, staff roll, scrolling credits, acknowledgements, attributions.
 */
export function CreditsScreen(props: CreditsScreenProps) {
  return (
    <ScreenStage
      stageClass="@container/credits-stage"
      screen="credits"
      keyArt={props.keyArt}
      veil="full"
      class={props.class}
      mainClass="@container/credits-body @Layout.fill"
      onPress={(e) => props.onFaster?.(e)}
      onAction={{ confirm: (e) => props.onFaster?.(e), back: (e) => props.onBack?.(e) }}
      footer={() => (
        <ScreenFooter
          hints={[
            { action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) },
            { action: "confirm", label: t("screen.credits.faster") },
          ]}
        />
      )}
    >
      <View class="relative @Layout.fill w-full overflow-hidden mask-[linear-gradient(to_bottom,transparent,black_6%,black_80%,transparent_90%)]">
        <View class="absolute top-0 inset-x-0 items-center gap-y-section pt-section pb-section px-xl" style={{ translate: `0 ${-props.offset}px` }}>
          <Show when={props.logo === 0} fallback={<Art class="w-full max-w-pane-sm aspect-12/5 h-auto object-contain" kind="logo" src={props.logo} />}>
            <Show when={props.name}>
              <Text class={`text-center max-w-full ${packClass("Title", "wordmark")} @max-md/credits-body:text-display-xl`}>{props.name}</Text>
            </Show>
          </Show>
          <For each={[...props.sections, ...engineCredits.map((s) => ({ ...s, title: t(s.title) }))]}>
            {(s) => (
            <View class="w-full max-w-pane-lg items-center text-center gap-y-lg">
              <View class="flex-row items-center justify-center gap-md w-full">
                <View class={`@Layout.fill max-w-xxl h-line-thick ${packClass("Credits", "rule")}`} />
                <View class={`size-dot-lg rotate-45 ${packClass("Credits", "stud")}`} />
                <Text class={`${packClass("Credits", "heading")} @max-md/credits-body:text-display-sm`}>{s().title}</Text>
                <View class={`size-dot-lg rotate-45 ${packClass("Credits", "stud")}`} />
                <View class={`@Layout.fill max-w-xxl h-line-thick ${packClass("Credits", "rule-end")}`} />
              </View>
              <View class={`w-full gap-x-xxl gap-y-lg ${s().names.length > 3 ? "@Layout.grid grid-cols-2 @max-md/credits-body:grid-cols-1" : "flex-col items-center"}`}>
                <For each={s().names}>
                  {(n) => (
                    <View class="items-center text-center gap-y-xxs">
                      <Show when={n().role}>
                        <Text class={packClass("Credits", "role")}>{n().role}</Text>
                      </Show>
                      <Text class={`${packClass("Credits", "name")} @max-md/credits-body:text-2xl`}>{n().name}</Text>
                    </View>
                  )}
                </For>
              </View>
            </View>
            )}
          </For>
          <Show when={props.end}>
            <View class="w-full max-w-pane-md">{props.end?.()}</View>
          </Show>
          <Show when={props.licences}>
            <View class="w-full max-w-pane-md">{props.licences?.()}</View>
          </Show>
        </View>
      </View>
    </ScreenStage>
  );
}

export const fixtures: Record<string, Partial<CreditsScreenProps>> = {
  default: {
    keyArt: 0,
    logo: 0,
    name: "Lantern Coast",
    offset: 0,
    sections: [
      { id: "direction", title: "Directed by", names: [{ id: "ada", name: "Ada Lin", role: "" }] },
      { id: "design", title: "Design", names: [{ id: "k", name: "Kenji Arai", role: "Lead designer" }, { id: "s", name: "Sofia Brandt", role: "Level design" }, { id: "p", name: "Priya Nair", role: "Systems" }, { id: "o", name: "Owen Hale", role: "Narrative" }] },
      { id: "art", title: "Art", names: [{ id: "t", name: "Tomas Reyes", role: "Art director" }, { id: "m", name: "Mira Okafor", role: "Environments" }, { id: "l", name: "Lea Fontaine", role: "Characters" }, { id: "d", name: "Dmitri Volkov", role: "VFX" }] },
      { id: "music", title: "Music", names: [{ id: "j", name: "Jun Sato", role: "Composer" }] },
    ],
  },
  scrolled: {
    keyArt: 0,
    logo: 0,
    name: "Lantern Coast",
    offset: 520,
    sections: [
      { id: "art", title: "Art", names: [{ id: "t", name: "Tomas Reyes", role: "Art director" }, { id: "m", name: "Mira Okafor", role: "Environments" }] },
      { id: "audio", title: "Audio", names: [{ id: "j", name: "Jun Sato", role: "Composer" }, { id: "r", name: "Rosa Iglesias", role: "Sound design" }] },
      { id: "thanks", title: "Special thanks", names: [{ id: "f", name: "Our families and the playtest community", role: "" }] },
    ],
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Faster","back":"Back"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"credits","layer":"menu","focus":"","under":"hide","input":"menu","pause":false,"capture":true,"remember":true,"back":"pop"} as const;
