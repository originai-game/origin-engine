import type { TextSpan } from "@origingame/engine";
import { For, Show, Text, View, useDrives, useViewport, usePart, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { Pressable } from "./pressable";
import { RichText } from "./rich-text";

/** One reply of a `ChoiceList`: the fields of a `ChoiceView` it draws. */
export interface DialogueChoice {
  /** What `onChoose` is given (`ChoiceView.index`). */
  index: number;
  /** Its words, in the player's language. */
  text: string;
  /** Its attributes (`ChoiceView.spans`): its emphasis, bold and tones are drawn. */
  spans?: readonly TextSpan[] | undefined;
  /** It can be chosen now; a disabled reply is drawn pale, with its `reason`, and takes no press. Default true. */
  enabled?: boolean | undefined;
  /** Why it is disabled, in the player's language. */
  reason?: string | undefined;
  /** Chosen before in this conversation: drawn muted. */
  visited?: boolean | undefined;
  /** The game's word for what it does (`trade`, `lie`), for `kindLabel`. */
  kind?: string | undefined;
}

export interface ChoiceListProps {
  /** The replies, as `og.story.view` or `og.flow.view` answers them; nothing draws without any. */
  choices: readonly DialogueChoice[] | undefined;
  /** Runs when the player picks a reply, with its `index`. */
  onChoose: (index: number, e: UiEvent) => void;
  /** The input actions that pick the rows in order, each drawn as its key before its row (`["choice1", "choice2"]`). A row whose action has no binding on the device in use (a number key, with a gamepad in hand) shows its number instead; a row past them, or every row without them, has no key and shows none. */
  actions?: readonly string[] | undefined;
  /** The word before a row's words for its `kind` (`(kind) => t(`reply.${kind}`)`); none without it, or where it answers nothing. */
  kindLabel?: ((kind: string) => string | undefined) | undefined;
  /** The share of the choice timer left, 0 to 1 (`timer.ticksLeft / timer.ticksTotal`): a line draining over the rows; none without it. */
  timeLeft?: number | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** The skin's part it is drawn with (default `choice`): its class and frame are a reply's strip, with a frame for each state, `data-visited` once taken; its pieces are `text`, `reason`, `kind` and one for a kind of the game's own (`kind-lie`), `timer`, `time` and `time-short`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element (where it stands and how wide; it fills the room `DialogueBox` gives its children). */
  class?: string | undefined;
}

/**
 * The replies a conversation offers, as games show them: a stack of slim
 * strips, each starting at the key that picks it when it has one (`actions`). The strip
 * under the pointer or the focus lights up; a reply that cannot be chosen is
 * pale and says why. The rows take the pointer, the keyboard and the
 * gamepad; the first that can be chosen has the focus. Give it to a
 * `DialogueBox` as its child, or stand it anywhere:
 *
 * ```tsx
 * const line = useRead((world) => og.story.view(world, conversation(world)));
 * <ChoiceList
 *   choices={line()?.choices}
 *   actions={["choice1", "choice2", "choice3"]}
 *   timeLeft={line()?.timer ? line()!.timer!.ticksLeft / line()!.timer!.ticksTotal : undefined}
 *   onChoose={(index) => og.input.intent(world, Choose, { index })}
 * />
 * ```
 *
 * Also known as: dialogue choices, dialogue options, reply list, response list, choice menu, branching choices, visual novel choices, dialogue wheel
 */
export function ChoiceList(props: ChoiceListProps): UiChild {
  const look = usePart("choice", () => props.part);
  const viewport = useViewport();
  const compact = () => viewport().height < 550 || viewport().width < 600;
  const rows = () => props.choices ?? [];
  const first = () => rows().find((c) => c.enabled !== false)?.index;
  const left = () => Math.min(Math.max(props.timeLeft ?? 0, 0), 1);
  return (
    <Show when={rows().length > 0}>
      <View role="menu" label={props.label} focusGroup="wrap" class={`w-full flex-col gap-y-2 pointer-events-auto ${props.class ?? ""}`}>
        <Show when={props.timeLeft !== undefined}>
          <View role="progressbar" valueText={`${Math.round(left() * 100)}%`} class={`h-0.5 w-full mb-1 ${look().piece("timer")}`}>
            <View class={`h-full ${look().piece(left() < 0.25 ? "time-short" : "time")}`} style={{ width: `${left() * 100}%` }} />
          </View>
        </Show>
        <For each={rows()} key={(c) => String(c.index)}>
          {(c, at) => {
            useDrives(() => props.actions?.[at()]);
            return <Pressable
              id={`choice-${c().index}`}
              label={c().text}
              description={c().enabled === false ? c().reason : undefined}
              disabled={c().enabled === false}
              autofocus={c().index === first()}
              data-visited={c().visited === true || undefined}
              onPress={(e) => props.onChoose(c().index, e)}
              part={props.part ?? "choice"}
              data-compact={compact() || undefined}
              class={`w-full flex-row items-center ${compact() ? "gap-x-2" : "gap-x-4"}`}
            >
              <Show when={props.actions?.[at()]}>
                <InputGlyph action={props.actions?.[at()]} keyLabel={String(at() + 1)} size="sm" part="key-badge" disabled={c().enabled === false} />
              </Show>
              <Show when={props.kindLabel?.(c().kind ?? "")}>
                <Text class={`flex-none text-trim ${look().piece("kind")} ${look().piece(`kind-${c().kind ?? ""}`)}`}>
                  {props.kindLabel?.(c().kind ?? "")}
                </Text>
              </Show>
              <View class="flex-1 min-w-0 flex-col">
                <RichText text={c().text} attributes={c().spans} class={`${compact() ? "text-sm" : "text-xl"} text-start ${look().piece("text")}`} />
                <Show when={c().enabled === false && c().reason}>
                  <Text class={`text-start ${look().piece("reason")}`}>{c().reason}</Text>
                </Show>
              </View>
            </Pressable>;
          }}
        </For>
      </View>
    </Show>
  );
}
