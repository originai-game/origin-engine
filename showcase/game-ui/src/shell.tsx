// Customize copy in content/strings/; the menus' key art and logo are the art slots in shell-state.ts (SHELL_ART).
// Keep the built-in screens: they supply responsive layout, focus and input semantics.
import { og, type World, type Texture } from "@origingame/engine";
import { View, Text, Show, mount, useStore, packClass, t, formatDuration, type UiChild } from "@origingame/engine/ui";
import { HudDock, HudStage } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { ScreenFooter } from "@origingame/engine/ui/layout/screen-chrome.tsx";
import { ScreenStage } from "@origingame/engine/ui/layout/screen-stage.tsx";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { Dialog } from "@origingame/engine/ui/controls/dialog.tsx";
import { MenuEntry, MenuList } from "@origingame/engine/ui/controls/menu-list.tsx";
import { ToastStack } from "@origingame/engine/ui/controls/toast.tsx";
import { Currency } from "@origingame/engine/ui/components/base/currency.tsx";
import { Wordmark } from "@origingame/engine/ui/components/base/wordmark.tsx";
import { SettingsPanel } from "@origingame/engine/ui/components/system/settings.tsx";
import { SaveLoadPanel } from "@origingame/engine/ui/components/system/save-load.tsx";
import { LoadingPanel } from "@origingame/engine/ui/components/system/loading.tsx";
import { ControlsPanel } from "@origingame/engine/ui/components/system/controls.tsx";
import { CreditsPanel } from "@origingame/engine/ui/components/system/credits.tsx";
import { FlowChartPanel } from "@origingame/engine/ui/components/flow/flow-chart.tsx";
import { FlowChaptersPanel } from "@origingame/engine/ui/components/flow/flow-chapters.tsx";
import { FlowGalleryPanel } from "@origingame/engine/ui/components/flow/flow-gallery.tsx";
import { shellConfig } from "./shell-config.ts";
import { shellStores, shellReset, sendShell, STYLES, BANNERS } from "./shell-state.ts";
import screenRoutes from "./shell-routes.tsx";
import "./shell-locales.ts";
import type { rpgHud as RpgHudStore } from "./hud-state.ts";

