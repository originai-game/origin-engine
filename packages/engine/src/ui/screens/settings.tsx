import { og } from "@origingame/engine";
import { createEffect, createSignal, For, Icon, onCleanup, Scroll, Show, Text, packClass, type UiEvent, useClock, useWorld, View, t } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { InputGlyph } from "../controls/input-glyph";
import { Select } from "../controls/select";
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
 * Settings: a tab per page and its entries (toggles, ranges, choices and
 * key bindings), Apply and Revert while changes wait, and Defaults. The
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
  const openChoice = createSignal("");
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
          if (openChoice()) {
            openChoice.set("");
            return;
          }
          props.onBack?.(e);
        },
        tabPrev: (e) => stepPage(e, -1),
        tabNext: (e) => stepPage(e, 1),
      }}
      header={() => (
        <ScreenHeader
          class="max-w-pane-lg mx-auto w-full"
          title={t("screen.settings.title")}
          onBack={props.onBack}
          backLabel={t("screen.common.back")}
        />
      )}
      footer={() => (
        <ScreenFooter
          class="max-w-pane-lg mx-auto w-full phone-landscape:hidden"
          hints={[
            { action: "confirm", label: t("screen.common.select") },
            { action: "back", label: t("screen.common.back") },
            { action: "tabNext", label: t("screen.settings.page") },
          ]}
        />
      )}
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
          <Scroll class={`p-0 mask-scroll-y ${packClass("List", "cascade")}`} contentClass="gap-y-1.5 phone-landscape:gap-y-1">
            <For each={pageEntries()} key={(entry) => entry.id}>
              {(entry) => (
                <View
                  class={`group/row text-fg transition duration-control data-selected:text-fg disabled:text-fg-subtle ${packClass("Row", "frame", inspected()?.id === entry().id ? "selected" : undefined)} ${packClass("List", "item")}`}
                  label={entry().description}
                  data-selected={inspected()?.id === entry().id}
                  data-listening={listening() === entry().id}
                  onFocus={() => activeEntryId.set(entry().id)}
                  onPointerEnter={() => activeEntryId.set(entry().id)}
                  onPointerDown={() => activeEntryId.set(entry().id)}
                >
                  <Show when={entry().kind === "toggle"}>
                    <Switch
                      class="min-h-row phone-landscape:min-h-control-sm text-lg py-2 phone-landscape:py-1 px-panel @max-reflow/settings-body:text-base"
                      checked={entry().value === true}
                      onCheckedChange={(on, d) => { activeEntryId.set(entry().id); props.onChange?.(d.event!, entry().id, on); }}
                    >
                      <Text class="@Layout.viewport font-semibold">{entry().name}</Text>
                    </Switch>
                  </Show>
                  <Show when={entry().kind === "range"}>
                    <View class="@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-x-6 min-h-row phone-landscape:min-h-control-sm py-2 phone-landscape:py-1 px-panel text-lg @max-reflow/settings-body:grid-cols-1 @max-reflow/settings-body:items-stretch @max-reflow/settings-body:gap-y-1 @max-reflow/settings-body:text-base">
                      <Text class="@Layout.viewport font-semibold">{entry().name}</Text>
                      <View class="flex-row items-center gap-x-4">
                        <Slider
                          class="@Layout.viewport"
                          value={typeof entry().value === "number" ? (entry().value as number) : (entry().min ?? 0)}
                          min={entry().min}
                          max={entry().max}
                          step={entry().step}
                          label={entry().name}
                          onValueChange={(v, d) => { activeEntryId.set(entry().id); props.onChange?.(d.event!, entry().id, v); }}
                        />
                        <Text class="w-lg text-end tabular-nums font-bold">{String(entry().value)}</Text>
                      </View>
                    </View>
                  </Show>
                  <Show when={entry().kind === "select"}>
                    <View class="@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-x-6 min-h-row phone-landscape:min-h-control-sm py-2 phone-landscape:py-1 px-panel text-lg @max-reflow/settings-body:grid-cols-1 @max-reflow/settings-body:items-stretch @max-reflow/settings-body:gap-y-1 @max-reflow/settings-body:text-base">
                      <Text class="@Layout.viewport font-semibold">{entry().name}</Text>
                      <Select
                        value={String(entry().value)}
                        options={(entry().options ?? []).map((o) => ({ value: o, label: o }))}
                        open={openChoice() === entry().id}
                        label={entry().name}
                        onValueChange={(v, d) => { activeEntryId.set(entry().id); props.onChange?.(d.event!, entry().id, v); }}
                        onOpenChange={(open) => { activeEntryId.set(entry().id); openChoice.set(open ? entry().id : ""); }}
                      />
                    </View>
                  </Show>
                  <Show when={entry().kind === "binding"}>
                    <Button
                      variant="ghost"
                      class="@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-center gap-x-xl min-h-row phone-landscape:min-h-control-sm py-sm phone-landscape:py-1 px-panel text-lg @max-reflow/settings-body:grid-cols-1 @max-reflow/settings-body:items-stretch @max-reflow/settings-body:gap-y-xs @max-reflow/settings-body:text-base data-listening:bg-hud-accent data-listening:text-hud-accent-fg"
                      tabIndex={0}
                      label={entry().name}
                      data-listening={listening() === entry().id}
                      onPress={(e) => {
                        const row = entry();
                        activeEntryId.set(row.id);
                        const was = listening() === row.id;
                        cancelBinding();
                        if (was || !row.action) return;
                        const started = og.input.startCapture(world, { action: row.action });
                        if (!started.ok) throw new Error(started.reason);
                        bindingEvent = e;
                        listening.set(row.id);
                      }}
                    >
                      <Text class="@Layout.viewport font-semibold group-data-listening/row:text-hud-accent-fg">{entry().name}</Text>
                      <Show when={listening() === entry().id} fallback={<InputGlyph class="justify-self-end" action={entry().action} size="lg" />}>
                        <Text class="justify-self-end font-semibold text-hud-accent-fg whitespace-nowrap">{t("screen.settings.pressAKey")}</Text>
                      </Show>
                    </Button>
                  </Show>
                </View>
              )}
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
          <View class="@Layout.content flex-row flex-wrap items-center justify-end gap-y-2 gap-x-3 pt-1 border-t border-border-muted @max-reflow/settings-body:@Layout.grid @max-reflow/settings-body:grid-cols-2">
            <Show when={props.note !== ""}>
              <Text class="me-auto text-caption text-fg-muted line-clamp-2 @max-reflow/settings-body:col-span-full phone-landscape:hidden">{props.note}</Text>
            </Show>
            <Show when={props.onDefaults}>
              <Button class="@max-reflow/settings-body:w-full" onPress={(e) => props.onDefaults?.(e)}>
                <Text>{t("screen.settings.defaults")}</Text>
              </Button>
            </Show>
            <Show when={props.onRevert}>
              <Button class="min-w-3xl @max-reflow/settings-body:min-w-0 @max-reflow/settings-body:w-full" onPress={(e) => props.onRevert?.(e)} disabled={!props.pending}>
                <Text>{t("screen.settings.revert")}</Text>
              </Button>
            </Show>
            <Show when={props.onApply}>
              <Button variant="primary" class="min-w-3xl @max-reflow/settings-body:col-span-full @max-reflow/settings-body:w-full" disabled={!props.pending} onPress={(e) => props.onApply?.(e)}>
                <Text>{t("screen.settings.apply")}</Text>
              </Button>
            </Show>
          </View>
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
export const actions = {"confirm":"Select","back":"Back","tabNext":"Next page","tabPrev":"Previous page"} as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = {"name":"settings","layer":"menu","focus":"Tree","under":"dim","input":"menu","pause":false,"capture":true,"remember":true,"back":"back"} as const;
