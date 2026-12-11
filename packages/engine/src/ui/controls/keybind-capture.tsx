import {
  Show,
  Text,
  View,
  createSignal,
  untrack,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";

let captureNonce = 0;

/** Props accepted by `KeybindCapture`. */
export interface KeybindCaptureProps {
  /** Controlled key or control code currently bound (e.g. `"KeyE"`, `"Space"`). */
  value?: string | undefined;
  /** Initial bound key code when uncontrolled. */
  defaultValue?: string | undefined;
  /** Optional input action name used to display the active device glyph via `InputGlyph`. */
  action?: string | undefined;
  /** Placeholder text shown when unbound (default `"Unbound"`). */
  placeholder?: string | undefined;
  /** Prompt text shown while actively listening for the next key press (default `"Press a key…"`). */
  listeningLabel?: string | undefined;
  /** Allows clearing the binding with Backspace or Delete while armed (default `true`). */
  clearable?: boolean | undefined;
  /** Disables arming and capturing new bindings. */
  disabled?: boolean | undefined;
  /** Fired when a new key binding is captured or cleared (`""`). */
  onCapture?: ((key: string, event?: UiEvent) => void) | undefined;
  /** Fired whenever the bound value changes. */
  onValueChange?: ((key: string, event?: UiEvent) => void) | undefined;
  /** Fired when listening state starts or ends. */
  onListeningChange?: ((listening: boolean) => void) | undefined;
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Additional Tailwind classes applied to the interactive capture button. */
  buttonClass?: string | undefined;
  /** Additional Tailwind classes applied to the key label or listening prompt text. */
  labelClass?: string | undefined;
}

function formatKeyCode(code: string): string {
  if (!code) return "";
  if (code.startsWith("Key") && code.length === 4) return code.slice(3);
  if (code.startsWith("Digit") && code.length === 6) return code.slice(5);
  if (code.startsWith("Arrow")) return code.slice(5);
  return code;
}

/**
 * Interactive keybinding capture control: activates on press, traps focus to record the next key press, cancels on Escape.
 *
 * Also known as: rebind key, remap controls, key binding row, controls screen
 */
export function KeybindCapture(props: KeybindCaptureProps): UiChild {
  const internal = createSignal(untrack(() => props.value ?? props.defaultValue ?? ""));
  const listening = createSignal(false);
  const focusAsk = createSignal<string | undefined>(undefined);

  const disabled = () => props.disabled === true;
  const currentValue = () => (props.value !== undefined ? props.value : internal());

  const setListening = (next: boolean) => {
    if (untrack(listening) === next) return;
    listening.set(next);
    if (next) focusAsk.set(`kb-${++captureNonce}`);
    props.onListeningChange?.(next);
  };

  const commit = (key: string, event?: UiEvent) => {
    if (props.value === undefined) internal.set(key);
    props.onCapture?.(key, event);
    props.onValueChange?.(key, event);
    setListening(false);
  };

  const handleKey = (e: UiEvent) => {
    if (!listening() || disabled()) return;
    if (e.key === "Escape") {
      setListening(false);
      return;
    }
    if ((e.key === "Backspace" || e.key === "Delete") && props.clearable !== false) {
      commit("", e);
      return;
    }
    if (e.key) {
      commit(e.key, e);
    }
  };

  return (
    <View
      agentId={props.id}
      agentActions="capture clear cancel"
      onAgent={(e) => {
        if (disabled()) return;
        if (e.key === "capture") {
          if (e.value) commit(e.value, e);
          else setListening(true);
        } else if (e.key === "clear") {
          commit("", e);
        } else if (e.key === "cancel") {
          setListening(false);
        }
      }}
      class={`flex-none ${props.class ?? ""}`}
    >
      <View
        role="button"
        tabIndex={disabled() ? undefined : 0}
        disabled={disabled() || undefined}
        label={props.label}
        valueText={listening() ? (props.listeningLabel ?? "Press a key…") : currentValue() || (props.placeholder ?? "Unbound")}
        modal={listening()}
        focusGroup={listening() ? "stop" : undefined}
        autofocus={listening() ? focusAsk() : undefined}
        data-listening={listening() || undefined}
        onPress={
          disabled() || listening()
            ? undefined
            : () => {
                setListening(true);
              }
        }
        onKey={listening() ? handleKey : undefined}
        onBlur={() => {
          if (listening()) setListening(false);
        }}
        class={`flex-row items-center justify-center gap-2 min-h-9 min-w-28 px-3 py-1.5 rounded-control bg-layer-2/85 border border-tint/15 surface-rim shadow-plate text-sm text-fg hover:border-tint/30 data-listening:border-tint/75 data-listening:bg-tint/12 disabled:opacity-40 focus-visible:outline-2 focus-visible:outline-focus/75 transition duration-100 ${props.buttonClass ?? ""}`}
      >
        <Show
          when={!listening()}
          fallback={
            <Text live="polite" class={`text-xs font-medium tracking-wide text-fg animate-pulse ${props.labelClass ?? ""}`}>
              {props.listeningLabel ?? "Press a key…"}
            </Text>
          }
        >
          <Show
            when={props.action || currentValue()}
            fallback={
              <Text class={`text-xs text-fg-subtle ${props.labelClass ?? ""}`}>
                {props.placeholder ?? "Unbound"}
              </Text>
            }
          >
            <InputGlyph
              action={props.action}
              keyLabel={formatKeyCode(currentValue())}
              size="sm"
            />
          </Show>
        </Show>
      </View>
    </View>
  );
}
