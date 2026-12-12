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
  /** Additional Tailwind utility classes applied to the band. */
  class?: string | undefined;
  /** Classes for the question, in place of its look (`text-2xl font-semibold tracking-wide text-fg-strong`). */
  questionClass?: string | undefined;
}

/**
 * A yes-or-no question asked over the scene: one line across a dimmed band,
 * with its two answers as input prompts under it. The confirm action answers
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
  const answer = "group/answer relative flex-row items-center gap-x-2.5 min-h-11 px-4 rounded-control overflow-hidden hover:bg-tint/10 active:bg-tint/15 transition duration-100";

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
              class="absolute inset-0 bg-shade/55 transition-opacity duration-150 ease-out starting:opacity-0 exit:opacity-0"
            />
            <View
              role="alertdialog"
              label={props.question}
              description={props.detail}
              sound="open"
              exitSound="close"
              class={`relative w-full flex-col items-center gap-y-3 px-8 py-9 bg-gradient-to-r from-shade/0 via-shade/92 to-shade/0 transition duration-200 ease-out starting:opacity-0 starting:scale-y-90 exit:opacity-0 ${props.class ?? ""}`}
            >
              <View class="absolute top-0 inset-x-0 h-px bg-gradient-to-r from-tint/0 via-tint/35 to-tint/0" />
              <View class="absolute bottom-0 inset-x-0 h-px bg-gradient-to-r from-tint/0 via-tint/35 to-tint/0" />
              <Text role="heading" level={2} class={`text-center text-shadow-sm ${props.questionClass ?? "text-2xl font-semibold tracking-wide text-fg-strong"}`}>
                {props.question}
              </Text>
              <Show when={props.detail}>
                <Text class="max-w-xl text-center text-sm leading-relaxed text-fg-muted">{props.detail}</Text>
              </Show>
              <View class="flex-row items-center justify-center gap-x-8 pt-3">
                <View
                  role="button"
                  agentId={props.id === undefined ? undefined : `${props.id}-confirm`}
                  label={props.confirmLabel ?? t("control.confirm.yes")}
                  hold={holds() ? props.hold : undefined}
                  holdAction={holds() ? "confirm" : undefined}
                  onHold={holds() ? (e) => held.set(Math.min(1, Math.max(0, Number(e.value) || 0)) % 1) : undefined}
                  onPress={confirm}
                  class={answer}
                >
                  <Show when={held() > 0}>
                    <View class={`absolute inset-0 origin-left rtl:origin-right pointer-events-none ${props.danger ? "bg-danger/25" : "bg-accent/25"}`} scaleX={held()} />
                  </Show>
                  <InputGlyph action="confirm" keyLabel="Enter" size="md" class="relative" />
                  <Text class={`relative text-base font-semibold tracking-wide text-trim ${props.danger ? "text-danger-soft" : "text-fg-strong"}`}>
                    {props.confirmLabel ?? t("control.confirm.yes")}
                  </Text>
                </View>
                <View
                  role="button"
                  agentId={props.id === undefined ? undefined : `${props.id}-cancel`}
                  label={props.cancelLabel ?? t("control.confirm.no")}
                  onPress={cancel}
                  class={answer}
                >
                  <InputGlyph action="back" keyLabel="Esc" size="md" />
                  <Text class="text-base font-medium tracking-wide text-trim text-fg-soft group-hover/answer:text-fg-strong">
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
