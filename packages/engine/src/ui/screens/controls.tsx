import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { TextField } from "../controls/field";
import { KeybindCapture } from "../controls/keybind-capture";
import { Panel } from "../controls/panel";
import { Tab, Tabs } from "../controls/tabs";
import { EmptyState } from "../components/base/empty-state";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./controls.en.strings.ts";

export interface ControlsBinding {
  /** The action's stable id (jump, interact). */
  id: string;
  /** The action as a player reads it (Jump). */
  label: string;
  /** The group it is listed under (Movement, Combat); empty lists it under All only. */
  category?: string;
  /** The keyboard or mouse binding's words (Space, E, LMB); empty reads Unbound. */
  key?: string;
  /** The gamepad binding's words (A, RB); empty reads Unbound. */
  pad?: string;
  /** The binding is fixed (pause, the menu key): shown, not offered for rebinding. */
  locked?: boolean;
  /** Another action uses the same input: the row is marked, the game decides what that means. */
  conflict?: boolean;
}

export type ControlsDevice = "key" | "pad";

export interface ControlsScreenProps {
  /** Classes after the screen's own. */
  class?: string | undefined;
  /** The bindings, in the order the game lists them. */
  bindings?: ReadonlyArray<ControlsBinding> | undefined;
  /** The category shown; empty shows all. The game owns it (each `onCategory` writes it back). */
  category?: string | undefined;
  /** The search text; the screen lists the rows whose label contains it. */
  search?: string | undefined;
  /** The binding waiting for an input, as `id:key` or `id:pad`: that cell reads Press a key. */
  listening?: string | undefined;
  /** Hide the gamepad column (a keyboard-only game). */
  hidePad?: boolean | undefined;
  /** A cell was pressed: the game listens for the next input and writes the binding back. */
  onRebind?: ((e: UiEvent, id: string, device: ControlsDevice) => void) | undefined;
  /** Clear a binding (the clear button on the cell being rebound). */
  onClear?: ((e: UiEvent, id: string, device: ControlsDevice) => void) | undefined;
  onCategory?: ((e: UiEvent, category: string) => void) | undefined;
  onSearch?: ((e: UiEvent, text: string) => void) | undefined;
  /** Restore the game's default bindings. */
  onReset?: ((e: UiEvent) => void) | undefined;
  onBack?: ((e: UiEvent) => void) | undefined;
}

/**
 * The control rebinding screen: every action as a plate row with its
 * keyboard and gamepad bindings as keycap plates under device column
 * headers, a conflict marked in red on its row, the row waiting for an
 * input pulsing in the accent, a category bar and a search. Pressing a cell asks the game to
 * listen (`onRebind`); the game captures the next input, resolves any
 * conflict as it chooses and writes the binding back. The screen never
 * decides a binding.
 */
