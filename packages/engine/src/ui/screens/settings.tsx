import { og, type Texture } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, createEffect, createSignal, onCleanup, packClass, t, useClock, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Art } from "../controls/art";
import { Badge } from "../controls/badge";
import { Button } from "../controls/button";
import type { HintEntry } from "../controls/hint-bar";
import { InputGlyph } from "../controls/input-glyph";
import { OptionCycle } from "../controls/option-cycle";
import { Progress } from "../controls/progress";
import { Slider } from "../controls/slider";
import { Switch } from "../controls/switch";
import { Tab, Tabs } from "../controls/tabs";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./settings.en.strings.ts";

export interface SettingsEntry {
  id: string;
  page: string;
  name: string;
  description: string;
  kind: string;
  value: boolean | number | string;
  min?: number;
  max?: number;
  step?: number;
  options?: ReadonlyArray<string>;
  action?: string;
  /** Optional section header grouping consecutive entries (e.g. "Display", "Audio"). */
  section?: string;
  /** A picture of what the setting changes (og.load.texture), shown large in the details column; 0 or absent shows the value. */
  preview?: Texture | 0;
}

export interface SettingsScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** A line under the title (Some changes apply after a restart); empty: none. */
  note: string;
  /** The settings' pages as a keyed collection of { id, name, icon? }. */
  pages: ReadonlyArray<{ id: string; name: string; icon?: string }>;
  /** The settings entries shown on their page's tab. */
  entries: ReadonlyArray<SettingsEntry>;
  /** The id of the page shown; empty: no tree of pages, the `tree` content alone. */
  page: string;
  /** Changes wait to be applied: Apply and Revert take presses. */
  pending?: boolean;
  /** Content the caller supplies (was the tree snippet). */
  tree?: (() => JSX.Element) | undefined;
  /** The page tab picked, with the tab's id. */
  onPage?: (e: UiEvent, id: string) => void;
  /** An entry's value changed, with the entry's id and its new value. */
  onChange?: (e: UiEvent, id: string, value: boolean | number | string) => void;
  /** The captured control (KeyE, mouse.left, pad.a, etc.), with the binding entry's id. */
  onRebind?: (e: UiEvent, id: string, key: string) => void;
  /** The apply event. */
  onApply?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The back event. */
  onBack?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The defaults event. */
  onDefaults?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The revert event. */
  onRevert?: ((e: UiEvent, key?: string) => void) | undefined;
}

function settingIcon(kind: string): string {
  if (kind === "range") return "sound";
  if (kind === "binding") return "gamepad";
  if (kind === "select") return "video";
  return "settings";
}

/**
 * Settings: grouped section rows on the left; on the right the focused
 * setting's preview filling the column (the game's picture of it, or a lit
 * medallion with the value in display type), its name and help,
 * mouse/touch-friendly Apply / Revert / Defaults buttons, and full input glyphs
 * including Revert (`cancel`).
 */
