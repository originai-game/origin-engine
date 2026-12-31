import { og } from "@origingame/engine";
import { For, Show, Text, View, createSignal, t, usePart, useRead, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { KeybindCapture } from "./keybind-capture";
import { RowFocus, useMenuPage } from "./menu-page";
import "./binding-list.en.strings.ts";

/** One row of a `BindingList`: an input action and the control it is bound to. */
export interface BindingEntry {
  /** The input action (og.input.defineAction's `name`). */
  action: string;
  /** Its name in the player's language. */
  label: string;
  /** The control it is bound to now, as og.input names it (`"KeyS"`, `"Space"`); empty when unbound. */
  control: string;
  /** Shown, not changed: its control still counts when another row asks for it. */
  locked?: boolean | undefined;
  /** What the action does, for the page's side column. */
  description?: string | undefined;
}

/** Props accepted by `BindingList`. */
export interface BindingListProps {
  /** The actions and their controls, in the order shown. List every action of the action map, locking those the player may not change, so a clash with any of them is seen. */
  bindings: readonly BindingEntry[];
  /** The player gave `action` a new control (empty: cleared). `holder` is the listed action that has it already, when one has: the game refuses, swaps or replaces (og.input.rebind's policy). */
  onRebind?: ((action: string, control: string, holder: BindingEntry | undefined, e?: UiEvent) => void) | undefined;
  /** The player asked for the default controls back (og.input.resetBindings). Without it the list has no reset row. */
  onReset?: ((e: UiEvent) => void) | undefined;
  /** The reset row's words (default `Reset to defaults`). */
  resetLabel?: string | undefined;
  /** The reset row's agent/probe identifier (default `<id>-reset`). */
  resetId?: string | undefined;
  /** The prompt while a row waits for a key (default `Press a key…`). */
  listeningLabel?: string | undefined;
  /** Stable agent/probe identifier (`agentId`) of the list; each row's capture is `<id>-<action>`. */
  id?: string | undefined;
  /** The skin's part it is drawn with (default `row`), which `SettingRow` shares, `data-disabled` when it is locked: its pieces are `label`, `light`, `mark`, `clash-dot` and `clash` (a control another action holds). The key is the part `binding`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the list. */
  class?: string | undefined;
}

/**
 * A controls screen's list: one row an action, its name at the start and its
 * key at the end. Pressing a row waits for the next key; a key another listed
 * action holds raises a notice under the row naming that action, and stays
 * until the row's control changes or another row is tried. A last row puts
 * the defaults back.
 *
 * ```tsx
 * const bindings = useRead((world) => og.input.actions(world)
 *   .filter((a) => a.actionMap === "gameplay")
 *   .map((a) => ({ action: a.name, label: t(`action.${a.name}`), control: a.bindings[0]?.control ?? "" })));
 * <BindingList id="keys" bindings={bindings()} onRebind={(action, control) => request(world, "rebind", action, control)} onReset={() => request(world, "resetKeys")} />
 * ```
 *
 * Also known as: controls screen, key bindings, rebind list, remap controls, keybind settings, input settings
 */
export function BindingList(props: BindingListProps): UiChild {
  const look = usePart("row", () => props.part);
  const page = useMenuPage();
  const touch = useRead((world) => og.input.device(world) === "touch");
  const clash = createSignal<{ action: string; control: string; was: string; holder: string } | null>(null);
  const capture = (entry: BindingEntry, control: string, e?: UiEvent) => {
    const holder = control === "" ? undefined : props.bindings.find((b) => b.action !== entry.action && b.control === control);
    clash.set(holder ? { action: entry.action, control, was: entry.control, holder: holder.label } : null);
    props.onRebind?.(entry.action, control, holder, e);
  };
  // The notice stands while the row still has the control it had when it was refused.
  const refused = (entry: BindingEntry) => {
    const c = clash();
    return c !== null && c.action === entry.action && c.was === entry.control ? c : null;
  };
  const row = () => `group/part relative flex-none flex-row items-center gap-x-3 min-h-12 ps-5 pe-2 py-1 ${look().class}`;

  return (
    <View role="list" agentId={props.id} class={`flex-col gap-y-1 ${props.class ?? ""}`}>
      <For each={props.bindings} key={(b) => b.action}>
        {(b) => {
          const tell = () => page?.describe(() => ({ label: b().label, text: b().description }));
          return (
            <View role="listitem" class="flex-none flex-col">
              <View frame={look().frame} feedback={look().feedback} data-disabled={b().locked || undefined} class={row()} focusCursor onFocus={tell} onPointerEnter={tell}>
                <RowFocus look={look()} />
                <Text class={`flex-1 min-w-0 text-trim ${look().piece("label")}`}>{b().label}</Text>
                <Show
                  when={!b().locked}
                  fallback={<InputGlyph action={touch() ? undefined : b().action} keyLabel={b().control} size="sm" class="me-3" />}
                >
                  <KeybindCapture
                    id={props.id === undefined ? undefined : `${props.id}-${b().action}`}
                    label={b().label}
                    action={b().action}
                    value={b().control}
                    listeningLabel={props.listeningLabel}
                    onListeningChange={(on) => {
                      if (on) clash.set(null);
                    }}
                    onCapture={(control, e) => capture(b(), control, e)}
                  />
                </Show>
              </View>
              <Show when={refused(b())}>
                <View class="flex-row items-center gap-x-2 ps-5 pe-2 pb-2">
                  <View class={look().piece("clash-dot")} />
                  <Text live="assertive" class={look().piece("clash")}>
                    {t("control.bindings.clash", { holder: refused(b())?.holder ?? "" })}
                  </Text>
                </View>
              </Show>
            </View>
          );
        }}
      </For>
      <Show when={props.onReset}>
        <View
          role="button"
          tabIndex={0}
          agentId={props.resetId ?? (props.id === undefined ? undefined : `${props.id}-reset`)}
          label={props.resetLabel ?? t("control.bindings.reset")}
          onPress={(e) => {
            clash.set(null);
            props.onReset?.(e);
          }}
          frame={look().frame}
          feedback={look().feedback}
          class={`${row()} mt-2`}
        >
          <RowFocus look={look()} />
          <Text class={`flex-1 min-w-0 text-trim ${look().piece("label")}`}>
            {props.resetLabel ?? t("control.bindings.reset")}
          </Text>
        </View>
      </Show>
    </View>
  );
}
