import { og, type Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, apiEvent, createEffect, createSignal, onCleanup, packClass, t, useClock, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Art } from "../../controls/art";
import { Button } from "../../controls/button";
import { HintBar, type HintEntry } from "../../controls/hint-bar";
import { InputGlyph } from "../../controls/input-glyph";
import { OptionCycle } from "../../controls/option-cycle";
import { Progress } from "../../controls/progress";
import { Slider } from "../../controls/slider";
import { Switch } from "../../controls/switch";
import { Tab, Tabs } from "../../controls/tabs";
import { RowCursor } from "../../controls/row-cursor";
import { Panel } from "../../controls/panel";
import { ScreenStage } from "../../layout/screen-stage";
import "./settings.en.strings.ts";

export interface SettingsEntry {
  /** Stable key, given to `onChange` and `onRebind`. */
  id: string;
  /** The `id` of the page it is listed on. */
  page: string;
  /** The setting's name, in its row and the details column. */
  name: string;
  /** Help under the name in the details column, and the row's accessible label; empty: none. */
  description: string;
  /** Its control: toggle (a switch; a press on the row flips it), range (a slider), select (cycles `options`) or binding (captures a new control for `action`); anything else: the name alone. */
  kind: string;
  /** The current value: toggle true for on; range a number (not a number: `min`); select the option shown; binding the bound key's label in the details column. */
  value: boolean | number | string;
  /** A range's lowest value; default 0. */
  min?: number;
  /** A range's highest value; default 100. */
  max?: number;
  /** A range's step; default 1 (zero or negative: 1). */
  step?: number;
  /** A select's choices in order, each its own value and words; absent: none. */
  options?: ReadonlyArray<string>;
  /** A binding's input action, captured on a press and shown as its glyph; absent: the press does nothing. */
  action?: string;
  /** How a range's value reads (`(v) => `${v}°``); left out, as a percent of its span. A setting never shows its raw number. */
  format?: ((value: number) => string) | undefined;
  /** Section header over a run of consecutive entries with the same section (e.g. "Display", "Audio"); empty or absent: none. */
  section?: string;
  /** A picture of what the setting changes (og.load.texture), shown large in the details column; 0 or absent shows the value. */
  preview?: Texture | 0;
}

export interface SettingsPanelProps {
  /** Classes after the panel's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** Render the settings panel directly without a full-screen `ScreenStage` wrapper, for embedding inside a custom screen or tabbed container; default false. */
  embedded?: boolean | undefined;
  /** A line under the details column (Some changes apply after a restart); empty: none. */
  note: string;
  /** The settings' pages as a keyed collection of { id, name, icon? (atlas name) }; tabs show only with more than one. */
  pages: ReadonlyArray<{ id: string; name: string; icon?: string }>;
  /** Every setting; those whose `page` is the page shown are listed. The details column shows the focused one, else the first with a description. */
  entries: ReadonlyArray<SettingsEntry>;
  /** The id of the page shown; empty: no tree of pages, the `tree` content alone. */
  page: string;
  /** Changes wait to be applied: a pending mark shows on the band and Apply and Revert take presses; default false. */
  pending?: boolean;
  /** Content after the page's rows (alone when `page` is empty); absent: none. */
  tree?: (() => JSX.Element) | undefined;
  /** Fires when a page tab is picked or `tabPrev`/`tabNext` steps (wrapping), with the page's id. */
  onPage?: (e: UiEvent, id: string) => void;
  /** Fires when an entry's value changes, with the entry's id and its new value (boolean, number or option). */
  onChange?: (e: UiEvent, id: string, value: boolean | number | string) => void;
  /** Fires once a binding's capture completes, with the binding entry's id and the captured control (KeyE, mouse.left, pad.a, etc.). */
  onRebind?: (e: UiEvent, id: string, key: string) => void;
  /** Fires on the Apply hint or the `details` action, only while `pending` and not capturing. Absent: no hint. */
  onApply?: ((e: UiEvent) => void) | undefined;
  /** Fires on the Back hint or the `back` action; while a binding is capturing, these cancel the capture instead. */
  onBack?: ((e: UiEvent) => void) | undefined;
  /** Fires on the Defaults hint or the `rotate` action, not while capturing. Absent: no hint. */
  onDefaults?: ((e: UiEvent) => void) | undefined;
  /** Fires on the Revert hint or the `cancel` action, only while `pending` and not capturing. Absent: no hint. */
  onRevert?: ((e: UiEvent) => void) | undefined;
}

