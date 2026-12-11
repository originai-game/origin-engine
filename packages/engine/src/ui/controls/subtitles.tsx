import { For, Show, Text, View } from "@origingame/engine/ui";

/** One caption of `Subtitles`: the fields of a `TimelineCaption` it draws. */
export interface SubtitleCaption {
  /** Stable while it shows (`TimelineCaption.id`). */
  id: string;
  /** Its words, in the player's language. */
  text: string;
  /** Who says it; empty or absent draws no name. */
  speaker?: string | undefined;
  /** `top` places it at the top of the screen; anything else at the bottom. */
  position?: string | undefined;
}

export interface SubtitlesProps {
  /** The captions showing now, as `og.timeline.captions` answers them. */
  captions: readonly SubtitleCaption[] | undefined;
  /** Additional Tailwind utility classes applied to each of the two bands (top and bottom): where they stand and how wide their lines run. */
  class?: string | undefined;
  /** Classes for a caption's words, in place of their size and colour (`text-base text-fg`). */
  textClass?: string | undefined;
  /** Classes for a speaker's name, in place of its look (`text-xs font-semibold uppercase tracking-wider text-fg-muted`). */
  speakerClass?: string | undefined;
}

/**
 * The captions a timeline is saying, centred along the bottom of the screen
 * (or the top, for a caption placed there), each under its speaker's name
 * and announced to screen readers. Mount it once on the HUD:
 *
 * ```tsx
 * const captions = useRead((world) => og.timeline.captions(world));
 * <Subtitles captions={captions()} />
 * ```
 *
 * It centres with the screen's own width, so it reads the same in a
 * right-to-left locale.
 *
 * Also known as: subtitles, captions, closed captions, cutscene text, countdown call, voice line text
 */
export function Subtitles(props: SubtitlesProps) {
  const at = (top: boolean) => (props.captions ?? []).filter((c) => (c.position === "top") === top);
  const band = (top: boolean) => (
    <Show when={at(top).length > 0}>
      <View
        live="polite"
        class={`absolute inset-x-0 ${top ? "top-hud-16" : "bottom-hud-24"} flex-col items-center gap-y-2 px-6 pointer-events-none ${props.class ?? ""}`}
      >
        <For each={at(top)} key={(c) => c.id}>
          {(c) => (
            <View class="flex-col items-center gap-y-0.5 max-w-pane-lg">
              <Show when={c().speaker}>
                <Text class={props.speakerClass ?? "text-xs font-semibold uppercase tracking-wider text-fg-muted"}>{c().speaker}</Text>
              </Show>
              <Text class={`text-center ${props.textClass ?? "text-base text-fg"}`}>{c().text}</Text>
            </View>
          )}
        </For>
      </View>
    </Show>
  );
  return (
    <>
      {band(true)}
      {band(false)}
    </>
  );
}
