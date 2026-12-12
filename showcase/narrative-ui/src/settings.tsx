import { og } from "@origingame/engine";
import { Show, t, useRead, useStore, useWorld } from "@origingame/engine/ui";
import { BindingList, MenuPage, Select, SettingRow, Slider, Switch, TextField, type BindingEntry } from "@origingame/engine/ui/controls";
import { busVolume } from "./audio.ts";
import { REBINDABLE, requestRebind } from "./controls.ts";
import { STUDY_LOCALES, requestLocale } from "./locale.ts";
import { Preferences } from "./preferences.ts";
import { request, type NarrativeUiStores } from "./ui.tsx";

const LANGUAGE_NAMES: Readonly<Record<string, string>> = { en: "English", "zh-CN": "中文", ar: "العربية" };

/** The keys the controls section lists, in order: the action, its name and what it does. Those not in REBINDABLE show locked. */
const KEYS: readonly { action: string; label: string; about?: string }[] = [
  { action: "skip", label: "shell.rebind", about: "shell.rebind.about" },
  { action: "journal", label: "study.journal.open" },
  { action: "replay", label: "study.wheel.replay" },
  { action: "advance", label: "study.hint.continue" },
  { action: "wheel", label: "study.hint.wheel" },
  { action: "locale_cycle", label: "shell.language" },
];

/** The settings page: the case's language, pace, text and name; the mix; the keys. */
export function SettingsPage(props: { ui: NarrativeUiStores }) {
  const world = useWorld();
  const ui = props.ui;
  const open = useStore(ui.settingsOpen);
  const read = useRead((w) => {
    const p = w.resource(Preferences);
    return {
      master: busVolume(w, "master"),
      music: busVolume(w, "music"),
      voice: busVolume(w, "voice"),
      pace: p.ok ? p.value.pace : 1,
      textScale: p.ok ? p.value.textScale : 1,
      reducedMotion: p.ok ? p.value.reducedMotion : false,
      locale: og.i18n.locale(w).active,
      inspector: String(og.story.get(w, "inspector") ?? ""),
      keys: KEYS.map((k) => og.input.glyph(w, k.action, "keyboardMouse")?.control ?? ""),
    };
  });
  const prefs = () => read() ?? { master: 1, music: 1, voice: 1, pace: 1, textScale: 1, reducedMotion: false, locale: "en", inspector: "", keys: KEYS.map(() => "") };
  const percent = (v: number) => og.ui.formatNumber(Math.round(v * 100), { suffix: "%" });
  const bindings = (): BindingEntry[] =>
    KEYS.map((k, i) => ({
      action: k.action,
      label: t(k.label),
      control: prefs().keys[i] ?? "",
      locked: !REBINDABLE.includes(k.action),
      description: k.about ? t(k.about) : undefined,
    }));
  const volume = (id: string, bus: "master" | "music" | "voice", label: string) => (
    <SettingRow label={t(label)} description={t(`${label}.about`)}>
      <Slider id={id} label={t(label)} class="w-full" min={0} max={1.5} step={0.05} value={prefs()[bus]} readout="inline" formatValue={percent} onValueChange={(v: number) => request(world, `volume.${bus}`, String(v))} />
    </SettingRow>
  );

  return (
    <MenuPage
      id="settings-page"
      open={open()}
      onClose={() => ui.settingsOpen.set(false)}
      title={t("shell.settings")}
      kicker={t("study.title")}
      sections={[
        { value: "general", label: t("shell.general") },
        { value: "audio", label: t("shell.audio") },
        { value: "controls", label: t("shell.controls") },
      ]}
    >
      {(section) => (
        <>
          <Show when={section() === "general"}>
            <SettingRow label={t("shell.language")} description={t("shell.language.about")}>
              <Select
                id="language"
                label={t("shell.language")}
                class="w-full"
                value={prefs().locale}
                options={STUDY_LOCALES.map((l) => ({ value: l, label: LANGUAGE_NAMES[l] ?? l }))}
                onValueChange={(l: string) => requestLocale(world, l)}
              />
            </SettingRow>
            <SettingRow label={t("shell.pace")} description={t("shell.pace.about")}>
              <Slider id="scene-pace" label={t("shell.pace")} class="w-full" min={0.5} max={2} step={0.25} value={prefs().pace} readout="inline" formatValue={(v: number) => og.ui.formatNumber(v, { decimals: 2, suffix: "×" })} onValueChange={(v: number) => request(world, "pace", String(v))} />
            </SettingRow>
            <SettingRow label={t("shell.textScale")} description={t("shell.textScale.about")}>
              <Slider id="text-scale" label={t("shell.textScale")} class="w-full" min={0.85} max={1.3} step={0.05} value={prefs().textScale} readout="inline" formatValue={percent} onValueChange={(v: number) => request(world, "textScale", String(v))} />
            </SettingRow>
            <SettingRow label={t("shell.reducedMotion")} description={t("shell.reducedMotion.about")}>
              <Switch id="reduced-motion" label={t("shell.reducedMotion")} checked={prefs().reducedMotion} onCheckedChange={(on: boolean) => request(world, "reducedMotion", on ? "on" : "off")} />
            </SettingRow>
            <SettingRow label={t("shell.inspector")} description={t("shell.inspector.about")}>
              <TextField
                id="inspector-name"
                label={t("shell.inspector")}
                class="w-full"
                defaultValue={prefs().inspector}
                maxLength={24}
                onSubmit={(e) => request(world, "inspector", String((e as { value?: string }).value ?? ""))}
                onValueChange={(v: string) => request(world, "inspector", v)}
              />
            </SettingRow>
          </Show>
          <Show when={section() === "audio"}>
            {volume("volume-master", "master", "shell.volume")}
            {volume("volume-music", "music", "shell.music")}
            {volume("volume-voice", "voice", "shell.voice")}
          </Show>
          <Show when={section() === "controls"}>
            <BindingList
              id="keys"
              bindings={bindings()}
              listeningLabel={t("shell.rebind.listening")}
              onRebind={(action, control) => requestRebind(world, action, control)}
              onReset={() => request(world, "resetBindings")}
              resetId="reset-keys"
              resetLabel={t("shell.rebind.reset")}
            />
          </Show>
        </>
      )}
    </MenuPage>
  );
}
