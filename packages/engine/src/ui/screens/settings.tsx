import { og } from "@origingame/engine";
import { createEffect, createSignal, For, Icon, onCleanup, Scroll, Show, Text, packClass, type UiEvent, useClock, useWorld, View, t } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import type { HintEntry } from "../controls/hint-bar";
import { InputGlyph } from "../controls/input-glyph";
import { OptionCycle } from "../controls/option-cycle";
import { Slider } from "../controls/slider";
import { Switch } from "../controls/switch";
import { Tab, Tabs } from "../controls/tabs";
import { ScreenFooter, ScreenHeader } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./settings.en.strings.ts";

export interface SettingsScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** A line under the title (Some changes apply after a restart); empty: none. */
  note: string;
  /** The settings' pages as a keyed collection of { id, name, icon? }: a tab each, with the icon (an icon set's name) before its name. */
  pages: ReadonlyArray<{ id: string; name: string; icon?: string }>;
  /** The settings as a keyed collection of { id, page, name, description, kind: toggle|range|select|binding, value, min, max, step, options, action }, shown on their page's tab; each value is written back as the player changes it (two-way via onChange). */
  entries: ReadonlyArray<{ id: string; page: string; name: string; description: string; kind: string; value: boolean | number | string; min?: number; max?: number; step?: number; options?: ReadonlyArray<string>; action?: string }>;
  /** The id of the page shown (two-way via onPage: the game writes it back as the player picks a tab); empty: no tree of pages, the `tree` content alone. */
  page: string;
  /** Changes wait to be applied: Apply and Revert take presses. */
  pending?: boolean;
  /** Content the caller supplies (was the tree snippet). */
  tree?: (() => JSX.Element) | undefined;
  /** The page tab picked, with the tab's id; the game writes props.page back. */
  onPage?: (e: UiEvent, id: string) => void;
  /** An entry's value changed, with the entry's id and its new value; the game writes entries' value back. */
  onChange?: (e: UiEvent, id: string, value: boolean | number | string) => void;
  /** The captured control (KeyE, mouse.left, pad.a, etc.), with the binding entry's id. Binding entries name a defined input action. The game writes the binding/value back; Escape or pad.back cancels. */
  onRebind?: (e: UiEvent, id: string, key: string) => void;
  /** The apply event, with the row's key where it comes from a row. */
  onApply?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The back event, with the row's key where it comes from a row. */
  onBack?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The defaults event, with the row's key where it comes from a row. */
  onDefaults?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The revert event, with the row's key where it comes from a row. */
  onRevert?: ((e: UiEvent, key?: string) => void) | undefined;
}

