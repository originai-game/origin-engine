import { og, type BindingConflict, type CaptureAccept, type ConflictPolicy } from "@origingame/engine";
import { Icon, Show, Text, View, createEffect, createSignal, onCleanup, packClass, t, untrack, useClock, useWorld, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { InputGlyph } from "./input-glyph";
import "./keybind-capture.en.strings.ts";

const worldRevisions = new WeakMap<object, ReturnType<typeof createSignal<number>>>();

function bindingRevisionFor(world: object) {
  let rev = worldRevisions.get(world);
  if (!rev) {
    rev = createSignal(0);
    worldRevisions.set(world, rev);
  }
  return rev;
}

export type KeybindCaptureState = "idle" | "listening" | "conflict" | "unbound";

export interface KeybindCaptureProps {
  /** The input action name to rebind (e.g. `"jump"`, `"interact"`, `"attack"`). */
  action: string;
  /** Binding slot index (default `0`). */
  slot?: number | undefined;
  /** Optional composite part (`"up"`, `"down"`, `"left"`, `"right"`, `"negative"`, `"positive"`). */
  part?: string | undefined;
  /** Which devices capture accepts (default `"any"`). */
  accept?: CaptureAccept | undefined;
  /**
   * Automatic conflict resolution policy (`"swap"`, `"replace"`, `"allow"`).
   * When omitted, any detected conflict opens an inline Swap / Replace / Cancel prompt.
   */
  policy?: ConflictPolicy | undefined;
  /** Accessible label for the binding control (defaults to `action`). */
  label?: string | undefined;
  /** Optional static key cap text when previewing without a live action binding. */
  keyLabel?: string | undefined;
  /** Show a hold-to-unbind button beside the binding cap (default `true`). */
  allowUnbind?: boolean | undefined;
  /** Seconds to hold the unbind button before clearing the slot (default `0.8`). */
  unbindHold?: number | undefined;
  /** Auto-cancel listening timeout in ms (0: never). */
  timeoutMs?: number | undefined;
  disabled?: boolean | undefined;
  /** Optional gallery/preview state override (`"idle"`, `"listening"`, `"conflict"`, `"unbound"`). */
  previewState?: KeybindCaptureState | undefined;
  /** Optional conflict details used when `previewState === "conflict"`. */
  previewConflict?: { control: string; action: string } | undefined;
  /** Fires after a new binding is applied via `og.input.applyCapture`. */
  onRebind?: ((control: string, conflicts: readonly BindingConflict[], event?: UiEvent) => void) | undefined;
  /** Fires after hold-to-unbind clears the slot. */
  onUnbind?: ((event?: UiEvent) => void) | undefined;
  /** Fires when capture is cancelled (Escape, `pad.back`, timeout, or conflict cancel). */
  onCancel?: ((event?: UiEvent) => void) | undefined;
  class?: string | undefined;
}

/**
 * Commercial keybind capture control wrapping `og.input.startCapture` /
 * `og.input.capture` / `og.input.applyCapture`: supports active listening
 * state, Escape/`pad.back` cancellation, inline conflict Swap/Replace prompt,
 * and hold-to-unbind clearing.
 */
export function KeybindCapture(props: KeybindCaptureProps): UiChild {
  const world = useWorld();
  const clock = useClock();
  const bindingRevision = bindingRevisionFor(world as unknown as object);
  const listening = createSignal(false);
  const unboundLocal = createSignal(false);
  const conflictState = createSignal<{ control: string; conflicts: readonly BindingConflict[] } | null>(null);
  let triggerEvent: UiEvent | undefined;

  const stopListening = (cancelEngine: boolean) => {
    if (untrack(listening) && cancelEngine) {
      og.input.cancelCapture(world);
    }
    listening.set(false);
    triggerEvent = undefined;
  };

  onCleanup(() => {
    if (untrack(listening) || untrack(conflictState) !== null) {
      og.input.cancelCapture(world);
    }
  });

  createEffect(() => {
    if (!listening()) return;
    clock();
    const state = og.input.capture(world);
    if (state.done) {
      listening.set(false);
      if (state.conflicts.length > 0 && !props.policy) {
        conflictState.set({ control: state.control, conflicts: state.conflicts });
        return;
      }
      const res = og.input.applyCapture(world, props.policy ?? "refuse");
      if (res.ok && res.value.applied) {
        unboundLocal.set(false);
        bindingRevision.update((n) => n + 1);
        props.onRebind?.(state.control, state.conflicts, triggerEvent);
      } else {
        og.input.cancelCapture(world);
        props.onCancel?.(triggerEvent);
      }
      triggerEvent = undefined;
    } else if (state.cancelled) {
      listening.set(false);
      const ev = triggerEvent;
      triggerEvent = undefined;
      props.onCancel?.(ev);
    }
  });

  const beginCapture = (e: UiEvent) => {
    if (props.disabled) return;
    if (listening()) {
      stopListening(true);
      props.onCancel?.(e);
      return;
    }
    conflictState.set(null);
    const started = og.input.startCapture(world, {
      action: props.action,
      slot: props.slot ?? 0,
      part: props.part ?? "",
      accept: props.accept ?? "any",
      timeoutMs: props.timeoutMs ?? 0,
    });
    if (!started.ok) return;
    triggerEvent = e;
    listening.set(true);
  };

  const resolveConflict = (policy: ConflictPolicy | "cancel", e: UiEvent) => {
    const pending = conflictState();
    conflictState.set(null);
    if (policy === "cancel" || !pending) {
      og.input.cancelCapture(world);
      props.onCancel?.(e);
      return;
    }
    const res = og.input.applyCapture(world, policy);
    if (res.ok && res.value.applied) {
      unboundLocal.set(false);
      bindingRevision.update((n) => n + 1);
      props.onRebind?.(pending.control, pending.conflicts, e);
    } else {
      og.input.cancelCapture(world);
      props.onCancel?.(e);
    }
  };

  const unbindSlot = (e: UiEvent) => {
    if (props.disabled) return;
    stopListening(true);
    conflictState.set(null);
    const res = og.input.rebind(world, {
      action: props.action,
      slot: props.slot ?? 0,
      part: props.part ?? "",
      binding: {},
    });
    if (res.ok) {
      unboundLocal.set(true);
      bindingRevision.update((n) => n + 1);
      props.onUnbind?.(e);
    }
  };

  const mode = (): KeybindCaptureState => {
    if (props.previewState) return props.previewState;
    if (listening()) return "listening";
    if (conflictState() !== null) return "conflict";
    if (unboundLocal()) return "unbound";
    return "idle";
  };

  const activeConflict = () => {
    const live = conflictState();
    if (live) {
      const first = live.conflicts[0];
      const glyph = og.input.controlGlyph(live.control);
      return {
        control: glyph?.text ?? live.control,
        action: first?.action ?? t("control.keybindCapture.anotherAction"),
      };
    }
    return props.previewConflict ?? { control: "C", action: "Crouch" };
  };

  const boundGlyph = () => {
    if (props.keyLabel) return props.keyLabel;
    bindingRevision();
    const g = og.input.glyph(world, props.action);
    return g ? g.text : "";
  };

  return (
    <View
      class={`flex-col gap-xs @Layout.content ${props.class ?? ""}`}
      data-state={mode()}
    >
      <View class="flex-row items-center gap-xs">
        <Show
          when={mode() === "listening"}
          fallback={
            <Button
              variant={mode() === "conflict" ? "warning" : "outline"}
              size="sm"
              disabled={props.disabled}
              label={props.label ?? props.action}
              class="min-w-action justify-center"
              onPress={beginCapture}
            >
              <Show
                when={mode() !== "unbound" && boundGlyph() !== ""}
                fallback={<Text class="text-xs font-medium text-fg-subtle uppercase tracking-wider">{t("control.keybindCapture.unbound")}</Text>}
              >
                <Show
                  when={props.keyLabel}
                  fallback={<InputGlyph action={props.action} size="sm" />}
                >
                  <InputGlyph keyLabel={props.keyLabel} size="sm" />
                </Show>
              </Show>
            </Button>
          }
        >
          <Button
            variant="primary"
            size="sm"
            label={t("control.keybindCapture.listeningLabel", { action: props.label ?? props.action })}
            class="min-w-action"
            onPress={(e) => {
              stopListening(true);
              props.onCancel?.(e);
            }}
          >
            <View class="size-dot rounded-capsule bg-accent-fill-fg shrink-0 animate-pulse" />
            <Text class="text-xs font-bold whitespace-nowrap">{t("control.keybindCapture.pressAnyKey")}</Text>
            <Text class="text-2xs font-semibold whitespace-nowrap">{t("control.keybindCapture.esc")}</Text>
          </Button>
        </Show>

        <Show when={props.allowUnbind !== false && mode() === "idle" && !props.disabled}>
          <Button
            variant="ghost-faint"
            size="sm"
            hold={props.unbindHold ?? 0.8}
            leadingIcon="close"
            label={t("control.keybindCapture.holdToUnbind", { action: props.label ?? props.action })}
            onPress={unbindSlot}
          >
            <Text class="text-xs">{t("control.keybindCapture.clear")}</Text>
          </Button>
        </Show>
      </View>

      <Show when={mode() === "conflict"}>
        <View class={`flex-row flex-wrap items-center gap-sm px-sm py-xs rounded-control bg-warn-surface inset-ring-hairline inset-ring-warn-border ${packClass("Well", "frame")}`}>
          <View class="flex-row items-center gap-xs grow min-w-0">
            <Icon name="warning" class="size-icon-sm shrink-0 text-warn" />
            <Text class="text-xs text-fg truncate">
              {t("control.keybindCapture.conflictMessage", {
                control: activeConflict().control,
                action: activeConflict().action,
              })}
            </Text>
          </View>
          <View class="flex-row items-center gap-xs shrink-0">
            <Button size="sm" variant="primary" onPress={(e) => resolveConflict("swap", e)}>
              {t("control.keybindCapture.swap")}
            </Button>
            <Button size="sm" variant="ghost-muted" onPress={(e) => resolveConflict("replace", e)}>
              {t("control.keybindCapture.replace")}
            </Button>
            <Button size="sm" variant="ghost-faint" onPress={(e) => resolveConflict("cancel", e)}>
              {t("control.keybindCapture.cancel")}
            </Button>
          </View>
        </View>
      </Show>
    </View>
  );
}

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<KeybindCaptureProps>> = {
  default: { action: "jump", label: "Jump", keyLabel: "Space" },
  listening: { action: "interact", label: "Interact", previewState: "listening" },
  conflict: {
    action: "jump",
    label: "Jump",
    keyLabel: "C",
    previewState: "conflict",
    previewConflict: { control: "C", action: "Crouch" },
  },
  unbound: { action: "emote", label: "Emote", previewState: "unbound" },
};
