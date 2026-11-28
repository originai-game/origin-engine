// Customize copy in content/strings/; the menus' key art and logo are the art slots in shell-state.ts (SHELL_ART).
// Keep the built-in screens: they supply responsive layout, focus and input semantics.
import { og, type World, type Texture } from "@origingame/engine";
import { View, Text, Show, mount, useStore, t, formatDuration } from "@origingame/engine/ui";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { ToastStack } from "@origingame/engine/ui/controls/toast.tsx";
import { TitleScreen } from "@origingame/engine/ui/screens/title.tsx";
import { MainMenuScreen } from "@origingame/engine/ui/screens/main-menu.tsx";
import { PauseScreen } from "@origingame/engine/ui/screens/pause.tsx";
import { SettingsScreen } from "@origingame/engine/ui/screens/settings.tsx";
import { SaveLoadScreen } from "@origingame/engine/ui/screens/save-load.tsx";
import { LoadingScreen } from "@origingame/engine/ui/screens/loading.tsx";
import { ControlsScreen } from "@origingame/engine/ui/screens/controls.tsx";
import { CreditsScreen } from "@origingame/engine/ui/screens/credits.tsx";
import { Confirm } from "@origingame/engine/ui/screens/confirm.tsx";
import { shellConfig } from "./shell-config.ts";
import { shellStores, shellReset, sendShell } from "./shell-state.ts";
import "./shell-locales.ts";

export function mountShell(world: World) {
  const stores = shellStores(world);
  shellReset(world);
  mount(world, () => {
    const view = useStore(stores.view), saved = useStore(stores.saved);
    const settings = useStore(stores.settings);
    const played = useStore(stores.played), slot = useStore(stores.slot);
    // Language tags as their own names (English, 中文); the setting keeps the tag.
    const names = shellConfig.languageNames as Record<string, string>;
    const tagOf = (name: string) => shellConfig.lang.find((l) => names[l] === name) ?? name;
    const send = (action: string, value = "") => sendShell(world, action, value);
    const art = useStore(stores.art);
    const confirm = useStore(stores.confirm), loading = useStore(stores.loading);
    const listening = useStore(stores.listening), credits = useStore(stores.credits);
    // Every action but the UI's own, with its keyboard and pad glyphs.
    const bindings = () => (listening(), settings(), og.input.actions(world)).filter((a) => a.actionMap !== "ui").map((a) => ({
      id: a.name, label: a.label !== a.name ? a.label : t(a.name), locked: a.locked,
      key: og.input.glyph(world, a.name, "keyboardMouse")?.text ?? "",
      pad: og.input.glyph(world, a.name, "xbox")?.text ?? "",
    }));
    const keyArt = () => art().keyArt as Texture | 0;
    const identity = () => ({ keyArt: keyArt(), logo: art().logo as Texture | 0, name: shellConfig.name, version: "" });
    // Only built-in screens and controls: each brings its own ground, motion
    // and focus. TitleScreen and MainMenuScreen set scheme-dark over key art;
    // the rest inherit the game's configured theme scheme.
    return <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label={shellConfig.name}>
      <Show when={view() === "title"}>
        <View class="absolute inset-0" modal>
          <TitleScreen {...identity()} legal="" onStart={() => send("menu")} />
        </View>
      </Show>
      <Show when={view() === "menu"}>
        <View class="absolute inset-0" modal>
          <MainMenuScreen {...identity()} canContinue={saved()} saveLine={t("screen.pause.Played", { played: formatDuration(slot().played) })} news=""
            onNewGame={() => send("new")} onContinue={() => send("load")}
            onSettings={() => send("settings")} onCredits={() => send("credits")} />
        </View>
      </Show>
      <Show when={view() === "playing"}>
        <View class="absolute top-4 right-4 mt-[env(hud-inset-top)] mr-[env(hud-inset-right)]">
          <Button onPress={() => send("pause")} label={t("shell.pause")}><Text>{t("shell.pause")}</Text></Button>
        </View>
      </Show>
      <Show when={view() === "paused"}>
        <View class="absolute inset-0" modal>
          <PauseScreen objective="" played={played()} canSave={og.platform.supports(world, "store.set")}
            onResume={() => send("resume")} onSettings={() => send("settings")}
            onSave={() => send("save-menu")} onLoad={() => send("load-menu")}
            onControls={() => send("controls")} onQuitToMenu={() => send("ask", "quit-to-menu")} />
          <Confirm open={confirm() === "quit-to-menu"} danger title={t("shell.quitToMenu")} body={t("shell.quitToMenu.about")}
            confirm={t("shell.quitToMenu.confirm")} cancel={t("shell.cancel")}
            onConfirm={() => send("confirm")} onCancel={() => send("cancel")} />
        </View>
      </Show>
      <Show when={view() === "settings"}>
        <View class="absolute inset-0" modal>
          <SettingsScreen note="" pages={[{ id: "general", name: t("shell.general") }]} page="general" pending={false}
            entries={[
              { id: "volume", page: "general", name: t("shell.volume"), description: t("shell.volume.about"), kind: "range", value: settings().volume, min: 0, max: 1, step: 0.05 },
              { id: "textScale", page: "general", name: t("shell.textScale"), description: t("shell.textScale.about"), kind: "range", value: settings().textScale, min: 1, max: 1.5, step: 0.1 },
              { id: "reducedMotion", page: "general", name: t("shell.reducedMotion"), description: t("shell.reducedMotion.about"), kind: "toggle", value: settings().reducedMotion },
              { id: "language", page: "general", name: t("shell.language"), description: t("shell.language.about"), kind: "select", value: names[settings().language] ?? settings().language, options: shellConfig.lang.map((l) => names[l] ?? l) },
            ]}
            onChange={(_, id, value) => send("setting", JSON.stringify({ id, value: id === "language" ? tagOf(String(value)) : value }))}
            onDefaults={() => send("defaults")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "loading"}>
        <View class="absolute inset-0" modal>
          <LoadingScreen keyArt={keyArt()} place={shellConfig.name} tip={t("shell.tip")} progress={loading().progress} ready={loading().progress >= 1} />
        </View>
      </Show>
      <Show when={view() === "controls"}>
        <View class="absolute inset-0" modal>
          <ControlsScreen bindings={bindings()} listening={listening()} hidePad={shellConfig.input === "touch"}
            onRebind={(_, id, device) => send("rebind", `${id}:${device}`)} onReset={() => send("reset-bindings")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "credits"}>
        <View class="absolute inset-0" modal>
          <CreditsScreen sections={[]} offset={credits()} keyArt={keyArt()} logo={art().logo as Texture | 0}
            onFaster={() => send("faster")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "save" || view() === "load"}>
        <View class="absolute inset-0" modal>
          <SaveLoadScreen mode={view()} selected="progress"
            slots={[{ id: "progress", title: shellConfig.name, place: "", played: slot().played, date: "", auto: false, empty: !saved(), thumb: keyArt() }]}
            onBack={() => send("back")} onSelect={() => {}}
            onSave={() => send("save")} onLoad={() => send("load")} />
        </View>
      </Show>
    </View>;
  }, {}, { layer: "menu" });
  mount(world, () => {
    const notice = useStore(stores.notice);
    return <ToastStack toasts={notice() === "" ? [] : [{ id: notice(), title: t(notice()), tone: notice() === "shell.failed" ? "danger" : undefined }]}
      onDismiss={() => sendShell(world, "dismiss")} />;
  }, {}, { layer: "toast" });
}
