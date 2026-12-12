import type { TextSpan } from "@origingame/engine";
import { For, Path, Scroll, Show, Text, View, type UiChild } from "@origingame/engine/ui";
import { RichText } from "./rich-text";

/** One line of a `Backlog`: the fields of a `StoryLine` or a `FlowTranscriptLine` it draws. */
export interface BacklogLine {
  /** Its place in the conversation, stable while the backlog grows. */
  seq: number;
  /** Who said it: a name, or the `SpeakerView` of a `StoryLine`; no name for an empty one. */
  speaker?: string | { name: string } | undefined;
  /** Its words, in the player's language. */
  text: string;
  /** Its attributes: its emphasis, bold and tones are drawn. */
  spans?: readonly TextSpan[] | undefined;
  /** The reply the player gave: `true` when this line is itself the reply (a `FlowTranscriptLine`), or the reply made on it (a `StoryLine`'s), drawn under it. */
  chosen?: boolean | { text: string } | null | undefined;
  /** Read before it was shown this time: drawn paler. */
  seen?: boolean | undefined;
}

export interface BacklogProps {
  /** The lines so far, oldest first, as `og.story.history` or `og.flow.history` answers them. */
  lines: readonly BacklogLine[] | undefined;
  /** What it says while there is no line yet; nothing without it. */
  empty?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the scrolling root (give it a height: `h-96`, `flex-1`). */
  class?: string | undefined;
  /** Classes for the size and face of the words, in place of theirs (`text-base leading-snug`, `text-lg` in a wide place); a line is drawn in `fg`, a reply in `accent-ink`. */
  textClass?: string | undefined;
}

/**
 * What has been said so far, as a game's log screen sets it: each speaker's
 * name in a column of its own beside what they said, the replies the player
 * gave marked with an arrow in the accent, the oldest lines fading out at
 * the top. It opens at the newest line and follows the conversation as it
 * grows. It has no surface: stand it on a `Screen` with a scrim, or in a
 * drawer; in a narrow place (under 672 px) it sets closer and the names move
 * above their lines. It draws a conversation's history as the engine keeps it:
 *
 * ```tsx
 * const lines = useRead((world) => og.story.history(world, conversation(world)));
 * <Backlog class="h-full" label={t("menu.backlog")} lines={lines()} />
 * ```
 *
 * Also known as: backlog, dialogue log, dialogue history, conversation log, transcript, text log, message history, visual novel log
 */
export function Backlog(props: BacklogProps): UiChild {
  const name = (l: BacklogLine) => (typeof l.speaker === "string" ? l.speaker : (l.speaker?.name ?? ""));
  const reply = (l: BacklogLine) => (l.chosen === true ? l.text : typeof l.chosen === "object" && l.chosen !== null ? l.chosen.text : "");
  const words = () => props.textClass ?? "text-base leading-snug @2xl:text-lg";
  const answer = (text: string) => (
    <View class="flex-row items-start gap-x-3">
      <Path d="M 1 1 L 9 6 L 1 11 Z" viewBox={[10, 12]} class="mt-1 size-2.5 flex-none fill-accent-ink @2xl:mt-1.5 @2xl:size-3" />
      <Text class={`flex-1 min-w-0 text-start italic text-accent-ink ${words()}`}>{text}</Text>
    </View>
  );
  return (
    <Scroll
      role="log"
      label={props.label}
      // Past the end, so it settles on the newest line; a new line moves it there again.
      scrollTop={1e6 + (props.lines ?? []).length}
      class={`@container min-h-0 pointer-events-auto mask-[linear-gradient(180deg,transparent,black_8%,black_97%,transparent)] ${props.class ?? ""}`}
      contentClass="flex-col gap-y-3 py-4 pe-3 @2xl:gap-y-5 @2xl:py-8"
    >
      <Show when={(props.lines ?? []).length === 0 && props.empty}>
        <Text class="text-base text-fg-subtle text-start">{props.empty}</Text>
      </Show>
      <For each={props.lines ?? []} key={(l) => String(l.seq)}>
        {(l) => (
          <View class={`flex-col gap-y-0.5 @2xl:flex-row @2xl:gap-x-8 ${l().seen ? "opacity-65" : ""}`} data-chosen={l().chosen === true}>
            <Show when={l().chosen !== true && name(l()) !== ""} fallback={<View class="hidden flex-none w-44 @2xl:flex" />}>
              <Text class="flex-none text-xs font-semibold uppercase tracking-wider text-accent-ink text-start @2xl:w-44 @2xl:pt-1 @2xl:text-sm @2xl:text-end">{name(l())}</Text>
            </Show>
            <View class="min-w-0 flex-col gap-y-1.5 @2xl:flex-1 @2xl:gap-y-2">
              <Show when={l().chosen !== true}>
                <RichText text={l().text} attributes={l().spans} class={`text-start text-fg ${words()}`} />
              </Show>
              <Show when={reply(l()) !== ""}>{answer(reply(l()))}</Show>
            </View>
          </View>
        )}
      </For>
    </Scroll>
  );
}