export function ControlsScreen(props: ControlsScreenProps) {
  const categories = () => {
    const seen: string[] = [];
    for (const b of props.bindings ?? []) if (b.category && !seen.includes(b.category)) seen.push(b.category);
    return seen;
  };
  const rows = () => {
    const query = (props.search ?? "").trim().toLowerCase();
    return (props.bindings ?? []).filter(
      (b) => (!props.category || b.category === props.category) && (!query || b.label.toLowerCase().includes(query)),
    );
  };
  const ALL_TAB = "__all__";
  const cell = (b: ControlsBinding, device: ControlsDevice) => {
    const value = () => (device === "key" ? b.key : b.pad) ?? "";
    const listening = () => props.listening === `${b.id}:${device}`;
    return (
      <View class={`flex-row items-center justify-center w-5xl @max-reflow/controls-body:w-auto ${packClass("Controls", "cell")}`} data-listening={listening()}>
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
          allowUnbind={Boolean(props.onClear) && Boolean(value()) && !b.locked && listening()}
          previewState={listening() ? "listening" : undefined}
          onRebind={(_control, _conflicts, e) => props.onRebind?.(e!, b.id, device)}
          onUnbind={(e) => props.onClear?.(e!, b.id, device)}
        />
      </View>
    );
  };
  return (
    <ScreenStage
      stageClass="@container/controls-stage"
      screen="controls"
      measure="xl"
      veil="full"
      class={props.class}
      mainClass="@container/controls-body @Layout.fill gap-y-4"
      onAction={{ back: (e) => props.onBack?.(e), details: (e) => props.onReset?.(e) }}
      header={() => (
        <ScreenHeader
          title={t("screen.controls.title")}
          divider
          actions={props.onReset ? () => (
            <Button size="md" variant="neutral" action="details" leadingIcon="refresh" onPress={(e) => props.onReset?.(e)}>
              <Text>{t("screen.controls.reset")}</Text>
            </Button>
          ) : undefined}
        />
      )}
      footer={() => <ScreenFooter hints={[{ action: "back", label: t("screen.common.back"), onPress: (e) => props.onBack?.(e) }]} />}
    >
      <Panel variant="tight" class="@Layout.fill min-h-0" bodyClass="gap-y-3">
        <View class="@Layout.content flex-row flex-wrap items-end gap-x-4 gap-y-2">
          <Tabs
            scrollable
            value={props.category || ALL_TAB}
            onValueChange={(v, d) => props.onCategory?.(d.event!, v === ALL_TAB ? "" : v)}
          >
            <Tab value={ALL_TAB}><Text>{t("screen.controls.all")}</Text></Tab>
            <For each={categories()}>
              {(c) => <Tab value={c()}><Text>{c()}</Text></Tab>}
            </For>
          </Tabs>
          <View class="@Layout.viewport" />
          <Show when={props.onSearch}>
            <TextField
              class="w-6xl @max-reflow/controls-body:w-full"
              type="search"
              label={t("screen.controls.search")}
              placeholder={t("screen.controls.searchHint")}
              value={props.search ?? ""}
              onValueChange={(v, d) => props.onSearch?.(d.event!, v)}
            />
          </Show>
        </View>
        <View class="@Layout.content flex-row items-end gap-x-lg px-lg">
          <Text class="@Layout.fill font-display text-xl font-bold text-fg-muted">{t("screen.controls.action")}</Text>
          <View class={`w-5xl @max-reflow/controls-body:w-xxl flex-row items-center justify-center gap-sm py-xs corner-cut ${packClass("Controls", "device")}`}>
            <Icon class="size-icon-lg" name="key" />
            <Text class="font-display text-lg font-bold @max-reflow/controls-body:hidden">{t("screen.controls.keyboard")}</Text>
          </View>
          <Show when={!props.hidePad}>
            <View class={`w-5xl @max-reflow/controls-body:w-xxl flex-row items-center justify-center gap-sm py-xs corner-cut ${packClass("Controls", "device")}`}>
              <Icon class="size-icon-lg" name="gamepad" />
              <Text class="font-display text-lg font-bold @max-reflow/controls-body:hidden">{t("screen.controls.gamepad")}</Text>
            </View>
          </Show>
        </View>
        <Scroll class="@Layout.fill mask-scroll-y p-1 -m-1">
          <View class={`gap-y-sm ${packClass("List", "cascade")}`} focusGroup="stop">
            <Show
              when={rows().length > 0}
              fallback={<EmptyState icon="gear" title={t("screen.controls.none")} />}
            >
              <For each={rows()} key={(b) => b.id}>
                {(b) => (
                  <View
                    class={`group/row flex-row items-center gap-x-lg min-h-control-lg py-xs px-lg corner-cut ${packClass("Controls", "row")} ${packClass("List", "item")}`}
                    data-conflict={b().conflict === true}
                    data-listening={props.listening?.startsWith(`${b().id}:`) === true}
                    data-locked={b().locked === true}
                  >
                    <View class="@Layout.fill min-w-0 flex-col gap-xxs">
                      <View class="flex-row items-center gap-x-sm">
                        <Text class={`truncate ${packClass("Controls", "action")}`}>{b().label}</Text>
                        <Show when={b().locked}>
                          <Icon class="@Layout.content size-icon-sm text-fg-subtle" name="lock" />
                        </Show>
                      </View>
                      <Show when={b().conflict}>
                        <View class="flex-row items-center gap-xs text-danger">
                          <Icon class="size-icon-sm" name="info" />
                          <Text class="text-sm font-bold">{t("screen.controls.conflict")}</Text>
                        </View>
                      </Show>
                      <Show when={props.listening?.startsWith(`${b().id}:`)}>
                        <Text class="text-sm font-bold text-accent animate-pulse">{t("screen.controls.listening")}</Text>
                      </Show>
                    </View>
                    {cell(b(), "key")}
                    <Show when={!props.hidePad}>{cell(b(), "pad")}</Show>
                  </View>
                )}
              </For>
            </Show>
          </View>
        </Scroll>
      </Panel>
    </ScreenStage>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<ControlsScreenProps>> = {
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
    onSearch: press,
    onReset: press,
    onBack: press,
  },
  keyboard: { hidePad: true, bindings: [{ id: "jump", label: "Jump", category: "Movement", key: "Space" }], onBack: press },
  empty: { bindings: [], search: "zzz", onSearch: press, onBack: press },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Rebind", back: "Back", details: "Reset" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "controls", layer: "menu", focus: "", under: "dim", input: "menu", pause: true, capture: true, remember: true, back: "pop" } as const;
