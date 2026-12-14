import type { TextSpan } from "@origingame/engine";
import { Image, Show, Text, View, createEffect, createSignal, useViewport, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { RichText } from "./rich-text";

export interface DialogueBoxProps {
  /** Who speaks, in the player's language (`DialogueView.speaker.name`); no name without it (a narrator's line). */
  speaker?: string | undefined;
  /** The speaker's portrait, an image's asset path (`DialogueView.speaker.portrait`); none without it. */
  portrait?: string | undefined;
  /** The line's words (`DialogueView.text`). */
  text?: string | undefined;
  /** The line's attributes (`DialogueView.spans`): its emphasis, bold and tones are drawn. */
  attributes?: readonly TextSpan[] | undefined;
  /** The line as rich markup, in place of `text` (`<b>`, `<c=gold>`, `<key=jump/>`). */
  markup?: string | undefined;
  /** Types the line out at this many characters a second; whole at once without it. A press while it types shows the whole line. */
  charsPerSecond?: number | undefined;
  /** The input action that advances, drawn as its key under the line once the line is whole; no key without it. */
  advance?: string | undefined;
  /** Runs when the player asks for the next line: a press on the line once it is whole. */
  onAdvance?: ((e: UiEvent) => void) | undefined;
  /**
   * How the line stands over the scene. `subtitle` (the default) is the film form: no surface, the name and the line centred
   * over a shade that rises from the bottom of the screen. `plate` is the drawn form: a band across the bottom that fades at
   * its ends, the name on a slanted tab on its top edge, the portrait standing out of it.
   */
  form?: "subtitle" | "plate" | undefined;
  /** Additional Tailwind utility classes applied to the root, which spans the bottom of the screen. */
  class?: string | undefined;
  /** Classes for the speaker's name, in place of its look. */
  speakerClass?: string | undefined;
  /** Classes for the size and face of the line, in place of theirs (`text-2xl leading-snug`). */
  textClass?: string | undefined;
  /** Drawn over the line, on the end side of the screen: the replies (`ChoiceList`), things to inspect. */
  children?: UiChild;
}

/**
 * A conversation's line over the scene, as games show it: the speaker's
 * name, the line typed out with its attributes at a size read from a couch,
 * the key that advances, and the replies standing beside it. It spans the
 * bottom of the screen and has no box: the scene stays in view behind a
 * shade (`subtitle`) or a band open at both ends (`plate`). It draws what
 * `og.story.view` answers, so the game keeps no copy of the line:
 *
 * ```tsx
 * const line = useRead((world) => og.story.view(world, conversation(world)));
 * <DialogueBox
 *   speaker={line()?.speaker.name}
 *   portrait={line()?.speaker.portrait}
 *   text={line()?.text}
 *   attributes={line()?.spans}
 *   charsPerSecond={45}
 *   advance="advance"
 *   onAdvance={() => og.input.intent(world, Advance, {})}
 * >
 *   <ChoiceList choices={line()?.choices} onChoose={(index) => og.input.intent(world, Choose, { index })} />
 * </DialogueBox>
 * ```
 *
 * The theme colours it: `shade` behind the line, `accent-ink` for the name, `accent` for the plate's tab.
 *
 * Also known as: dialogue box, dialog box, text box, speech box, conversation box, visual novel text box, message window, npc dialogue, cutscene dialogue
 */
export function DialogueBox(props: DialogueBoxProps): UiChild {
  const viewport = useViewport();
  const short = () => viewport().height < 550;
  const narrow = () => viewport().width < 600;
  // Whole once the typewriter ends or a press cuts it short; a new line types again.
  const whole = createSignal(false);
  createEffect(() => {
    props.text;
    props.markup;
    whole.set((props.charsPerSecond ?? 0) <= 0);
  });
  const press = (e: UiEvent) => {
    if (!whole()) whole.set(true);
    else props.onAdvance?.(e);
  };
  const line = (align: string) => (
    <View live="polite" class="flex-col">
      <RichText
        text={props.text}
        attributes={props.attributes}
        markup={props.markup}
        charsPerSecond={props.charsPerSecond}
        skipReveal={whole()}
        onRevealComplete={() => whole.set(true)}
        class={`${align} text-fg ${props.textClass ?? (short() ? "text-base leading-snug" : "text-2xl leading-snug")}`}
      />
    </View>
  );
  // The key that advances keeps its room while the line types, so the line does not jump when it shows.
  const key = () => (
    <View class="h-6 flex-none items-center justify-center">
      <Show when={props.advance !== undefined && whole()}>
        <InputGlyph action={props.advance} size="sm" class="animate-pulse" />
      </Show>
    </View>
  );
  // An auto margin on the start side, which follows the writing direction where `self-end` keeps to the right.
  const replies = () => <View class={`ms-auto max-w-full flex-col ${narrow() ? "w-full px-4 gap-y-1" : short() ? "w-[52%] me-[2%] gap-y-1" : "w-[42%] min-w-96 me-[4%] gap-y-3"}`}>{props.children}</View>;

  if (props.form === "plate") {
    return (
      <View role="group" label={props.speaker} class={`absolute inset-x-0 bottom-0 flex-col pb-6 pointer-events-none ${props.class ?? ""}`}>
        {replies()}
        <View class={`relative self-center max-w-full mt-12 pointer-events-auto ${narrow() ? "w-full" : "w-[76%] min-w-96"}`} onPress={press}>
          <View class="absolute inset-0 bg-shade/80 backdrop-blur-md border-t-2 border-accent-ink/80 mask-[linear-gradient(90deg,transparent,black_12%,black_88%,transparent)]" />
          <View class="relative flex-row items-end gap-x-6 px-[12%] pt-7 pb-4 min-h-32">
            <Show when={props.portrait}>
              <Image src={props.portrait ?? ""} class="-mt-24 size-40 flex-none object-cover corner-cut rounded-3xl border-2 border-accent-ink/80 shadow-overlay" />
            </Show>
            <View class="flex-1 min-w-0 self-stretch flex-col">
              <Show when={props.speaker}>
                <View class="-mt-11 mb-4 self-start px-7 py-2 clip-slant bg-accent shadow-plate">
                  <Text class={`text-trim text-shadow-none ${props.speakerClass ?? "text-base font-bold uppercase tracking-widest text-accent-fg"}`}>{props.speaker}</Text>
                </View>
              </Show>
              {line("text-start")}
            </View>
            {key()}
          </View>
        </View>
      </View>
    );
  }
  return (
    <View
      role="group"
      label={props.speaker}
      class={`absolute inset-x-0 bottom-0 flex-col ${short() ? "pt-10 pb-2" : "pt-28 pb-8"} bg-gradient-to-t from-shade/85 via-shade/45 to-transparent pointer-events-none ${props.class ?? ""}`}
    >
      {replies()}
      <View class={`self-center w-full max-w-4xl px-8 flex-col items-center pointer-events-auto ${short() ? "mt-3 gap-y-1" : "mt-10 gap-y-2"}`} onPress={press}>
        <Show when={props.speaker}>
          <View class={`flex-row items-center max-w-full ${narrow() ? "gap-x-2" : "gap-x-4"}`}>
            <View class={`${narrow() ? "w-8" : "w-20"} h-px bg-gradient-to-l from-accent-ink/80 to-transparent`} />
            <Show when={props.portrait}>
              <Image src={props.portrait ?? ""} class="size-10 flex-none rounded-full object-cover border border-accent-ink/70" />
            </Show>
            <Text class={props.speakerClass ?? "text-lg font-semibold tracking-wider text-accent-ink"}>{props.speaker}</Text>
            <View class={`${narrow() ? "w-8" : "w-20"} h-px bg-gradient-to-r from-accent-ink/80 to-transparent`} />
          </View>
        </Show>
        {line("text-center")}
        {key()}
      </View>
    </View>
  );
}
