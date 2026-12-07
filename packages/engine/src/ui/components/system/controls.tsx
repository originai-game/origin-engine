import { For, Icon, Scroll, Show, Text, View, apiEvent, createSignal, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "../../controls/input-glyph";
import { KeybindCapture } from "../../controls/keybind-capture";
import { RowCursor } from "../../controls/row-cursor";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
import { HintBar } from "../../controls/hint-bar";
import { Panel } from "../../controls/panel";
import { ScreenStage } from "../../layout/screen-stage";
import "./controls.en.strings.ts";

export interface ControlsBinding {
  /** The input action's name (jump, interact): the one a press on its cells captures a new binding for. */
  id: string;
  /** The action as a player reads it (Jump). */
  label: string;
  /** The group it is listed under (Movement, Combat); empty lists it under All only. */
  category?: string;
  /** The keyboard or mouse binding's words (Space, E, LMB); empty: the action's live keyboard or mouse glyph, or Unbound when it has none there. */
  key?: string;
  /** The gamepad binding's words (A, RB); empty: the action's live gamepad glyph, or Unbound when it has no gamepad binding. */
  pad?: string;
  /** The binding is fixed (pause, the menu key): shown with a lock, its cells disabled; default false. */
  locked?: boolean;
  /** Another action uses the same input: the row is marked in red with a conflict line, the game decides what that means; default false. */
  conflict?: boolean;
}

export type ControlsDevice = "key" | "pad";

export interface ControlsPanelProps {
  /** Classes after the panel's own. */
  class?: string | undefined;
  /** Render the controls panel directly without a full-screen `ScreenStage` wrapper, for embedding inside a custom screen or tabbed container; default false. */
  embedded?: boolean | undefined;
  /** The bindings, in the order the game lists them; their categories, in first-seen order, become the tabs. Empty or absent: an empty state. */
  bindings?: ReadonlyArray<ControlsBinding> | undefined;
  /** The category shown; empty shows all. The game owns it (each `onCategory` writes it back). */
  category?: string | undefined;
  /** The binding waiting for an input, as `id:key` or `id:pad`: that cell reads Press a key and its row says it is listening; empty or absent: none. */
  listening?: string | undefined;
  /** Hide the gamepad column (a keyboard-only game); default false. */
  hidePad?: boolean | undefined;
  /** Fires after a cell's `KeybindCapture` has applied the new binding itself through `og.input` (a conflict first asks Swap or Replace), with the action's id and the cell's device; the game only writes `key`/`pad` back. */
  onRebind?: ((e: UiEvent, id: string, device: ControlsDevice) => void) | undefined;
  /** Fires after the hold-to-clear button has cleared that slot itself through `og.input`, with the action's id and device. The button stands beside each bound, unlocked cell of the row the cursor is in, while that cell is not listening. Absent: no clear button. */
  onClear?: ((e: UiEvent, id: string, device: ControlsDevice) => void) | undefined;
  /** Fires when a category tab is picked or `tabPrev`/`tabNext` steps (wrapping through All), with the category; "" is All. */
  onCategory?: ((e: UiEvent, category: string) => void) | undefined;
  /** Fires on the Reset hint or the `details` action: the game restores its default bindings. Absent: no hint. */
  onReset?: ((e: UiEvent) => void) | undefined;
  /** Fires on the Back hint or the `back` action. */
  onBack?: ((e: UiEvent) => void) | undefined;
}

/**
 * Lets the player see and rebind every action's keyboard and gamepad input,
 * group by group: given the bindings, the category shown and the cell listening.
 * The control rebinding screen: every action as a row on the stage with its
 * keyboard and gamepad bindings as keycaps under their device's heading,
 * the cursor's bar behind the row the focus is in, a conflict marked in red
 * on its row, the cell waiting for an input pulsing in the accent, and the
 * categories as tabs the shoulder buttons step (`tabPrev`, `tabNext`).
 * One window: the categories as its strip's tabs, the rows in its body
 * with rules between. Reset and Back are the foot band's hints. Pressing a cell captures the
 * next input of its device for that action through `og.input`, and the
 * cell's `KeybindCapture` applies it to the engine itself (a conflict asks
 * Swap, Replace or Cancel first); `onRebind` fires after, and the game
 * only writes the binding's words back. A cell with no words shows the
 * action's live binding on that cell's device, or Unbound.
 *
 * Also known as: key bindings, rebind keys, remap controls, input mapping, keybinds, button mapping, control scheme.
 */
export function ControlsPanel(props: ControlsPanelProps) {
  const world = useWorld();
  const categories = () => {
    const seen: string[] = [];
    for (const b of props.bindings ?? []) if (b.category && !seen.includes(b.category)) seen.push(b.category);
    return seen;
  };
  const rows = () => (props.bindings ?? []).filter((b) => !props.category || b.category === props.category);
  const ALL_TAB = "__all__";
  const stepCategory = (e: UiEvent, delta: number) => {
    const all = ["", ...categories()];
    const i = Math.max(0, all.indexOf(props.category ?? ""));
    props.onCategory?.(e, all[(i + delta + all.length) % all.length]!);
  };
  // The row the focus is in: the cursor's.
  const at = createSignal("");
  const cell = (b: ControlsBinding, device: ControlsDevice) => {
    const value = () => (device === "key" ? b.key : b.pad) ?? "";
    const listening = () => props.listening === `${b.id}:${device}`;
    return (
      <View class={`relative flex-row items-center justify-center w-4xl @max-reflow/controls-body:w-auto ${packClass("Controls", "cell")}`} data-listening={listening()}>
        <KeybindCapture
          action={b.id}
          slot={device === "key" ? 0 : 1}
          accept={device === "key" ? "keyboardMouse" : "gamepad"}
          label={t("screen.controls.rebind", {
            action: b.label,
            device: device === "key" ? t("screen.controls.keyboard") : t("screen.controls.gamepad"),
          })}
          keyLabel={value() || undefined}
          disabled={b.locked === true}
          allowUnbind={Boolean(props.onClear) && Boolean(value()) && !b.locked && at() === b.id}
          previewState={listening() ? "listening" : undefined}
          onRebind={(_control, _conflicts, e) => props.onRebind?.(e!, b.id, device)}
          onUnbind={(e) => props.onClear?.(e!, b.id, device)}
        />
      </View>
    );
  };
  const device = (icon: string, name: string) => (
    <View class={`w-4xl @max-reflow/controls-body:w-xxl flex-row items-center justify-center gap-sm ${packClass("Controls", "device")}`}>
      <Icon class="size-icon" name={icon} />
      <Text class="@max-reflow/controls-body:hidden">{name}</Text>
    </View>
  );
  const panel = () => (
      <Panel
        class="@Layout.fill w-full min-h-0"
        title={t("screen.controls.title")}
        icon="gamepad"
        strip={
          categories().length > 0
            ? () => (
                <View class="flex-row items-center gap-x-sm w-full">
                  <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabPrev" size="md" />
                  <View class="@Layout.fill min-w-0">
                    <Tabs
                      scrollable
                      bumpers={false}
                      class="border-b-0 gap-x-xs"
                      label={t("screen.controls.title")}
                      value={props.category || ALL_TAB}
                      onValueChange={(v, d) => props.onCategory?.(d.event ?? apiEvent(world, "select"), v === ALL_TAB ? "" : v)}
                    >
                      <Tab class="@Layout.content" value={ALL_TAB}><Text class="whitespace-nowrap">{t("screen.controls.all")}</Text></Tab>
                      <For each={categories()}>
                        {(c) => <Tab class="@Layout.content" value={c()}><Text class="whitespace-nowrap">{c()}</Text></Tab>}
                      </For>
                    </Tabs>
                  </View>
                  <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabNext" size="md" />
                </View>
              )
            : undefined
        }
        footer={() => (
          <HintBar
            class="ms-auto"
            hints={[
              { action: "confirm", label: t("screen.controls.change") },
              { action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) },
              ...(categories().length > 0 ? [{ action: "tabNext", label: t("screen.controls.group") }] : []),
              ...(props.onReset ? [{ action: "details", label: t("screen.controls.reset"), onPress: (e: UiEvent) => props.onReset?.(e) }] : []),
            ]}
          />
        )}
        bodyClass="gap-y-xs"
      >
        <View class="@Layout.content flex-row items-end gap-x-lg px-md">
          <View class="@Layout.fill" />
          {device("key", t("screen.controls.keyboard"))}
          <Show when={!props.hidePad}>{device("gamepad", t("screen.controls.gamepad"))}</Show>
        </View>
        <Scroll class="@Layout.fill mask-scroll-y p-0">
          <View class={`gap-y-0 ${packClass("List", "cascade")}`} focusGroup="stop">
            <Show
              when={rows().length > 0}
              fallback={<EmptyState icon="gear" title={t("screen.controls.none")} />}
            >
              <For each={rows()} key={(b) => b.id}>
                {(b, i) => (
                  <View class="flex-col w-full">
                    <Show when={i() > 0}>
                      <View class={`mx-md @Surface.hairline`} />
                    </Show>
                    <View
                      class={`relative group/row flex-row items-center gap-x-lg min-h-row py-xs px-md ${packClass("Controls", "row")} ${packClass("List", "item")}`}
                      focusCursor
                      data-current={at() === b().id}
                      data-conflict={b().conflict === true}
                      data-listening={props.listening?.startsWith(`${b().id}:`) === true}
                      data-locked={b().locked === true}
                      onFocus={() => at.set(b().id)}
                      onPointerEnter={() => at.set(b().id)}
                    >
                      <RowCursor when={at() === b().id} danger={b().conflict === true} />
                      <View class="relative @Layout.fill min-w-0 flex-col gap-xxs">
                        <View class="flex-row items-center gap-x-sm">
                          <Text class={`truncate ${packClass("Settings", "label")} ${packClass("Controls", "action")}`}>{b().label}</Text>
                          <Show when={b().locked}>
                            <Icon class={`@Layout.content size-icon-sm ${packClass("Controls", "lock")}`} name="lock" />
                          </Show>
                        </View>
                        <Show when={b().conflict}>
                          <View class={`flex-row items-center gap-xs ${packClass("Controls", "conflict")}`}>
                            <Icon class="size-icon-sm" name="info" />
                            <Text>{t("screen.controls.conflict")}</Text>
                          </View>
                        </Show>
                        <Show when={props.listening?.startsWith(`${b().id}:`)}>
                          <Text class={packClass("Controls", "listening")}>{t("screen.controls.listening")}</Text>
                        </Show>
                      </View>
                      {cell(b(), "key")}
                      <Show when={!props.hidePad}>{cell(b(), "pad")}</Show>
                    </View>
                  </View>
                )}
              </For>
            </Show>
          </View>
        </Scroll>
      </Panel>
  );

  const actionMap = {
    back: (e: UiEvent) => props.onBack?.(e),
    details: (e: UiEvent) => props.onReset?.(e),
    tabPrev: (e: UiEvent) => stepCategory(e, -1),
    tabNext: (e: UiEvent) => stepCategory(e, 1),
  };

  return (
    <Show
      when={!props.embedded}
      fallback={
        <View class={`@container/controls-stage @container/controls-body @Layout.fill w-full min-h-0 ${props.class ?? ""}`} onAction={actionMap}>
          {panel()}
        </View>
      }
    >
      <ScreenStage
        stageClass="@container/controls-stage"
        screen="controls"
        measure="xl"
        veil="full"
        class={props.class}
        mainClass="@container/controls-body @Layout.fill"
        onAction={actionMap}
      >
        {panel()}
      </ScreenStage>
    </Show>
  );
}