export function mountShell(world: World, rpgHud: ReturnType<typeof RpgHudStore>, playingHud?: () => UiChild, playingTouch?: () => UiChild) {
  const stores = shellStores(world);
  shellReset(world);
  // One registry owns the shell's Pause and every game HUD dock. Keep it on
  // the HUD layer; menus still sit above it and share the original stores.
  mount(world, () => {
    const view = useStore(stores.view);
    return <Show when={view() === "playing"}>
      <HudStage touch={playingTouch}>
        <HudDock slot="pause" fallbackZone="top-end" order={-10}>
          <Button onPress={() => sendShell(world, "pause")} label={t("shell.pause")}><Text>{t("shell.pause")}</Text></Button>
        </HudDock>
        {playingHud?.()}
      </HudStage>
    </Show>;
  }, {}, { layer: "hud" });
  mount(world, () => {
    const view = useStore(stores.view), saved = useStore(stores.saved);
    const settings = useStore(stores.settings);
    const played = useStore(stores.played), slot = useStore(stores.slot);
    const flow = useStore(stores.flow), flowProgress = useStore(stores.flowProgress);
    // Language tags as their own names (English, 中文); the setting keeps the tag.
    const names = shellConfig.languageNames as Record<string, string>;
    const tagOf = (name: string) => shellConfig.lang.find((l) => names[l] === name) ?? name;
    // Selects show translated names; the setting keeps the id.
    const idOf = (prefix: string, ids: readonly string[], name: string) => ids.find((id) => t(`${prefix}.${id}`) === name) ?? name;
    const settingValue = (id: string, value: boolean | number | string) =>
      id === "language" ? tagOf(String(value))
        : id === "style" ? idOf("village.settings.style", STYLES, String(value))
          : id === "banner" ? idOf("village.settings.banner", Object.keys(BANNERS), String(value))
            : value;
    const settingsPage = useStore(stores.settingsPage);
    const send = (action: string, value = "") => sendShell(world, action, value);
    const art = useStore(stores.art);
    const hud = useStore(rpgHud);
    const confirm = useStore(stores.confirm), loading = useStore(stores.loading);
    const listening = useStore(stores.listening), credits = useStore(stores.credits);
    // Every action but the UI's own, with its keyboard and pad glyphs.
    const bindings = () => (listening(), settings(), og.input.actions(world)).filter((a) => a.actionMap !== "ui").map((a) => ({
      id: a.name, label: t(a.name) !== a.name ? t(a.name) : a.label, locked: a.locked,
      key: og.input.glyph(world, a.name, "keyboardMouse")?.text ?? "",
      pad: og.input.glyph(world, a.name, "xbox")?.text ?? "",
    }));
    const keyArt = () => art().keyArt as Texture | 0;
    const identity = () => ({ keyArt: keyArt(), logo: art().logo as Texture | 0, name: t("village.title"), version: "" });
    const hasFlow = () => flow().dialogue !== "";
    const labelFor = (key: string, fallback: string) => {
      if (key === "") return fallback;
      const translated = t(key);
      return translated !== key ? translated : fallback;
    };
    const chartData = () => {
      const dialogue = flow().dialogue;
      if (dialogue === "") return null;
      const res = og.flow.chart(world, dialogue);
      return res.ok ? res.value : null;
    };
    const chartNodes = () => {
      const c = chartData();
      if (!c) return [];
      const f = flow(), prog = flowProgress();
      return c.nodes.map((n) => {
        const seen = prog.seen.includes(n.node);
        const current = n.node === f.current;
        const unlocked = seen || current;
        return {
          id: n.node, x: n.x, y: n.y,
          label: unlocked ? n.title : "???",
          icon: unlocked ? (n.ending ? "crown" : n.chapter ? "flag" : "play") : "lock",
          state: current ? "current" : seen ? "done" : "locked",
          shape: n.ending ? "diamond" : n.chapter ? "square" : "circle",
          team: "",
        };
      });
    };
    const chartLinks = () => {
      const c = chartData();
      if (!c) return [];
      const taken = flowProgress().links;
      return c.links.map((l, i) => ({ id: `${l.from}->${l.to}:${i}`, points: l.points, active: taken.includes(`${l.from}->${l.to}`) }));
    };
    const chartView = (): readonly [number, number, number, number] => {
      const c = chartData();
      return c ? [0, 0, c.width, c.height] : [0, 0, 720, 360];
    };
    const selectedDetail = () => {
      const c = chartData(), f = flow(), prog = flowProgress();
      if (!c || f.selectedNode === "") return { detail: "", canPlay: false };
      const n = c.nodes.find((row) => row.node === f.selectedNode);
      if (!n) return { detail: "", canPlay: false };
      const unlocked = prog.seen.includes(n.node) || n.node === f.current;
      if (!unlocked) return { detail: t("screen.flow-chapters.locked"), canPlay: false };
      const chapter = n.chapter ? labelFor(n.chapter, n.title) : "";
      const detail = chapter !== "" && chapter !== n.title ? `${chapter} · ${n.title}` : n.title;
      return { detail, canPlay: true };
    };
    const chapterRows = () => {
      const c = chartData();
      if (!c) return [];
      const unlocked = flowProgress().chapters;
      return c.nodes.filter((n) => n.chapter !== "").map((n) => ({
        id: n.chapter,
        title: labelFor(n.chapter, n.title),
        thumb: n.poster as Texture | 0,
        locked: unlocked[n.chapter] === undefined,
      }));
    };
    const endingRows = () => {
      const c = chartData();
      if (!c) return [];
      const unlocked = flowProgress().endings;
      return c.nodes.filter((n) => n.ending !== "").map((n) => ({
        id: n.ending,
        title: labelFor(n.ending, n.title),
        thumb: n.poster as Texture | 0,
        locked: unlocked[n.ending] === undefined,
      }));
    };
    const logo = () => art().logo as Texture | 0;
    const canSave = () => og.platform.supports(world, "store.set");
    return <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label={shellConfig.name}>
      {Object.entries(screenRoutes).map(([name, Screen]) => <Show when={view() === name}>
        <View class="absolute inset-0" modal onAction={{ back: () => send("back") }}><Screen /></View>
      </Show>)}
      <Show when={view() === "title"}>
        <View class="absolute inset-0" modal>
          <ScreenStage
            stageClass="@container/stage"
            screen="title"
            arrangement="center"
            keyArt={keyArt()}
            onPress={() => send("menu")}
            onAction={{ confirm: () => send("menu"), start: () => send("menu") }}
          >
            <View class="@Layout.fill items-center justify-center gap-y-3xl">
              <Wordmark name={t("village.title")} logo={logo()} size="hero" />
              <Button variant="ghost" size="lg" autofocus onPress={() => send("menu")} label={t("screen.title.press")}>
                <Text class="pointer-coarse:hidden animate-breathe text-xl font-semibold tracking-wide text-stage-fg text-shadow-lift">{t("screen.title.press")}</Text>
                <Text class="hidden pointer-coarse:flex animate-breathe text-xl font-semibold tracking-wide text-stage-fg text-shadow-lift">{t("screen.title.tap")}</Text>
              </Button>
            </View>
          </ScreenStage>
        </View>
      </Show>
      <Show when={view() === "menu"}>
        <View class="absolute inset-0" modal>
          <ScreenStage
            stageClass="@container/stage"
            screen="menu"
            keyArt="scene"
            veil="side"
            mainClass="items-start justify-center gap-y-2xl"
            footer={() => (
              <ScreenFooter hints={[{ action: "confirm", label: t("screen.common.select") }]}>
                <View class="flex-row items-center gap-x-md">
                  <Text class={packClass("Screen", "note")}>{`Aldric · ${t("village.level", { level: 7 })}`}</Text>
                  <Currency icon="coin" amount={Number(hud().gold)} label={t("village.gold")} />
                </View>
              </ScreenFooter>
            )}
          >
            <Wordmark name={t("village.title")} logo={logo()} tagline={`${t("village.newsBadge")} · ${t("village.news")}`} align="start" size="menu" />
            <MenuList label={t("village.title")}>
              <Show when={saved()}>
                <MenuEntry id="continue" label={t("screen.main-menu.continue")} line={t("screen.pause.Played", { played: formatDuration(slot().played) })} autofocus={saved()} onPress={() => send("load")} />
              </Show>
              <MenuEntry id="new" label={t("screen.main-menu.newGame")} autofocus={!saved()} onPress={() => send("new")} />
              <MenuEntry id="settings" label={t("screen.main-menu.settings")} onPress={() => send("settings")} />
              <MenuEntry id="credits" label={t("screen.main-menu.credits")} minor onPress={() => send("credits")} />
              <Show when={hasFlow()}>
                <View class="gap-y-0.5 pt-sm">
                  <Show when={flow().hasChapters}>
                    <MenuEntry id="chapters" label={t("screen.flow-chapters.title")} onPress={() => send("chapters")} minor />
                  </Show>
                  <MenuEntry id="flowchart" label={t("screen.flow-chart.title")} onPress={() => send("flowchart")} minor />
                  <Show when={flow().hasEndings}>
                    <MenuEntry id="gallery" label={t("screen.flow-gallery.title")} onPress={() => send("gallery")} minor />
                  </Show>
                </View>
              </Show>
            </MenuList>
          </ScreenStage>
        </View>
      </Show>
      <Show when={view() === "paused"}>
        <View class="absolute inset-0" modal>
          <ScreenStage
            stageClass="@container/stage"
            screen="paused"
            veil="side"
            mainClass="items-start justify-center gap-y-xl"
            onAction={{ back: () => send("resume"), start: () => send("resume") }}
            footer={() => (
              <ScreenFooter
                hints={[
                  { action: "confirm", label: t("screen.common.select") },
                  { action: "back", label: t("screen.pause.resume"), onPress: () => send("resume") },
                ]}
              />
            )}
          >
            <View class="gap-y-xs">
              <Text role="heading" level={1} class={`text-display-xl ${packClass("Screen", "heading")}`}>{t("screen.pause.title")}</Text>
              <Text class={packClass("Screen", "note")}>{t("screen.pause.Played", { played: formatDuration(played()) })}</Text>
            </View>
            <MenuList wrap label={t("screen.pause.title")}>
              <MenuEntry id="resume" label={t("screen.pause.resume")} size="md" autofocus onPress={() => send("resume")} />
              <MenuEntry id="settings" label={t("screen.pause.settings")} size="md" onPress={() => send("settings")} />
              <Show when={hasFlow()}>
                <MenuEntry id="flowchart" label={t("screen.flow-chart.title")} size="md" onPress={() => send("flowchart")} />
                <Show when={flow().hasChapters}>
                  <MenuEntry id="chapters" label={t("screen.flow-chapters.title")} size="md" onPress={() => send("chapters")} />
                </Show>
                <Show when={flow().hasEndings}>
                  <MenuEntry id="gallery" label={t("screen.flow-gallery.title")} size="md" onPress={() => send("gallery")} />
                </Show>
              </Show>
              <Show when={canSave()}>
                <MenuEntry id="save" label={t("screen.pause.save")} size="md" onPress={() => send("save-menu")} />
                <MenuEntry id="load" label={t("screen.pause.load")} size="md" onPress={() => send("load-menu")} />
              </Show>
              <MenuEntry id="controls" label={t("screen.pause.controls")} size="md" onPress={() => send("controls")} />
              <MenuEntry id="quit-to-menu" label={t("screen.pause.quitToMenu")} size="md" danger minor onPress={() => send("ask", "quit-to-menu")} />
            </MenuList>
          </ScreenStage>
          <Dialog
            open={confirm() === "quit-to-menu"}
            title={t("shell.quitToMenu")}
            description={t("shell.quitToMenu.about")}
            onClose={() => send("cancel")}
            actions={
              <>
                <Button variant="neutral" onPress={() => send("cancel")}><Text>{t("shell.cancel")}</Text></Button>
                <Button variant="danger" autofocus onPress={() => send("confirm")}><Text>{t("shell.quitToMenu.confirm")}</Text></Button>
              </>
            }
          />
        </View>
      </Show>
      <Show when={view() === "flowchart"}>
        <View class="absolute inset-0" modal>
          <FlowChartPanel id="flow-chart"
            nodes={chartNodes()} links={chartLinks()} view={chartView()}
            zoom={flow().zoom} panX={flow().panX} panY={flow().panY}
            selected={flow().selectedNode} detail={selectedDetail().detail} canPlay={selectedDetail().canPlay}
            onViewportChange={(_, vp) => send("flow-viewport", JSON.stringify(vp))}
            onPick={(_, id) => send("flow-pick", id)}
            onPlay={() => send("flow-play")}
            onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "chapters"}>
        <View class="absolute inset-0" modal>
          <FlowChaptersPanel chapters={chapterRows()} selected={flow().selectedChapter}
            onSelect={(_, key) => { if (key) send("flow-chapter", key); }}
            onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "gallery"}>
        <View class="absolute inset-0" modal>
          <FlowGalleryPanel endings={endingRows()} selected={flow().selectedEnding}
            onSelect={(_, key) => { if (key) send("flow-ending", key); }}
            onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "settings"}>
        <View class="absolute inset-0" modal>
          <SettingsPanel note="" page={settingsPage()} pending={false}
            pages={[
              { id: "general", name: t("village.settings.general"), icon: "settings" },
              { id: "display", name: t("village.settings.display"), icon: "video" },
              { id: "audio", name: t("village.settings.audio"), icon: "sound" },
            ]}
            entries={[
              { id: "language", page: "general", section: t("village.settings.section.language"), name: t("shell.language"), description: t("shell.language.about"), kind: "select", value: names[settings().language] ?? settings().language, options: shellConfig.lang.map((l) => names[l] ?? l) },
              { id: "textScale", page: "general", section: t("village.settings.section.language"), name: t("shell.textScale"), description: t("shell.textScale.about"), kind: "range", value: settings().textScale, min: 1, max: 1.5, step: 0.1 },
              { id: "reducedMotion", page: "general", section: t("village.settings.section.language"), name: t("shell.reducedMotion"), description: t("shell.reducedMotion.about"), kind: "toggle", value: settings().reducedMotion },
              { id: "style", page: "display", section: t("village.settings.section.look"), name: t("village.settings.style"), description: t("village.settings.style.about"), kind: "select", value: t(`village.settings.style.${settings().style}`), options: STYLES.map((id) => t(`village.settings.style.${id}`)) },
              { id: "banner", page: "display", section: t("village.settings.section.look"), name: t("village.settings.banner"), description: t("village.settings.banner.about"), kind: "select", value: t(`village.settings.banner.${settings().banner}`), options: Object.keys(BANNERS).map((id) => t(`village.settings.banner.${id}`)) },
              { id: "volume", page: "audio", section: t("village.settings.section.mix"), name: t("shell.volume"), description: t("shell.volume.about"), kind: "range", value: settings().volume, min: 0, max: 1, step: 0.05 },
              { id: "music", page: "audio", section: t("village.settings.section.mix"), name: t("village.settings.music"), description: t("village.settings.music.about"), kind: "range", value: settings().music, min: 0, max: 1, step: 0.05 },
              { id: "uiVolume", page: "audio", section: t("village.settings.section.mix"), name: t("village.settings.ui"), description: t("village.settings.ui.about"), kind: "range", value: settings().uiVolume, min: 0, max: 1, step: 0.05 },
            ]}
            onPage={(_, id) => send("settings-page", id)}
            onChange={(_, id, value) => send("setting", JSON.stringify({ id, value: settingValue(id, value) }))}
            onDefaults={() => send("defaults")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "loading"}>
        <View class="absolute inset-0" modal>
          <LoadingPanel keyArt={keyArt()} place={shellConfig.name} tip={t("shell.tip")} progress={loading().progress} ready={loading().progress >= 1} />
        </View>
      </Show>
      <Show when={view() === "controls"}>
        <View class="absolute inset-0" modal>
          <ControlsPanel bindings={bindings()} listening={listening()} hidePad={shellConfig.input === "touch"}
            onRebind={(_, id, device) => send("rebind", `${id}:${device}`)} onReset={() => send("reset-bindings")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "credits"}>
        <View class="absolute inset-0" modal>
          <CreditsPanel sections={[]} offset={credits()} keyArt={keyArt()} logo={logo()} name={t("village.title")}
            onFaster={() => send("faster")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={view() === "save" || view() === "load"}>
        <View class="absolute inset-0" modal>
          <SaveLoadPanel mode={view()} selected="progress"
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
  return stores;
}
