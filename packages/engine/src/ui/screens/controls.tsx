import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../controls/badge";
import { Button } from "../controls/button";
import { TextField } from "../controls/field";
import { Panel } from "../controls/panel";
import { Tab, Tabs } from "../controls/tabs";
import { EmptyState } from "../components/base/empty-state";
import { ScreenHeader } from "../layout/screen-chrome";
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
  /** Clear a binding (the cell's clear button). */
  onClear?: ((e: UiEvent, id: string, device: ControlsDevice) => void) | undefined;
  onCategory?: ((e: UiEvent, category: string) => void) | undefined;
  onSearch?: ((e: UiEvent, text: string) => void) | undefined;
  /** Restore the game's default bindings. */
  onReset?: ((e: UiEvent) => void) | undefined;
  onBack?: ((e: UiEvent) => void) | undefined;
}

/**
 * The control rebinding screen: every action with its keyboard and gamepad
 * binding, a category filter and a search. Pressing a cell asks the game to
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
      <View class="flex-row items-center gap-x-1 min-w-action w-3xl @max-reflow/controls-body:w-auto">
        <Button
          class={listening() ? "@Layout.fill min-h-control-sm px-3 py-1 shadow-glow-sm whitespace-nowrap" : "@Layout.fill min-h-control-sm py-0.5 px-2"}
          size="sm"
          variant={listening() ? "primary" : "ghost"}
          disabled={b.locked === true}
          label={t("screen.controls.rebind", { action: b.label, device: device === "key" ? t("screen.controls.keyboard") : t("screen.controls.gamepad") })}
          onPress={(e) => props.onRebind?.(e, b.id, device)}
        >
          <Show
            when={!listening()}
            fallback={
              <Text class="text-xs leading-none font-bold whitespace-nowrap">
                {t("screen.controls.listening")}
              </Text>
            }
          >
            <Show when={value()} fallback={<Text class="text-xs leading-none text-fg-subtle whitespace-nowrap">{t("screen.controls.unbound")}</Text>}>
              <Text
                class={`@Layout.content ${packClass("InputGlyph", "key")} min-w-control-sm px-2.5 py-1.5 text-xs leading-tight font-bold text-center whitespace-nowrap ${device === "pad" ? "rounded-capsule" : ""}`}
              >
                {value()}
              </Text>
            </Show>
          </Show>
        </Button>
        <Show when={props.onClear && value() && !b.locked}>
          <Button size="sm" variant="ghost" label={t("screen.controls.clear", { action: b.label })} onPress={(e) => props.onClear?.(e, b.id, device)}>
            <Icon class="size-icon-xs text-fg-muted" name="close" />
          </Button>
        </Show>
      </View>
    );
  };
  return (
    <ScreenStage
      stageClass="@container/controls-stage"
      screen="controls"
      glass
      class={props.class}
      mainClass="@container/controls-body @Layout.fill gap-y-4"
      onAction={{ back: (e) => props.onBack?.(e), details: (e) => props.onReset?.(e) }}
      header={() => (
        <ScreenHeader
          title={t("screen.controls.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
          divider
          actions={props.onReset ? () => (
            <Button size="sm" variant="ghost" onPress={(e) => props.onReset?.(e)}>
              <Text>{t("screen.controls.reset")}</Text>
            </Button>
          ) : undefined}
        />
      )}
    >
      <View class="@Layout.content flex-row flex-wrap items-center gap-x-4 gap-y-2">
        <Tabs
          scrollable
          variant="pills"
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
      <Panel variant="tight" class="@Layout.fill min-h-0" bodyClass="gap-y-2">
        <View class="@Layout.content flex-row items-center gap-x-4 px-3 pb-1.5 border-b border-border-muted text-xs font-semibold uppercase tracking-label text-fg-muted">
          <Text class="@Layout.fill">{t("screen.controls.action")}</Text>
          <Text class="w-3xl @max-reflow/controls-body:w-xxl">{t("screen.controls.keyboard")}</Text>
          <Show when={!props.hidePad}>
            <Text class="w-3xl @max-reflow/controls-body:w-xxl">{t("screen.controls.gamepad")}</Text>
          </Show>
        </View>
        <Scroll class="@Layout.fill mask-scroll-y p-1 -m-1">
          <View class={`gap-y-1.5 ${packClass("List", "cascade")}`} focusGroup="stop">
            <Show
              when={rows().length > 0}
              fallback={<EmptyState icon="gear" title={t("screen.controls.none")} />}
            >
              <For each={rows()} key={(b) => b.id}>
                {(b) => (
                  <View
                    class={`flex-row items-center gap-x-4 py-1.5 px-3 ${packClass("Row", "frame")} ${packClass("List", "item")} data-conflict:inset-ring-regular data-conflict:inset-ring-warn`}
                    data-conflict={b().conflict === true}
                  >
                    <View class="@Layout.fill flex-row items-center gap-x-2">
                      <Text class="truncate text-base font-medium text-fg">{b().label}</Text>
                      <Show when={b().locked}>
                        <Icon class="@Layout.content size-icon-xs text-fg-subtle" name="lock" />
                      </Show>
                      <Show when={b().conflict}>
                        <Badge tone="warn" variant="soft" class="@Layout.content" label={t("screen.controls.conflict")}>
                          {t("screen.controls.conflict")}
                        </Badge>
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
