import { For, Particles, Show, Text, View, t, packClass } from "@origingame/engine/ui";
import "./celebration.en.strings.ts";

export interface CelebrationProps {
  /** Extra classes on the full-surface layer, after its own. */
  class?: string;
  /** confetti falls from the top; burst throws a central flash and sparks; levelUp frames the new level over staged light; fireworks overlap shells inside the surface. levelUp plays the level-up sound, the others the reward sound; any other value shows and plays nothing. */
  kind: string;
  /** Its plays, each { id } (the tick it fired, as text): a new id plays it again; a kept one plays once; empty or absent plays nothing. */
  shots?: ReadonlyArray<{ id: string }>;
  /** levelUp: the big word; empty is Level up. */
  title?: string;
  /** levelUp: the new level (12); empty is none. */
  value?: string;
}

/** The kinds it draws; any other plays nothing. */
const KINDS = ["confetti", "burst", "levelUp", "fireworks"];

/** Shells stay inside the safe middle of the surface; later shells overlap the first trails. */
const SHELLS = [
  { position: "left-1/4 top-1/3", ink: packClass("Celebration", "ink", "gold"), delay: 0.08 },
  { position: "left-1/2 top-1/4", ink: packClass("Celebration", "ink", "accent"), delay: 0.24 },
  { position: "left-3/4 top-1/3", ink: packClass("Celebration", "ink", "danger"), delay: 0.14 },
  { position: "left-1/3 top-1/2", ink: packClass("Celebration", "ink", "success"), delay: 0.46 },
  { position: "left-2/3 top-1/2", ink: packClass("Celebration", "ink", "gold"), delay: 0.6 },
  { position: "left-1/4 top-1/2", ink: packClass("Celebration", "ink", "info"), delay: 0.86 },
  { position: "left-3/4 top-1/2", ink: packClass("Celebration", "ink", "accent"), delay: 0.98 },
  { position: "left-1/2 top-1/3", ink: packClass("Celebration", "ink", "gold"), delay: 1.16 },
  { position: "left-1/3 top-1/4", ink: packClass("Celebration", "ink", "danger"), delay: 1.3 },
  { position: "left-2/3 top-1/4", ink: packClass("Celebration", "ink", "success"), delay: 1.44 },
];

/**
 * Celebrates a win, reward or level-up for the player with confetti, a
 * burst, fireworks or a level badge, played once for each new shot id. A
 * reward over the HUD. The level badge is
 * an opaque foreground above every ray and particle: anticipation, impact,
 * then a still number under settling light, the title in stage type over a
 * gilt rule capped with diamonds, a sheen sweeping along it. Celebrate's slots own its frame,
 * keyframe timing, backlight material and all four emitter resources. Packs
 * replace the treatment, not just its tint. Reduced motion keeps the badge
 * readable without particles or scale movement.
 *
 * Also known as: confetti, fireworks, level up effect, victory effect, reward burst, party effect.
 */
export function Celebration(props: CelebrationProps) {
  const kind = () => props.kind ?? "";
  return (
    <View class={`@container/celebration absolute inset-0 pointer-events-none ${packClass("Hud", "text")} ${props.class ?? ""}`}>
      <For each={KINDS.includes(kind()) ? (props.shots ?? []) : []} key={(s) => s.id}>
        {() => (
          <View sound={kind() == "levelUp" ? "levelup" : "reward"} class="absolute inset-0 flex-col items-center justify-center">
            <Show when={kind() == "confetti"}>
              <View class="absolute top-0 inset-x-0 h-dot-xs">
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "accent")} ${packClass("Celebrate", "confetti")}`} seed={1} />
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "gold")} ${packClass("Celebrate", "confetti")}`} seed={2} />
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "success")} ${packClass("Celebrate", "confetti")}`} seed={3} />
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "info")} ${packClass("Celebrate", "confetti")}`} seed={4} />
              </View>
            </Show>
            <Show when={kind() == "levelUp"}>
              <View class={`absolute inset-0 items-center justify-center ${packClass("Celebrate", "stage")}`}>
                <View class={`absolute inset-0 ${packClass("Celebrate", "scrim")}`} />
                <View class="relative w-full max-w-xl flex-col items-center justify-center">
                  <View class="relative w-1/2 aspect-square max-w-full items-center justify-center">
                    <View class={`absolute size-2/1 ${packClass("Celebrate", "light")}`}>
                      <View class={`absolute inset-0 ${packClass("Celebrate", "backlight")}`} />
                    </View>
                    <View class="absolute size-dot-lg">
                      <Particles class={`absolute inset-0 ${packClass("Celebrate", "flash")}`} seed={2} delay={0.22} />
                      <Particles class={`absolute inset-0 ${packClass("Celebrate", "shockwave")}`} seed={3} delay={0.22} />
                      <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "gold")} ${packClass("Celebrate", "sparks")}`} seed={17} delay={0.22} />
                      <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "accent")} ${packClass("Celebrate", "embers")}`} seed={9} delay={0.36} />
                    </View>
                    <View class={`relative size-full items-center justify-center ${packClass("Celebrate", "badge")}`}>
                      <View class={`absolute inset-0 ${packClass("Celebrate", "crest")}`} />
                      <Show when={props.value}>
                        <Text class={`relative ${packClass("Celebration", "value")} whitespace-nowrap ${packClass("Celebrate", "value")}`}>{props.value}</Text>
                      </Show>
                    </View>
                  </View>
                  <View class={`relative max-w-full mt-6 items-center ${packClass("Celebrate", "heading")}`}>
                    <Text class={`relative max-w-full text-center ${packClass("Celebrate", "title")}`}>
                      {props.title || t("component.celebration.level-up")}
                    </Text>
                    <View class={`relative flex-row items-center w-full gap-3 mt-2 ${packClass("Celebrate", "underline")}`}>
                      <View class={packClass("Celebrate", "mark")} />
                      <View class={`flex-1 overflow-hidden ${packClass("Celebrate", "rule")}`}>
                        <View class={`absolute inset-y-0 start-0 w-1/3 ${packClass("Celebrate", "sweep")}`} />
                      </View>
                      <View class={packClass("Celebrate", "mark")} />
                    </View>
                  </View>
                </View>
              </View>
            </Show>
            <Show when={kind() == "burst"}>
              <View class={`absolute w-full max-w-xl aspect-square @max-sm/celebration:max-w-xs ${packClass("Celebrate", "impact")}`} />
              <View class="absolute size-dot-lg">
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "accent")} ${packClass("Celebrate", "sparks")}`} seed={1} />
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "gold")} ${packClass("Celebrate", "sparks")}`} seed={2} />
                <Particles class={`absolute inset-0 ${packClass("Celebration", "ink", "fg")} ${packClass("Celebrate", "sparks")}`} seed={3} />
              </View>
            </Show>
            <Show when={kind() == "fireworks"}>
              <View class="absolute inset-0">
                <For each={SHELLS} key={(s) => s.position}>
                  {(s, i) => <Particles class={`absolute size-dot-lg ${s().ink} ${s().position} ${packClass("Celebrate", "firework")}`} seed={i() + 1} delay={s().delay} />}
                </For>
              </View>
            </Show>
          </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<CelebrationProps>> = {
  default: {"kind":"levelUp","shots":[{"id":"1"}],"title":"","value":"12"},
  confetti: {"kind":"confetti","shots":[{"id":"1"}]},
  burst: {"kind":"burst","shots":[{"id":"1"}]},
  fireworks: {"kind":"fireworks","shots":[{"id":"1"}]},
};