export function SettingsScreen(props: SettingsScreenProps) {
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

  const hints = (): HintEntry[] => [
    { action: "confirm", label: t("screen.common.select") },
    { action: "back", label: t("screen.common.back") },
    { action: "tabNext", label: t("screen.settings.page") },
    ...(props.onDefaults ? [{ action: "rotate", label: t("screen.settings.defaults"), onPress: defaults }] : []),
    ...(props.pending && props.onRevert ? [{ action: "cancel", label: t("screen.settings.revert"), onPress: revert }] : []),
    ...(props.pending && props.onApply ? [{ action: "details", label: t("screen.settings.apply"), onPress: apply }] : []),
  ];

  const ROW =
    "relative group/row @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-x-lg min-h-row phone-landscape:min-h-control-sm py-xs phone-landscape:py-xxs px-panel @max-reflow/settings-body:gap-x-md";

  return (
    <ScreenStage
      stageClass="@container/settings-stage"
      screen="settings"
      arrangement="split"
      veil="full"
      class={props.class}
      mainClass="@container/settings-body @Layout.fill grow-2 max-h-full gap-y-md phone-landscape:gap-y-xs transition duration-base ease-out starting:opacity-0 starting:translate-y-lg"
      asideClass="w-pane-sm max-w-full @max-md/settings-stage:hidden"
      onAction={{
        back: (e) => {
          if (listening()) {
            cancelBinding();
            return;
          }
          props.onBack?.(e);
        },
        cancel: revert,
        tabPrev: (e) => stepPage(e, -1),
        tabNext: (e) => stepPage(e, 1),
        rotate: defaults,
        details: apply,
      }}
      header={() => (
        <ScreenHeader
          title={t("screen.settings.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
          actions={
            props.pending
              ? () => (
                  <Badge tone="gold" variant="soft">
                    <Text class="whitespace-nowrap">{t("screen.settings.pending")}</Text>
                  </Badge>
                )
              : undefined
          }
        />
      )}
      aside={() => (
        <View class={`@Layout.fill flex-col p-lg gap-lg ${packClass("Panel", "frame")}`}>
          <View class="@Layout.fill min-h-0 flex-col gap-md">

            <Show when={inspected()}>
              {(item) => {
                const rangePercent = () => {
                  const min = item().min ?? 0;
                  const max = item().max ?? 100;
                  const v = typeof item().value === "number" ? (item().value as number) : min;
                  return max > min ? Math.max(0, Math.min(100, ((v - min) / (max - min)) * 100)) : 0;
                };
                return (
                  <View class="@Layout.fill flex-col gap-lg">
                    <View class={`relative @Layout.fill min-h-4xl flex-col items-center justify-center p-lg gap-md overflow-hidden ${packClass("Settings", "preview")}`} cue="pop" cueKey={item().id}>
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
                          <Text class={`text-display-lg ${packClass("Settings", "value")} ${packClass("Count", "roll")}`}>{String(item().value)}</Text>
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
                      <Text class="font-display text-2xl font-bold leading-snug text-fg">
                        {item().name}
                      </Text>
                      <Show when={item().description}>
                        <Text class="text-base leading-relaxed text-fg-muted">
                          {item().description}
                        </Text>
                      </Show>
                    </View>
                  </View>
                );
              }}
            </Show>

            <Show when={props.note !== ""}>
              <View class={`flex-row items-start gap-sm p-sm rounded-card ${packClass("Well", "frame")}`}>
                <Icon class="size-icon-sm text-accent @Layout.content mt-xxs" name="info" />
                <Text class="text-sm leading-normal text-fg-muted @Layout.text">
                  {props.note}
                </Text>
              </View>
            </Show>
          </View>

          <View class="flex-col gap-sm pt-md border-t border-border-muted">
            <Show when={props.onApply}>
              <Button
                variant="primary"
                size="lg"
                class="w-full justify-center"
                disabled={!props.pending}
                onPress={apply}
              >
                <InputGlyph class="pointer-coarse:hidden" action="details" size="sm" />
                <Text>{t("screen.settings.apply")}</Text>
              </Button>
            </Show>
            <View class="flex-row items-center gap-sm w-full">
              <Show when={props.onRevert}>
                <Button
                  variant="outline"
                  size="sm"
                  class="@Layout.fill justify-center"
                  disabled={!props.pending}
                  onPress={revert}
                >
                  <InputGlyph class="pointer-coarse:hidden" action="cancel" size="sm" />
                  <Text>{t("screen.settings.revert")}</Text>
                </Button>
              </Show>
              <Show when={props.onDefaults}>
                <Button
                  variant="ghost"
                  size="sm"
                  class="@Layout.fill justify-center"
                  onPress={defaults}
                >
                  <InputGlyph class="pointer-coarse:hidden" action="rotate" size="sm" />
                  <Text>{t("screen.settings.defaults")}</Text>
                </Button>
              </Show>
            </View>
          </View>
        </View>
      )}
      footer={() => (
        <ScreenFooter
          hints={hints()}
          actions={
            props.pending && (props.onApply || props.onRevert)
              ? () => (
                  <View class="hidden @max-md/settings-stage:flex flex-row items-center gap-sm">
                    <Show when={props.onRevert}>
                      <Button variant="outline" size="sm" onPress={revert}>
                        <Text>{t("screen.settings.revert")}</Text>
                      </Button>
                    </Show>
                    <Show when={props.onApply}>
                      <Button variant="primary" size="sm" onPress={apply}>
                        <Text>{t("screen.settings.apply")}</Text>
                      </Button>
                    </Show>
                  </View>
                )
              : undefined
          }
        />
      )}
    >
      <View class={`@Layout.fill flex-col gap-y-md phone-landscape:gap-y-xs ${packClass("Panel", "frame")}`}>
        <Show when={props.page}>
          <View class="flex-row items-center gap-x-sm @Layout.content border-b border-border-muted pb-xs">
            <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabPrev" size="md" />
            <View class="@Layout.fill">
              <Tabs
                scrollable
                bumpers={false}
                class="border-b-0 gap-x-xs"
                label={t("screen.settings.title")}
                value={props.page}
                onValueChange={(v, d) => props.onPage?.(d.event!, v)}
              >
                <For each={props.pages}>
                  {(p) => (
                    <Tab class="@Layout.content gap-x-xs" value={p().id}>
                      <Show when={p().icon}>
                        <Icon class="size-icon-sm" name={p().icon!} />
                      </Show>
                      <Text class="whitespace-nowrap text-base">{p().name}</Text>
                    </Tab>
                  )}
                </For>
              </Tabs>
            </View>
            <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabNext" size="md" />
          </View>

          <Scroll class={`p-0 mask-scroll-y ${packClass("List", "cascade")}`} contentClass="gap-y-xxs">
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
                    <Show when={showSection()}>
                      <View class="flex-row items-center gap-sm px-panel pt-md pb-xs">
                        <Text class="text-sm font-bold text-fg-subtle whitespace-nowrap">
                          {entry().section}
                        </Text>
                        <View class="@Layout.fill h-line bg-border-muted" />
                      </View>
                    </Show>
                    <View
                      class={`${ROW} ${packClass("Settings", "row")} ${packClass("List", "item")}`}
                      label={entry().description}
                      data-current={current()}
                      data-listening={listening() === entry().id}
                      onFocus={take}
                      onPointerEnter={take}
                      onPointerDown={take}
                      onPress={entry().kind === "toggle" ? (e) => change(e, entry().value !== true) : undefined}
                    >
                      <Show when={current()}>
                        <View class={packClass("MenuList", "indicator")} />
                      </Show>
                      <Text class={`relative @Layout.text truncate ${packClass("Settings", "label")}`}>
                        {entry().name}
                      </Text>
                      <View class="relative @Layout.text flex-row items-center justify-end gap-x-lg @max-reflow/settings-body:gap-x-sm">
                        <Show when={entry().kind === "toggle"}>
                          <Switch label={entry().name} checked={entry().value === true} onCheckedChange={(on, d) => change(d.event!, on)} />
                        </Show>
                        <Show when={entry().kind === "range"}>
                          <Slider
                            class="@Layout.viewport"
                            value={typeof entry().value === "number" ? (entry().value as number) : (entry().min ?? 0)}
                            min={entry().min}
                            max={entry().max}
                            step={entry().step}
                            label={entry().name}
                            onValueChange={(v, d) => change(d.event!, v)}
                          />
                        </Show>
                        <Show when={entry().kind === "select"}>
                          <OptionCycle
                            class="w-full"
                            label={entry().name}
                            value={String(entry().value)}
                            options={(entry().options ?? []).map((o) => ({ value: o, label: o }))}
                            onValueChange={(v, d) => change(d.event!, v)}
                          />
                        </Show>
                        <Show when={entry().kind === "binding"}>
                          <Button
                            variant="ghost"
                            size="sm"
                            label={entry().name}
                            class="data-listening:bg-hud-accent data-listening:text-hud-accent-fg"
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
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<SettingsScreenProps>> = {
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