/** A range's value as the player reads it. */
function rangeText(entry: SettingsEntry): string {
  const min = entry.min ?? 0, max = entry.max ?? 100;
  const v = typeof entry.value === "number" ? entry.value : min;
  if (entry.format) return entry.format(v);
  return `${max > min ? Math.round(Math.max(0, Math.min(1, (v - min) / (max - min))) * 100) : 0}%`;
}

function settingIcon(kind: string): string {
  if (kind === "range") return "sound";
  if (kind === "binding") return "gamepad";
  if (kind === "select") return "video";
  return "settings";
}

/**
 * Lets the player change the game's options page by page (toggles, sliders,
 * choices, key bindings) and apply or revert them: given the pages and entries.
 * Settings: one window, the pages' tabs on its strip where there is more
 * than one page, the rows in its body (name at the start, control at the
 * end, rules between, a bar on the focused one) and beside them the focused
 * setting's preview (the game's picture of it, or a medallion with the value
 * in display type), its name and help. Back, Defaults, Apply and Revert are
 * the foot band's hints, each pressable, with their glyphs. A binding row
 * captures the next control pressed; Back cancels the capture.
 *
 * Also known as: options menu, preferences, configuration, game options, audio video settings, key rebinding, control remapping.
 */
export function SettingsPanel(props: SettingsPanelProps) {
  const listening = createSignal("");
  const world = useWorld(), clock = useClock();
  let bindingEvent: UiEvent | undefined;
  const cancelBinding = () => {
    if (listening()) og.input.cancelCapture(world);
    listening.set("");
    bindingEvent = undefined;
  };
  onCleanup(cancelBinding);
  createEffect(() => {
    clock();
    const id = listening();
    if (!id) return;
    const capture = og.input.capture(world);
    if (capture.done && bindingEvent) {
      const event = bindingEvent;
      cancelBinding();
      props.onRebind?.(event, id, capture.control);
    } else if (capture.cancelled) cancelBinding();
  });

  const activeEntryId = createSignal("");
  const stepPage = (e: UiEvent, delta: number) => {
    const pages = props.pages;
    if (!pages.length) return;
    const i = pages.findIndex((p) => p.id === props.page);
    const next = pages[((i < 0 ? 0 : i) + delta + pages.length) % pages.length];
    if (next) props.onPage?.(e, next.id);
  };
  const pageEntries = () => props.entries.filter((e) => e.page === props.page);
  const inspected = () => {
    const list = pageEntries();
    return list.find((e) => e.id === activeEntryId()) ?? list.find((e) => e.description) ?? list[0];
  };
  const defaults = (e: UiEvent) => {
    if (!listening()) props.onDefaults?.(e);
  };
  const apply = (e: UiEvent) => {
    if (!listening() && props.pending) props.onApply?.(e);
  };
  const revert = (e: UiEvent) => {
    if (!listening() && props.pending) props.onRevert?.(e);
  };

  const back = (e: UiEvent) => {
    if (listening()) {
      cancelBinding();
      return;
    }
    props.onBack?.(e);
  };

  const hints = (): HintEntry[] => [
    { action: "confirm", label: t("screen.common.select") },
    { action: "back", label: t("screen.common.back"), onPress: back },
    ...(props.pages.length > 1 ? [{ action: "tabNext", label: t("screen.settings.page") }] : []),
    ...(props.onDefaults ? [{ action: "rotate", label: t("screen.settings.defaults"), onPress: defaults }] : []),
    ...(props.pending && props.onRevert ? [{ action: "cancel", label: t("screen.settings.revert"), onPress: revert }] : []),
    ...(props.pending && props.onApply ? [{ action: "details", label: t("screen.settings.apply"), onPress: apply }] : []),
  ];

  const ROW =
    "relative group/row @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-x-lg min-h-row phone-landscape:min-h-control-sm py-xs phone-landscape:py-xxs px-md @max-reflow/settings-body:gap-x-md";

  const details = () => (
    <View class="w-pane-sm max-w-full @Layout.content flex-col gap-lg @max-3xl/settings-stage:hidden">
      <Show when={inspected()}>
        {(item) => {
          const rangePercent = () => {
            const min = item().min ?? 0;
            const max = item().max ?? 100;
            const v = typeof item().value === "number" ? (item().value as number) : min;
            return max > min ? Math.max(0, Math.min(100, ((v - min) / (max - min)) * 100)) : 0;
          };
          return (
            <View class="@Layout.fill flex-col gap-md">
              <View class={`relative @Layout.fill min-h-4xl flex-col items-center justify-center p-lg gap-md overflow-hidden @Surface.well`} cue="pop" cueKey={item().id}>
                <Show when={item().preview}>
                  <Art class="absolute inset-0 size-full object-cover" kind="levelThumb" src={item().preview!} />
                </Show>
                <View class={`absolute inset-0 pointer-events-none ${packClass("Settings", "preview-glow")}`} />
                <Show when={!item().preview}>
                  <View class={`size-xxl clip-hex items-center justify-center ${packClass("Settings", "medallion")}`}>
                    <Icon class="size-icon-display" name={settingIcon(item().kind)} />
                  </View>
                </Show>
                <View class="relative items-center gap-xs w-full">
                  <Show when={item().kind === "toggle"}>
                    <Text class={`text-display-md ${packClass("Settings", "value")}`} data-off={item().value !== true} cue="stamp" cueKey={String(item().value)}>
                      {item().value === true ? t("screen.settings.on") : t("screen.settings.off")}
                    </Text>
                  </Show>
                  <Show when={item().kind === "range"}>
                    <Text class={`text-display-lg ${packClass("Settings", "value")} ${packClass("Count", "roll")}`}>{rangeText(item())}</Text>
                    <Progress class="w-full" size="md" value={rangePercent()} label={item().name} />
                  </Show>
                  <Show when={item().kind === "select"}>
                    <Text class={`text-display-sm ${packClass("Settings", "value")}`} cue="pop" cueKey={String(item().value)}>{String(item().value)}</Text>
                  </Show>
                  <Show when={item().kind === "binding"}>
                    <InputGlyph action={item().action} keyLabel={String(item().value)} size="lg" />
                  </Show>
                </View>
              </View>
              <View class="flex-col gap-xs">
                <Text class={packClass("Settings", "name")}>{item().name}</Text>
                <Show when={item().description}>
                  <Text class={`text-base leading-relaxed text-fg-muted`}>{item().description}</Text>
                </Show>
              </View>
            </View>
          );
        }}
      </Show>
      <Show when={props.note !== ""}>
        <View class="flex-row items-start gap-sm">
          <Icon class={`size-icon-sm @Layout.content mt-xxs text-accent-ink`} name="info" />
          <Text class={`text-sm leading-normal @Layout.text text-fg-muted`}>{props.note}</Text>
        </View>
      </Show>
    </View>
  );

  const panel = () => (
      <Panel
        class="@Layout.fill w-full min-h-0"
        title={t("screen.settings.title")}
        icon="settings"
        headerActions={
          props.pending
            ? () => (
                <View class="flex-row items-center gap-sm">
                  <View class={packClass("Screen", "mark")} />
                  <Text class={`whitespace-nowrap @Type.kicker`}>{t("screen.settings.pending")}</Text>
                </View>
              )
            : undefined
        }
        strip={
          props.page && props.pages.length > 1
            ? () => (
                <View class="flex-row items-center gap-x-sm w-full">
                  <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabPrev" size="md" />
                  <View class="@Layout.fill">
                    <Tabs
                      scrollable
                      bumpers={false}
                      class="border-b-0 gap-x-xs"
                      label={t("screen.settings.title")}
                      value={props.page}
                      onValueChange={(v, d) => props.onPage?.(d.event ?? apiEvent(world, "select"), v)}
                    >
                      <For each={props.pages}>
                        {(p) => (
                          <Tab class="@Layout.content gap-x-xs" value={p().id}>
                            <Show when={p().icon}>
                              <Icon class="size-icon-sm" name={p().icon!} />
                            </Show>
                            <Text class="whitespace-nowrap">{p().name}</Text>
                          </Tab>
                        )}
                      </For>
                    </Tabs>
                  </View>
                  <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabNext" size="md" />
                </View>
              )
            : undefined
        }
        footer={() => <HintBar class="ms-auto" hints={hints()} />}
        bodyClass="flex-row gap-lg phone-landscape:gap-md"
      >
        <View class="@container/settings-body @Layout.fill min-w-0 flex-col gap-y-md phone-landscape:gap-y-xs">
          <Show when={props.page}>
            <Scroll class={`p-0 mask-scroll-y ${packClass("List", "cascade")}`} contentClass="gap-y-0">
              <For each={pageEntries()} key={(entry) => entry.id}>
                {(entry, idx) => {
                  const current = () => inspected()?.id === entry().id;
                  const take = () => activeEntryId.set(entry().id);
                  const change = (e: UiEvent, value: boolean | number | string) => {
                    take();
                    props.onChange?.(e, entry().id, value);
                  };
                  const showSection = () => {
                    const sec = entry().section;
                    if (!sec) return false;
                    const prev = pageEntries()[idx() - 1];
                    return !prev || prev.section !== sec;
                  };
                  return (
                    <View class="flex-col w-full">
                      <Show when={showSection()} fallback={<Show when={idx() > 0}><View class={`mx-md @Surface.hairline`} /></Show>}>
                        <View class="flex-row items-center gap-sm px-md pt-md pb-xs">
                          <Text class={`whitespace-nowrap ${packClass("Settings", "section")}`}>{entry().section}</Text>
                          <View class={`@Layout.fill @Surface.hairline`} />
                        </View>
                      </Show>
                      <View
                        class={`${ROW} ${packClass("Settings", "row")} ${packClass("List", "item")}`}
                        label={entry().description}
                        focusCursor
                        data-current={current()}
                        data-listening={listening() === entry().id}
                        onFocus={take}
                        onPointerEnter={take}
                        onPointerDown={take}
                        onPress={entry().kind === "toggle" ? (e) => change(e, entry().value !== true) : undefined}
                      >
                        <RowCursor when={current()} />
                        <Text class={`relative @Layout.text truncate ${packClass("Settings", "label")}`}>
                          {entry().name}
                        </Text>
                        <View class="relative @Layout.text flex-row items-center justify-end gap-x-lg @max-reflow/settings-body:gap-x-sm">
                          <Show when={entry().kind === "toggle"}>
                            <Switch label={entry().name} checked={entry().value === true} onCheckedChange={(on, d) => change(d.event ?? apiEvent(world, "select"), on)} />
                          </Show>
                          <Show when={entry().kind === "range"}>
                            <Slider
                              class="@Layout.viewport"
                              value={typeof entry().value === "number" ? (entry().value as number) : (entry().min ?? 0)}
                              min={entry().min}
                              max={entry().max}
                              step={entry().step}
                              label={entry().name}
                              formatValue={() => rangeText(entry())}
                              onValueChange={(v, d) => change(d.event ?? apiEvent(world, "select"), v)}
                            />
                          </Show>
                          <Show when={entry().kind === "select"}>
                            <OptionCycle
                              class="w-full"
                              label={entry().name}
                              value={String(entry().value)}
                              options={(entry().options ?? []).map((o) => ({ value: o, label: o }))}
                              onValueChange={(v, d) => change(d.event ?? apiEvent(world, "select"), v)}
                            />
                          </Show>
                          <Show when={entry().kind === "binding"}>
                            <Button
                              variant="ghost"
                              size="sm"
                              label={entry().name}
                              class={packClass("Settings", "bind")}
                              data-listening={listening() === entry().id}
                              onPress={(e) => {
                                const row = entry();
                                take();
                                const was = listening() === row.id;
                                cancelBinding();
                                if (was || !row.action) return;
                                const started = og.input.startCapture(world, { action: row.action });
                                if (!started.ok) throw new Error(started.reason);
                                bindingEvent = e;
                                listening.set(row.id);
                              }}
                            >
                              <Show when={listening() === entry().id} fallback={<InputGlyph action={entry().action} size="lg" />}>
                                <Text class="font-semibold whitespace-nowrap">{t("screen.settings.pressAKey")}</Text>
                              </Show>
                            </Button>
                          </Show>
                        </View>
                      </View>
                    </View>
                  );
                }}
              </For>
            </Scroll>
          </Show>
          {props.tree?.()}
        </View>
        <Show when={props.page}>
          <View class={`w-line self-stretch @max-3xl/settings-stage:hidden ${packClass("Settings", "split")}`} />
          {details()}
        </Show>
      </Panel>
  );

  const actionMap = {
    back,
    cancel: revert,
    tabPrev: (e: UiEvent) => stepPage(e, -1),
    tabNext: (e: UiEvent) => stepPage(e, 1),
    rotate: defaults,
    details: apply,
  };

  return (
    <Show
      when={!props.embedded}
      fallback={
        <View class={`@container/settings-stage @Layout.fill w-full min-h-0 ${props.class ?? ""}`} onAction={actionMap}>
          {panel()}
        </View>
      }
    >
      <ScreenStage
        stageClass="@container/settings-stage"
        screen="settings"
        arrangement="center"
        measure="xl"
        veil="full"
        class={props.class}
        mainClass="@Layout.fill max-h-full transition duration-base ease-out starting:opacity-0 starting:translate-y-lg"
        onAction={actionMap}
      >
        {panel()}
      </ScreenStage>
    </Show>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const ground = "screen";

export const fixtures: Record<string, Partial<SettingsPanelProps>> = {
  default: {
    note: "Some changes apply after a restart.",
    pages: [
      { id: "general", name: "General", icon: "settings" },
      { id: "audio", name: "Audio", icon: "sound" },
      { id: "video", name: "Video", icon: "video" },
      { id: "controls", name: "Controls", icon: "gamepad" },
    ],
    page: "general",
    pending: true,
    entries: [
      { id: "subtitles", page: "general", section: "Display & Accessibility", name: "Subtitles", description: "Show dialogue captions and speaker tags during cutscenes and exploration.", kind: "toggle", value: true },
      { id: "quality", page: "general", section: "Display & Accessibility", name: "Quality", description: "Choose the rendering quality preset for shadows, reflections, and post-processing.", kind: "select", value: "High", options: ["Low", "High"] },
      { id: "language", page: "general", section: "Display & Accessibility", name: "Language", description: "The language of menus, tooltips, and subtitles.", kind: "select", value: "English", options: ["English", "中文"] },
      { id: "textSize", page: "general", section: "Display & Accessibility", name: "Text size", description: "Scale interface typography across HUD and dialogue.", kind: "range", value: 100, min: 80, max: 150, step: 10 },
      { id: "volume", page: "general", section: "Audio & Feedback", name: "Master volume", description: "Adjust overall game audio volume.", kind: "range", value: 75, min: 0, max: 100, step: 5 },
      { id: "vibration", page: "general", section: "Audio & Feedback", name: "Vibration", description: "Controller haptic rumble on hits, parries, and rewards.", kind: "toggle", value: false },
      { id: "interact", page: "general", section: "Quick Bindings", name: "Interact", description: "Choose the primary interaction key.", kind: "binding", value: "E", action: "interact" },
    ],
    onBack: press,
    onDefaults: press,
    onRevert: press,
    onApply: press,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Select", back: "Back", cancel: "Revert", tabNext: "Next page", tabPrev: "Previous page", rotate: "Defaults", details: "Apply" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "settings", layer: "menu", focus: "Tree", under: "dim", input: "menu", pause: false, capture: true, remember: true, back: "back" } as const;
