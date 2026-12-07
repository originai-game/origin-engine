// Core shell UI: demonstrates useResource (sim state) vs useStore (UI session state).
import { og, type Texture, type World } from "@origingame/engine";
import { Show, Text, View, formatDuration, mount, packClass, t, useResource, useStore, type UiChild } from "@origingame/engine/ui";
import { Button, Dialog, HudDock, HudStage, MenuEntry, MenuList, ScreenFooter, ScreenHold, ScreenStage } from "@origingame/engine/ui/controls";
import { LoadingPanel, SettingsPanel, Wordmark } from "@origingame/engine/ui/game";
import { shellConfig } from "./shell-config.ts";
import { applySettings, defaultSettings, sendShell, shellReset, shellStores } from "./shell-state.ts";
import screenRoutes from "./shell-routes.tsx";
import "./shell-locales.ts";

export function mountShell(world: World, playingHud?: () => UiChild, playingTouch?: () => UiChild) {
  const stores = shellStores(world); shellReset(world);
  mount(world, () => <Show when={useStore(stores.stack)().at(-1) === "playing"}><HudStage touch={playingTouch}>
    <HudDock slot="pause" fallbackZone="top-end" order={-10}><Button class="hidden pointer-coarse:flex" onPress={() => sendShell(world, "pause")} label={t("shell.pause")}><Text>{t("shell.pause")}</Text></Button></HudDock>
    {playingHud?.()}
  </HudStage></Show>, {}, { layer: "hud" });
  mount(world, () => {
    const stack = useStore(stores.stack), settings = useStore(stores.settings), art = useStore(stores.art), confirm = useStore(stores.confirm), loading = useStore(stores.loading);
    const simTime = useResource(og.Time);
    const view = () => stack().at(-1)!, open = (n: string) => stack().includes(n), layer = (n: string) => (view() === n ? "absolute inset-0" : "hidden");
    const names = shellConfig.languageNames as Record<string, string>;
    const tagOf = (label: string) => shellConfig.lang.find((l) => names[l] === label) ?? label;
    const keyArt = () => art().keyArt as Texture | 0, backdrop = () => (art().keyArt === 0 ? "scene" as const : art().keyArt as Texture), logo = () => art().logo as Texture | 0;
    const toMenu = () => sendShell(world, "menu"), resume = () => sendShell(world, "resume");
    return <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label={shellConfig.name}>
      <Show when={stack().includes("playing") && view() !== "playing"}><ScreenHold /></Show>
      {Object.entries(screenRoutes).map(([name, Screen]) => <Show when={open(name)}><View class={layer(name)} modal focusGroup="stop" focusMemory onAction={{ back: () => sendShell(world, "back") }}><Screen /></View></Show>)}
      <Show when={open("title")}><View class={layer("title")} modal focusGroup="stop" focusMemory>
        <ScreenStage stageClass="@container/stage" screen="title" arrangement="center" keyArt={backdrop()} onPress={toMenu} onAction={{ confirm: toMenu, start: toMenu }}>
          <View class="@Layout.fill items-center justify-center gap-y-3xl">
            <Wordmark name={shellConfig.name} logo={logo()} size="hero" />
            <Button variant="ghost" size="lg" autofocus onPress={toMenu} label={t("shell.pressStart")}>
              <Text class="pointer-coarse:hidden animate-breathe text-xl font-semibold text-stage-fg text-shadow-lift">{t("shell.pressStart")}</Text>
              <Text class="hidden pointer-coarse:flex animate-breathe text-xl font-semibold text-stage-fg text-shadow-lift">{t("shell.tapStart")}</Text>
            </Button>
          </View>
        </ScreenStage>
      </View></Show>
      <Show when={open("menu")}><View class={layer("menu")} modal focusGroup="stop" focusMemory>
        <ScreenStage stageClass="@container/stage" screen="menu" keyArt={backdrop()} veil="side" mainClass="items-start justify-center gap-y-2xl" footer={() => <ScreenFooter hints={[{ action: "confirm", label: t("shell.select") }]} />}>
          <Wordmark name={shellConfig.name} logo={logo()} align="start" size="menu" />
          <MenuList label={shellConfig.name}>
            <MenuEntry id="new" label={t("shell.newGame")} autofocus onPress={() => sendShell(world, "new")} />
            <MenuEntry id="settings" label={t("shell.settings")} onPress={() => sendShell(world, "show", "settings")} />
          </MenuList>
        </ScreenStage>
      </View></Show>
      <Show when={open("loading")}><View class={layer("loading")} modal focusGroup="stop" focusMemory>
        <LoadingPanel keyArt={keyArt()} place={shellConfig.name} tip={t("shell.tip")} progress={loading().progress} ready={loading().progress >= 1} />
      </View></Show>
      <Show when={open("paused")}><View class={layer("paused")} modal focusGroup="stop" focusMemory>
        <ScreenStage stageClass="@container/stage" screen="paused" veil="side" mainClass="items-start justify-center gap-y-xl" onAction={{ back: resume, start: resume }}
          footer={() => <ScreenFooter hints={[{ action: "confirm", label: t("shell.select") }, { action: "back", label: t("shell.resume"), onPress: resume }]} />}>
          <View class="gap-y-xs">
            <Text role="heading" level={1} class={`text-display-xl ${packClass("Screen", "heading")}`}>{t("shell.paused")}</Text>
            <Text class={packClass("Screen", "note")}>{t("shell.played", { played: formatDuration(simTime()?.elapsed ?? 0) })}</Text>
          </View>
          <MenuList wrap label={t("shell.paused")}>
            <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={resume} />
            <MenuEntry id="settings" label={t("shell.settings")} size="md" onPress={() => sendShell(world, "show", "settings")} />
            <MenuEntry id="quit-to-menu" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={() => stores.confirm.set("quit-to-menu")} />
          </MenuList>
        </ScreenStage>
        <Dialog open={confirm() === "quit-to-menu"} title={t("shell.quitToMenu")} description={t("shell.quitToMenu.about")} onClose={() => stores.confirm.set("")}
          actions={<><Button variant="neutral" onPress={() => stores.confirm.set("")}><Text>{t("shell.cancel")}</Text></Button><Button variant="danger" autofocus onPress={() => { stores.confirm.set(""); toMenu(); }}><Text>{t("shell.quitToMenu.confirm")}</Text></Button></>} />
      </View></Show>
      <Show when={open("settings")}><View class={layer("settings")} modal focusGroup="stop" focusMemory>
        <SettingsPanel note="" pages={[{ id: "general", name: t("shell.general") }]} page="general" pending={false}
          entries={[
            ...(["volume", "music", "effects"] as const).map((id) => ({ id, page: "general", name: t(`shell.${id}`), description: t(`shell.${id}.about`), kind: "range" as const, value: settings()[id], min: 0, max: 1, step: 0.05 })),
            { id: "textScale", page: "general", name: t("shell.textScale"), description: t("shell.textScale.about"), kind: "range", value: settings().textScale, min: 1, max: 1.5, step: 0.1, format: (v) => `${Math.round(v * 100)}%` },
            { id: "reducedMotion", page: "general", name: t("shell.reducedMotion"), description: t("shell.reducedMotion.about"), kind: "toggle", value: settings().reducedMotion },
            { id: "language", page: "general", name: t("shell.language"), description: t("shell.language.about"), kind: "select", value: names[settings().language] ?? settings().language, options: shellConfig.lang.map((l) => names[l] ?? l) },
          ]}
          onChange={(_, id, val) => applySettings(world, { ...settings(), [id]: id === "language" ? tagOf(String(val)) : val })}
          onDefaults={() => applySettings(world, defaultSettings())} onBack={() => sendShell(world, "back")} />
      </View></Show>
    </View>;
  }, {}, { layer: "menu" });
  return stores;
}