/**
 * Settings: a tab per page and its entries (toggles, ranges, choices
 * cycled in place and key bindings), each row drawn as the pack's menu
 * entries are, the current one lit; the footer's hints press Defaults
 * (`rotate`), and Apply (`details`) and Revert while changes wait. The
 * game owns every value and writes back what the events report.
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
    ...(props.pending && props.onRevert ? [{ label: t("screen.settings.revert"), onPress: revert }] : []),
    ...(props.pending && props.onApply ? [{ action: "details", label: t("screen.settings.apply"), onPress: apply }] : []),
  ];
  /** A row's two columns: its name, then its control at the trailing edge. */
  const ROW =
    "relative group/row @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-x-6 min-h-row phone-landscape:min-h-control-sm py-1.5 phone-landscape:py-0.5 px-panel @max-reflow/settings-body:gap-x-3";
  return (
    <ScreenStage
      stageClass="@container/settings-stage"
      screen="settings"
      glass
      class={props.class}
      mainClass="@container/settings-body mx-auto max-w-pane-lg w-full @Layout.fill max-h-full gap-y-3 phone-landscape:gap-y-1.5 transition duration-base ease-out starting:opacity-0 starting:translate-y-lg"
      onAction={{
        back: (e) => {
          if (listening()) {
            cancelBinding();
            return;
          }
          props.onBack?.(e);
        },
        tabPrev: (e) => stepPage(e, -1),
        tabNext: (e) => stepPage(e, 1),
        rotate: defaults,
        details: apply,
      }}
      header={() => (
        <ScreenHeader
          class="max-w-pane-lg mx-auto w-full"
          title={t("screen.settings.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
        />
      )}
      footer={() => <ScreenFooter class="max-w-pane-lg mx-auto w-full" hints={hints()} />}
    >
      <View class={`@Layout.fill flex-col gap-y-3 phone-landscape:gap-y-1.5 ${packClass("Panel", "frame")}`}>
        <Show when={props.page}>
          <View class="flex-row items-center gap-x-2 @Layout.content border-b border-border-muted pb-1">
            <InputGlyph class="@Layout.content pointer-coarse:hidden" action="tabPrev" size="md" />
            <View class="@Layout.fill">
              <Tabs
                scrollable
                class="border-b-0 gap-x-1"
                label={t("screen.settings.title")}
                value={props.page}
                onValueChange={(v, d) => props.onPage?.(d.event!, v)}
              >
                <For each={props.pages}>
                  {(p) => (
                    <Tab class="@Layout.content gap-x-1.5" value={p().id}>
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
          <Scroll class={`p-0 mask-scroll-y ${packClass("List", "cascade")}`} contentClass="gap-y-0.5">
            <For each={pageEntries()} key={(entry) => entry.id}>
              {(entry) => {
                const current = () => inspected()?.id === entry().id;
                const take = () => activeEntryId.set(entry().id);
                const change = (e: UiEvent, value: boolean | number | string) => {
                  take();
                  props.onChange?.(e, entry().id, value);
                };
                return (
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
                    <Text class={`relative @Layout.text truncate ${packClass("Settings", "label")}`}>{entry().name}</Text>
                    <View class="relative @Layout.text flex-row items-center justify-end gap-x-4 @max-reflow/settings-body:gap-x-2">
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
                        <Text class="@Layout.content w-lg text-end tabular-nums font-bold @max-reflow/settings-body:w-md">{String(entry().value)}</Text>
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
                );
              }}
            </For>
          </Scroll>
          <Show when={inspected()}>
            {(item) => (
              <Show when={item().description}>
                <View class={`@Layout.content flex-col gap-y-0.5 py-2.5 px-4 phone-landscape:hidden ${packClass("Well", "frame")}`}>
                  <Text class="font-display text-base font-bold leading-snug text-fg">{item().name}</Text>
                  <Text class="text-caption leading-normal text-fg-muted">{item().description}</Text>
                </View>
              </Show>
            )}
          </Show>
          <Show when={props.note !== ""}>
            <Text class="@Layout.content px-panel text-caption text-fg-subtle line-clamp-2 phone-landscape:hidden">{props.note}</Text>
          </Show>
        </Show>
        {props.tree?.()}
      </View>
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<SettingsScreenProps>> = {
  default: {"note":"Some changes apply after a restart.","pages":[{"id":"general","name":"General","icon":"settings"},{"id":"audio","name":"Audio","icon":"sound"},{"id":"video","name":"Video","icon":"video"},{"id":"controls","name":"Controls","icon":"gamepad"}],"page":"general","pending":true,"entries":[{"id":"subtitles","page":"general","name":"Subtitles","description":"Show dialogue captions.","kind":"toggle","value":true},{"id":"volume","page":"general","name":"Master volume","description":"Adjust all game audio.","kind":"range","value":75,"min":0,"max":100,"step":5},{"id":"quality","page":"general","name":"Quality","description":"Choose the rendering quality.","kind":"select","value":"High","options":["Low","High"]},{"id":"language","page":"general","name":"Language","description":"The language of menus and subtitles.","kind":"select","value":"English","options":["English","中文"]},{"id":"textSize","page":"general","name":"Text size","description":"Scale every word on screen.","kind":"range","value":100,"min":80,"max":150,"step":10},{"id":"vibration","page":"general","name":"Vibration","description":"Rumble on hits and rewards.","kind":"toggle","value":false},{"id":"interact","page":"general","name":"Interact","description":"Choose the interaction key.","kind":"binding","value":"E","action":"interact"}],"onBack":press,"onDefaults":press,"onRevert":press,"onApply":press},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Select","back":"Back","tabNext":"Next page","tabPrev":"Previous page","rotate":"Defaults","details":"Apply"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"settings","layer":"menu","focus":"Tree","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"back"} as const;
