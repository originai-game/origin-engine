import {
  Portal,
  Show,
  Text,
  View,
  apiEvent,
  createFocusTrap,
  createSignal,
  t,
  useWorld,
  type UiChild,
  type UiEvent,
  usePart,
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import "./confirm.en.strings.ts";

/** Props accepted by `Confirm`. */
export interface ConfirmProps {
  /** Whether the question is asked now: the band shows, holds the focus and dims the scene. */
  open: boolean;
  /** The question, one line in the player's language (`t("quit.ask")`). */
  question: string;
  /** What a yes costs or does, under the question (`t("quit.about")`). */
  detail?: string | undefined;
  /** The yes answer's words (default `Confirm`). */
  confirmLabel?: string | undefined;
  /** The no answer's words (default `Cancel`). */
  cancelLabel?: string | undefined;
  /** A yes loses something (progress, a save, an item): its words read in the danger colour. */
  danger?: boolean | undefined;
  /** Seconds the yes key or press must be held before it counts; a yes that cannot be undone asks for it. */
  hold?: number | undefined;
  /** The player said yes: the confirm action (Enter, the pad's A), a press on the yes answer, or its hold run out. */
  onConfirm?: ((e: UiEvent) => void) | undefined;
  /** The player said no: the back action (Escape, the pad's B), a press on the no answer or outside the band. */
  onCancel?: ((e: UiEvent) => void) | undefined;
  /** Stable agent/probe identifier (`agentId`); the answers are `<id>-confirm` and `<id>-cancel`. */
  id?: string | undefined;
  /** The skin's part it is drawn with (default `confirm`): its class and frame are the band; its pieces are `veil` (over the scene), `rule` (the band's two edges), `question` and `detail`. */
  part?: string | undefined;
  /** The part of its two answers (default `answer`): its class and frame are an answer's ground; its pieces are `yes`, `no`, `danger`, `hold` and `hold-danger`. */
  answerPart?: string | undefined;
  /** Additional Tailwind utility classes applied to the band. */
  class?: string | undefined;
}

/**
 * A yes-or-no question asked over the scene: one line and its two answers as
 * input prompts under it. The confirm action answers
 * yes and the back action no wherever the pointer is, so the caps beside the
 * answers are the keys that give them; they follow the device last used and
 * the player's rebinding. There is no window, title bar or close button.
 *
 * ```tsx
 * <Confirm
 *   open={quitting()}
 *   question={t("quit.ask")}
 *   detail={t("quit.about")}
 *   confirmLabel={t("quit.yes")}
 *   danger
 *   onConfirm={toTitle}
 *   onCancel={() => quitting.set(false)}
 * />
 * ```
 *
 * Also known as: confirm prompt, confirmation, yes no prompt, quit confirm, are you sure, alert, message box, modal, popup
 */
export function Confirm(props: ConfirmProps): UiChild {
  const look = usePart("confirm", () => props.part);
  const answer = usePart("answer", () => props.answerPart);
  const world = useWorld();
  const held = createSignal(0);
  const cancel = (e: UiEvent) => props.onCancel?.(e);
  const confirm = (e: UiEvent) => {
    held.set(0);
    props.onConfirm?.(e);
  };
  const trap = createFocusTrap({ active: () => props.open === true, onBack: cancel });
  const holds = () => (props.hold ?? 0) > 0;
  const onAgent = (e: UiEvent) => {
    if (e.key === "confirm") confirm(e ?? apiEvent(world, "confirm"));
    else if (e.key === "cancel") cancel(e ?? apiEvent(world, "cancel"));
  };

  return (
    <Show when={props.open}>
      {() => (
        <Portal layer="modal">
          <View
            {...trap.trapProps()}
            agentId={props.id}
            agentActions="confirm cancel"
            onAgent={onAgent}
            onAction={{ back: cancel, ...(holds() ? {} : { confirm }) }}
            class="absolute inset-0 flex-col items-center justify-center pointer-events-auto"
          >
            <View
              tabIndex={-1}
              onPress={cancel}
              class={`absolute inset-0 ${look().piece("veil")}`}
            />
            <View
              role="alertdialog"
              frame={look().frame}
              feedback={look().feedback}
              label={props.question}
              description={props.detail}
              sound="open"
              exitSound="close"
              class={`relative flex-col items-center gap-y-3 ${look().class} ${props.class ?? ""}`}
            >
              <View class={`absolute top-0 inset-x-0 ${look().piece("rule")}`} />
              <View class={`absolute bottom-0 inset-x-0 ${look().piece("rule")}`} />
              <Text role="heading" level={2} class={`text-center ${look().piece("question")}`}>
                {props.question}
              </Text>
              <Show when={props.detail}>
                <Text class={`max-w-xl text-center ${look().piece("detail")}`}>{props.detail}</Text>
              </Show>
              <View class="flex-row flex-wrap items-center justify-center gap-x-8 gap-y-3 pt-3">
                <View
                  role="button"
                  agentId={props.id === undefined ? undefined : `${props.id}-confirm`}
                  label={props.confirmLabel ?? t("control.confirm.yes")}
                  hold={holds() ? props.hold : undefined}
                  holdAction={holds() ? "confirm" : undefined}
                  onHold={holds() ? (e) => held.set(Math.min(1, Math.max(0, Number(e.value) || 0)) % 1) : undefined}
                  onPress={confirm}
                  frame={answer().frame}
                  class={`group/part relative flex-row items-center gap-x-2.5 min-h-11 overflow-hidden ${answer().class}`}
                >
                  <Show when={held() > 0}>
                    <View class={`absolute inset-0 origin-left rtl:origin-right pointer-events-none ${answer().piece(props.danger ? "hold-danger" : "hold")}`} scaleX={held()} />
                  </Show>
                  <InputGlyph action="confirm" keyLabel="Enter" shortcut size="md" class="relative" />
                  <Text class={`relative text-trim ${answer().piece(props.danger ? "danger" : "yes")}`}>
                    {props.confirmLabel ?? t("control.confirm.yes")}
                  </Text>
                </View>
                <View
                  role="button"
                  agentId={props.id === undefined ? undefined : `${props.id}-cancel`}
                  label={props.cancelLabel ?? t("control.confirm.no")}
                  onPress={cancel}
                  frame={answer().frame}
                  class={`group/part relative flex-row items-center gap-x-2.5 min-h-11 overflow-hidden ${answer().class}`}
                >
                  <InputGlyph action="back" keyLabel="Esc" shortcut size="md" />
                  <Text class={`text-trim ${answer().piece("no")}`}>
                    {props.cancelLabel ?? t("control.confirm.no")}
                  </Text>
                </View>
              </View>
            </View>
          </View>
        </Portal>
      )}
    </Show>
  );
}
