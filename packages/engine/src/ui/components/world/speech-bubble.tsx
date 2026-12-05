import { Show, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Entity } from "@origingame/engine";
import { HudPlate } from "../hud/hud-plate";
import "./world.en.strings.ts";

export interface SpeechBubbleProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Who speaks, by its bits (0: use at). Default 0. */
  entity?: number;
  /** A world point it speaks from without an entity (x y z), in world units; a missing or unreadable part is 0. Default "0 0 0". */
  at?: string;
  /** World units above the point (over the head). Default 0. */
  height?: number;
  /** Who speaks, over the line in their reaction's ink; empty is none. */
  speaker?: string;
  /** The speaker's colour: friendly (empty or any other word), hostile, neutral or player. */
  reaction?: string;
  /** The line; it wraps at 27 characters. */
  text: string;
  /** A shout: a warm rim and a bolder line. Default false. */
  shout?: boolean;
  /** How much of the line's time is left, 0 to 1, a thin line along the bubble's foot; negative or omitted draws none. The game times the line out and removes the bubble. */
  left?: number;
  /** Hidden beyond this distance from the camera, in world units; zero or omitted is unlimited. */
  maxDistance?: number;
  /** Distance in world units at which the bubble is drawn at scale 1 (nearer is larger); zero or omitted turns distance scaling off. */
  scaleAt?: number;
  /** Minimum world-distance scale when `scaleAt` is set. Default 0.5. */
  scaleMin?: number;
  /** Maximum world-distance scale when `scaleAt` is set. Default 1.5. */
  scaleMax?: number;
  /** Behaviour when behind world geometry: fade draws it faint, hide hides it, none (default) leaves it. */
  occlusion?: "fade" | "hide" | "none";
}

function parsePoint(at?: string): [number, number, number] {
  const parts = (at ?? "0 0 0").trim().split(/\s+/).map(Number);
  return [
    Number.isFinite(parts[0]) ? parts[0]! : 0,
    Number.isFinite(parts[1]) ? parts[1]! : 0,
    Number.isFinite(parts[2]) ? parts[2]! : 0,
  ];
}

/**
 * Shows what a character says in the world, over their head, from `text` and
 * the `speaker`'s name, with a shout style and the time the line has left.
 * A line spoken over a head: a frosted glass plate, the speaker in their
 * colour, the line wrapping cleanly and a thin line of the time left.
 * Bubbles stack clear of each other (the anchor's declutter).
 *
 * Also known as: chat bubble, dialogue bubble, speech balloon, bark, overhead text, npc chatter.
 */
export function SpeechBubble(props: SpeechBubbleProps) {
  const reaction = () => ((props.reaction ?? "") == "" ? "friendly" : (props.reaction ?? ""));
  const speaker = () => props.speaker ?? "";
  const left = () => props.left ?? -1;
  return (
    <View
      anchor={props.entity ? (props.entity as Entity) : parsePoint(props.at)}
      lift={[0, props.height ?? 0, 0]}
      declutter="stack"
      maxDistance={props.maxDistance}
      scaleAt={props.scaleAt}
      scaleMin={props.scaleMin}
      scaleMax={props.scaleMax}
      occlusion={props.occlusion}
      class={`@container/speech-bubble -translate-x-1/2 -translate-y-full pointer-events-none group flex-col items-center overflow-visible ${packClass("SpeechBubble", "root")} ${props.class ?? ""}`}
      role="status"
      label={speaker() !== "" ? t("world.speech.name", { speaker: speaker() }) : props.text}
      data-shout={props.shout}
      data-reaction-hostile={reaction() === "hostile"}
      data-reaction-neutral={reaction() === "neutral"}
      data-reaction-player={reaction() === "player"}
    >
      <HudPlate variant="tactical" class={`overflow-hidden gap-y-0.5 @Layout.text max-w-speech ${packClass("SpeechBubble", "plate")}`}>
        <Show when={speaker() !== ""}>
          <Text class={`@Layout.text max-w-full whitespace-nowrap truncate ${packClass("Hud", "label")} ${packClass("SpeechBubble", "speaker")}`}>{speaker()}</Text>
        </Show>
        <Text class={`@Layout.text ${packClass("SpeechBubble", "line")}`}>{props.text}</Text>
        <Show when={left() >= 0}>
          <View class={`absolute start-sm end-sm bottom-xxs h-line-thick overflow-hidden ${packClass("SpeechBubble", "timer")}`}>
            <View class={`h-full ${packClass("SpeechBubble", "timer-fill")}`} style={{ width: `${Math.min(Math.max(left(), 0), 1) * 100}%` }} />
          </View>
        </Show>
      </HudPlate>
      <View class={`size-icon-xxs -mt-1.5 ${packClass("SpeechBubble", "tail")}`} />
    </View>
  );
}

export const fixtures: Record<string, Partial<SpeechBubbleProps>> = {
  default: {"entity":0,"at":"0 0 0","height":2.2,"speaker":"Mira","reaction":"","text":"The Colossus guards the gate. Break its shield, then strike the runes!","shout":false,"left":0.64},
  short: {"text":"Over here!","left":0.3},
  shout: {"speaker":"Vorric","reaction":"hostile","text":"Kneel before the ash!","shout":true,"left":0.8},
  nameless: {"speaker":"","text":"Wait for me at the bridge.","left":-1},
  overflow: {"speaker":"Keeper of the Northern Lighthouse","text":"The lamps went dark three nights ago, and since then the ships have stopped coming; cross the gate before the tide turns.","left":0.12},
};
