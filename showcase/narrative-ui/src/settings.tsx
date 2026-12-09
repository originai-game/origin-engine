import { og } from "@origingame/engine";
import { Text, View, t, useRead, useStore, useWorld } from "@origingame/engine/ui";
import { Button, Dialog, KeybindCapture, Select, Slider, Switch, TextField, Tooltip } from "@origingame/engine/ui/controls";
import { busVolume } from "./audio.ts";
import { requestRebind } from "./controls.ts";
import { STUDY_LOCALES, requestLocale } from "./locale.ts";
import { Preferences } from "./preferences.ts";
import { request, type NarrativeUiStores } from "./ui.tsx";

const LANGUAGE_NAMES: Readonly<Record<string, string>> = { en: "English", "zh-CN": "中文", ar: "العربية" };

/** The settings screen: volumes, scene pace, text size, motion, language, the inspector's name and the skip key. */
export function SettingsDialog(props: { ui: NarrativeUiStores }) {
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
      skipKey: og.input.glyph(w, "skip", "keyboardMouse")?.control ?? "",
    };
  });
  const prefs = () => read() ?? { master: 1, music: 1, voice: 1, pace: 1, textScale: 1, reducedMotion: false, locale: "en", inspector: "", skipKey: "" };
  const percent = (v: number) => og.ui.formatNumber(Math.round(v * 100), { suffix: "%" });
  const row = "flex-col gap-y-1 w-full";

  return (
    <Dialog
      id="settings-dialog"
      open={open()}
      onClose={() => ui.settingsOpen.set(false)}
      title={t("shell.settings")}
      size="md"
      showClose
    >
      <View class="flex-col gap-y-4 w-full">
        <Slider showLabel id="volume-master" label={t("shell.volume")} min={0} max={1.5} step={0.05} value={prefs().master} formatValue={percent} onValueChange={(v: number) => request(world, "volume.master", String(v))} />
        <Slider showLabel id="volume-music" label={t("shell.music")} min={0} max={1.5} step={0.05} value={prefs().music} formatValue={percent} onValueChange={(v: number) => request(world, "volume.music", String(v))} />
        <Slider showLabel id="volume-voice" label={t("shell.voice")} min={0} max={1.5} step={0.05} value={prefs().voice} formatValue={percent} onValueChange={(v: number) => request(world, "volume.voice", String(v))} />
        <Slider showLabel id="scene-pace" label={t("shell.pace")} min={0.5} max={2} step={0.25} value={prefs().pace} formatValue={(v: number) => og.ui.formatNumber(v, { decimals: 2, suffix: "×" })} onValueChange={(v: number) => request(world, "pace", String(v))} />
        <Slider showLabel id="text-scale" label={t("shell.textScale")} min={0.85} max={1.3} step={0.05} value={prefs().textScale} formatValue={percent} onValueChange={(v: number) => request(world, "textScale", String(v))} />
        <Switch id="reduced-motion" label={t("shell.reducedMotion")} description={t("shell.reducedMotion.about")} checked={prefs().reducedMotion} onCheckedChange={(on: boolean) => request(world, "reducedMotion", on ? "on" : "off")}>
          <Text class="font-sans text-sm text-amber-100">{t("shell.reducedMotion")}</Text>
        </Switch>
        <View class={row}>
          <Text class="font-sans text-sm text-amber-100">{t("shell.language")}</Text>
          <Select
            id="language"
            label={t("shell.language")}
            value={prefs().locale}
            options={STUDY_LOCALES.map((l) => ({ value: l, label: LANGUAGE_NAMES[l] ?? l }))}
            onValueChange={(l: string) => requestLocale(world, l)}
          />
        </View>
        <TextField
          id="inspector-name"
          label={t("shell.inspector")}
          description={t("shell.inspector.about")}
          defaultValue={prefs().inspector}
          maxLength={24}
          onSubmit={(e) => request(world, "inspector", String((e as { value?: string }).value ?? ""))}
          onValueChange={(v: string) => request(world, "inspector", v)}
        />
        <View class="flex-row items-center justify-between gap-x-3 w-full">
          <Tooltip text={t("shell.rebind.about")} placement="top">
            <Text class="font-sans text-sm text-amber-100">{t("shell.rebind")}</Text>
          </Tooltip>
          <KeybindCapture
            id="rebind-skip"
            label={t("shell.rebind")}
            action="skip"
            value={prefs().skipKey}
            listeningLabel={t("shell.rebind.listening")}
            onCapture={(key: string) => requestRebind(world, "skip", key)}
          />
          <Button id="reset-keys" size="sm" variant="ghost" onPress={() => request(world, "resetBindings")} label={t("shell.rebind.reset")}>
            <Text class="font-sans text-xs text-amber-200/90">{t("shell.rebind.reset")}</Text>
          </Button>
        </View>
      </View>
    </Dialog>
  );
}
