import { og, type World } from "@origingame/engine";
import { For, Scroll, Show, Text, View, createEffect, createToastQueue, mount, setSkin, t, useClock, useRead, useResource, useStore, useWorld } from "@origingame/engine/ui";
import { BindingList, Button, ChoiceList, DialogueBox, Hud, Listbox, MenuEntry, MenuList, MenuPage, RadialMenu, Screen, Select, SettingRow, Slider, Switch, Tab, Tabs, TextField, Toaster, defineScreenStack } from "@origingame/engine/ui/controls";
import { SKIN } from "./skin.ts";
import { LOCALES, Preferences, Saves, ask, figures } from "./main.ts";

export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: false, hud: true },
    // The case's file lies over the play screen, which its world waits under; the wheel turns while play goes on.
    journal: { hud: false, open: { action: "journal", from: "playing" }, transition: "slide" },
    wheel: { world: "run", open: { action: "wheel", from: "playing", hold: true } },
  },
});

const NAMES: Readonly<Record<string, string>> = { en: "English", "zh-CN": "中文", ar: "العربية" };
const ENTRIES = ["ledger", "seal", "cipher"] as const;

export function stores(world: World) {
  const scope = og.ui.scope(world, "ui-text", { session: true });
  return {
    scope,
    settings: scope.writable("settings", false),
    tab: scope.writable("tab", "clues"),
    entry: scope.writable("entry", ""),
    /** The case the slot holds. */
    found: scope.writable<{ text: string; clues: number } | null>("found", null),
  };
}
type Stores = ReturnType<typeof stores>;

function SettingsPage(props: { ui: Stores }) {
  const world = useWorld();
  const open = useStore(props.ui.settings);
  const prefs = useResource(Preferences);
  const now = useRead((w) => {
    const audio = w.resource(og.Audio);
    return { locale: og.i18n.locale(w).active, music: audio.ok ? audio.value.music : 1, skip: og.input.glyph(w, "skip", "keyboardMouse")?.control ?? "", journal: og.input.glyph(w, "journal", "keyboardMouse")?.control ?? "" };
  });
  const percent = (v: number) => og.ui.formatNumber(Math.round(v * 100), { suffix: "%" });
  return (
    <MenuPage id="settings-page" open={open()} onClose={() => props.ui.settings.set(false)} title={t("case.settings")}
      sections={["general", "audio", "controls"].map((value) => ({ value, label: t(`case.${value}`) }))}>
      {(section) => (
        <>
          <Show when={section() === "general"}>
            <SettingRow label={t("case.language")} description={t("case.language.about")}>
              <Select id="language" label={t("case.language")} class="w-full" value={now()?.locale ?? "en"} options={LOCALES.map((l) => ({ value: l, label: NAMES[l]! }))} onValueChange={(l: string) => ask(world, "locale", l)} />
            </SettingRow>
            <SettingRow label={t("case.textScale")} description={t("case.textScale.about")}>
              <Slider id="text-scale" label={t("case.textScale")} class="w-full" min={0.85} max={1.3} step={0.05} value={prefs()?.textScale ?? 1} readout="inline" formatValue={percent} onValueChange={(v: number) => ask(world, "textScale", String(v))} />
            </SettingRow>
            <SettingRow label={t("case.motion")} description={t("case.motion.about")}>
              <Switch id="reduced-motion" label={t("case.motion")} checked={prefs()?.reducedMotion ?? false} onCheckedChange={(on: boolean) => ask(world, "motion", on ? "on" : "off")} />
            </SettingRow>
            <SettingRow label={t("case.name")} description={t("case.name.about")}>
              <TextField id="name" label={t("case.name")} class="w-full" defaultValue={prefs()?.name ?? ""} maxLength={24} onValueChange={(v: string) => ask(world, "name", v)} />
            </SettingRow>
          </Show>
          <Show when={section() === "audio"}>
            <SettingRow label={t("case.music")} description={t("case.music.about")}>
              <Slider id="music" label={t("case.music")} class="w-full" min={0} max={1.5} step={0.05} value={now()?.music ?? 1} readout="inline" formatValue={percent} onValueChange={(v: number) => ask(world, "music", String(v))} />
            </SettingRow>
          </Show>
          <Show when={section() === "controls"}>
            <BindingList id="keys" listeningLabel={t("case.listening")} resetId="reset-keys" resetLabel={t("case.reset")}
              bindings={[
                { action: "skip", label: t("case.rebind.skip"), control: now()?.skip ?? "" },
                { action: "journal", label: t("case.journal"), control: now()?.journal ?? "", locked: true },
              ]}
              onRebind={(_action, control) => ask(world, "rebind", control)} onReset={() => ask(world, "reset")} />
          </Show>
        </>
      )}
    </MenuPage>
  );
}