const press = () => {};

export const ground = "screen";

export const fixtures: Record<string, Partial<ControlsPanelProps>> = {
  default: {
    bindings: [
      { id: "forward", label: "Move forward", category: "Movement", key: "W", pad: "LS" },
      { id: "jump", label: "Jump", category: "Movement", key: "Space", pad: "A" },
      { id: "sprint", label: "Sprint", category: "Movement", key: "Shift", pad: "LS", conflict: true },
      { id: "attack", label: "Attack", category: "Combat", key: "LMB", pad: "RT" },
      { id: "block", label: "Block", category: "Combat", key: "RMB", pad: "LT" },
      { id: "interact", label: "Interact", category: "General", key: "E", pad: "X" },
      { id: "map", label: "Map", category: "General", key: "", pad: "" },
      { id: "inventory", label: "Inventory", category: "General", key: "I", pad: "Back" },
      { id: "ability", label: "Use ability", category: "Combat", key: "Q", pad: "LS", conflict: true },
      { id: "pause", label: "Pause", category: "General", key: "Esc", pad: "Start", locked: true },
    ],
    listening: "block:key",
    onRebind: press,
    onClear: press,
    onCategory: press,
    onReset: press,
    onBack: press,
  },
  keyboard: { hidePad: true, bindings: [{ id: "jump", label: "Jump", category: "Movement", key: "Space" }], onBack: press },
  empty: { bindings: [], onBack: press },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Rebind", back: "Back", details: "Reset", tabPrev: "Previous group", tabNext: "Next group" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "controls", layer: "menu", focus: "", under: "dim", input: "menu", pause: true, capture: true, remember: true, back: "pop" } as const;