function Journal(props: { ui: Stores }) {
  const world = useWorld();
  const tab = useStore(props.ui.tab);
  const entry = useStore(props.ui.entry);
  const written = useRead(figures);
  return (
    <View part="page" role="region" label={t("case.journal.title")} class="absolute end-3 inset-y-3 w-[46%] flex-col p-3 pointer-events-auto">
      <View class="flex-row items-center justify-between">
        <Text role="heading" level={2} part="page-title">{t("case.journal.title")}</Text>
        <Text part="note">{written()?.clues}</Text>
        <Button id="close-journal" size="sm" label={t("case.journal")} onPress={() => screens.request(world, "back")}>
          <Text class="text-sm">{t("case.journal")}</Text>
        </Button>
      </View>
      <Tabs value={tab()} onValueChange={(v: string) => props.ui.tab.set(v)} label={t("case.journal.title")}>
        {["clues", "notes"].map((value) => <Tab value={value} autofocus={value === tab()}><Text class="text-sm">{t(`case.tab.${value}`)}</Text></Tab>)}
      </Tabs>
      <Scroll class="flex-1 min-h-0" contentClass="flex-col py-2">
        <Show when={tab() === "clues"} fallback={<Text part="entry" class="text-start">{written()?.charter}</Text>}>
          <Listbox.Root id="entries" items={[...ENTRIES]} value={entry()} valueText={entry() ? t(`case.entry.${entry()}`) : ""} onValueChange={(id: string) => props.ui.entry.set(id)} label={t("case.tab.clues")}>
            <For each={[...ENTRIES]} key={(id) => id}>
              {(id) => (
                <Listbox.Item id={id()} class="w-full items-start">
                  <View class="flex-1 min-w-0 flex-col">
                    <Text part="entry" class="text-start">{t(`case.entry.${id()}`)}</Text>
                    <Text part="entry-line" class="text-start">{t(`case.entry.${id()}.about`)}</Text>
                  </View>
                </Listbox.Item>
              )}
            </For>
          </Listbox.Root>
        </Show>
      </Scroll>
    </View>
  );
}

function Play() {
  const world = useWorld();
  const prefs = useResource(Preferences);
  const saves = useResource(Saves);
  const clock = useClock();
  const toasts = createToastQueue({ now: () => clock().tick * clock().dt, max: 1 });
  createEffect<number>((before) => {
    const kept = saves()?.kept ?? 0;
    if (before !== undefined && kept > before) toasts.add({ title: t("case.saved"), tone: "info", duration: 2.5 });
    return kept;
  });
  return (
    <Hud stack={screens} topEnd={() => (
      <Button id="open-journal" size="sm" class="pointer-events-auto" label={t("case.journal")} onPress={() => screens.request(world, "push", "journal")}>
        <Text class="text-sm">{t("case.journal")}</Text>
      </Button>
    )}>
      <Toaster queue={toasts} position="top-start" dismissible={false} label={t("case.notices")} />
      <DialogueBox speaker={t("case.speaker")} markup={t("case.line", { name: prefs()?.name ?? "" })}>
        <ChoiceList actions={["file"]} onChoose={() => ask(world, "file")}
          choices={["file", "pocket"].map((id, index) => ({ index, text: t(`case.choice.${id}`), kind: "", enabled: true }))} />
      </DialogueBox>
    </Hud>
  );
}

export function mountUi(world: World): void {
  setSkin(world, SKIN);
  const ui = stores(world);
  const pick = (id: string) => {
    if (id === "journal") screens.request(world, "replace", "journal");
    else screens.request(world, "back");
    if (id === "settings") ui.settings.set(true);
  };
  mount(world, () => <Play />, {}, { layer: "hud" });
  mount(world, () => {
    const found = useStore(ui.found);
    return (
      <View class="absolute inset-0 pointer-events-none" focusGroup="wrap" focusMemory label={t("case.title")}>
        <Screen stack={screens} name="title" class="justify-center items-start ps-[7%]">
          <Text role="heading" level={1} part="title" class="text-start">{t("case.title")}</Text>
          <MenuList wrap label={t("case.title")} class="flex-row">
            <MenuEntry id="new" label={t("case.new")} autofocus onPress={() => screens.request(world, "go", "playing")} />
            <Show when={found() !== null}>
              <MenuEntry id="continue" label={t("case.continue")} line={t("case.continue.about", { clues: found()?.clues ?? 0 })} onPress={() => ask(world, "continue")} />
            </Show>
            <MenuEntry id="settings" label={t("case.settings")} onPress={() => ui.settings.set(true)} />
          </MenuList>
        </Screen>
        <Screen stack={screens} name="journal" onBack={() => screens.request(world, "back")}><Journal ui={ui} /></Screen>
        <Screen stack={screens} name="wheel" class="items-center justify-center">
          <RadialMenu id="wheel" label={t("case.actions")} onPick={pick} items={["journal", "replay", "skip", "settings"].map((id) => ({ id, label: t(`case.${id}`) }))} />
        </Screen>
        <SettingsPage ui={ui} />
      </View>
    );
  }, {}, { layer: "menu" });
}
