// Customize copy in content/strings/; the menus' key art and logo are the art slots in shell-state.ts (SHELL_ART), their music its audio slot (SHELL_AUDIO).
// Title, main menu and pause screens are transparent JSX built directly from engine components: edit their layout, art and entries freely.
import { og, type World, type Texture } from "@origingame/engine";
import { View, Text, Show, mount, useStore, packClass, t, formatDuration, type UiChild } from "@origingame/engine/ui";
import { HudDock, HudStage } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { ScreenFooter } from "@origingame/engine/ui/layout/screen-chrome.tsx";
import { ScreenHold, ScreenStage } from "@origingame/engine/ui/layout/screen-stage.tsx";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { Dialog } from "@origingame/engine/ui/controls/dialog.tsx";
import { MenuEntry, MenuList } from "@origingame/engine/ui/controls/menu-list.tsx";
import { ToastStack } from "@origingame/engine/ui/controls/toast.tsx";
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
import { shellStores, shellReset, sendShell } from "./shell-state.ts";
import screenRoutes from "./shell-routes.tsx";
import "./shell-locales.ts";

export function mountShell(world: World, playingHud?: () => UiChild, playingTouch?: () => UiChild) {
  const stores = shellStores(world);
  shellReset(world);
  // One registry owns the shell's Pause and every game HUD dock. Keep it on
  // the HUD layer; menus still sit above it and share the original stores.
  mount(world, () => {
    const stack = useStore(stores.stack);
    return <Show when={stack().at(-1) === "playing"}>
      <HudStage touch={playingTouch}>
        <HudDock slot="pause" fallbackZone="top-end" order={-10}>
          {/* A finger has no Start or Escape: the Pause button is touch's alone. */}
          <Button class="hidden pointer-coarse:flex" onPress={() => sendShell(world, "pause")} label={t("shell.pause")}><Text>{t("shell.pause")}</Text></Button>
        </HudDock>
        {playingHud?.()}
      </HudStage>
    </Show>;
  }, {}, { layer: "hud" });
  mount(world, () => {
    const stack = useStore(stores.stack), saved = useStore(stores.saved);
    const view = () => stack().at(-1)!;
    const settings = useStore(stores.settings);
    const played = useStore(stores.played), slot = useStore(stores.slot);
    const flow = useStore(stores.flow), flowProgress = useStore(stores.flowProgress);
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
    // With no key art the menus stand on the running scene.
    const backdrop = () => (keyArt() === 0 ? "scene" as const : keyArt() as Texture);
    const logo = () => art().logo as Texture | 0;
    const hasFlow = () => flow().dialogue !== "";
    const canSave = () => og.platform.supports(world, "store.set");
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
    // Every screen on the stack stays mounted and only the top one shows:
    // a screen returned to is as it was left, focus included.
    const open = (name: string) => stack().includes(name);
    const layer = (name: string) => (view() === name ? "absolute inset-0" : "hidden");
    // The game held under a screen: its picture goes out of focus once, under
    // them all, and stays so from one screen to the next. Panels that frost
    // the picture themselves (ScreenStage's glass) need none.
    const frosted = ["save", "load", "flowchart", "chapters", "gallery"];
    const held = () => stack().includes("playing") && view() !== "playing" && !frosted.includes(view());
    return <View class="absolute inset-0 overflow-hidden" focusGroup="wrap" focusMemory label={shellConfig.name}>
      <Show when={held()}>
        <ScreenHold />
      </Show>
      {Object.entries(screenRoutes).map(([name, Screen]) => <Show when={open(name)}>
        <View class={layer(name)} modal focusGroup="stop" focusMemory onAction={{ back: () => send("back") }}><Screen /></View>
      </Show>)}
      <Show when={open("title")}>
        <View class={layer("title")} modal focusGroup="stop" focusMemory>
          <ScreenStage
            stageClass="@container/stage"
            screen="title"
            arrangement="center"
            keyArt={backdrop()}
            onPress={() => send("menu")}
            onAction={{ confirm: () => send("menu"), start: () => send("menu") }}
            background={() => (
              <>
                <View class={`absolute inset-0 pointer-events-none ${packClass("Title", "shade-top")}`} />
                <View class={`absolute inset-0 pointer-events-none ${packClass("Title", "shade-foot")}`} />
                <View class={`absolute inset-0 pointer-events-none ${packClass("Title", "shade")}`} />
              </>
            )}
          >
            <View class="@Layout.fill items-center justify-center gap-y-3xl">
              <Wordmark name={shellConfig.name} logo={logo()} size="hero" />
              <View class="relative items-center justify-center">
                <View class={`absolute -inset-x-3xl -inset-y-lg pointer-events-none ${packClass("Title", "prompt-halo")}`} />
                <Button variant="ghost" size="lg" autofocus onPress={() => send("menu")} label={t("shell.pressStart")}>
                  <Text class="pointer-coarse:hidden animate-breathe text-xl font-semibold tracking-wide text-stage-fg text-shadow-lift">{t("shell.pressStart")}</Text>
                  <Text class="hidden pointer-coarse:flex animate-breathe text-xl font-semibold tracking-wide text-stage-fg text-shadow-lift">{t("shell.tapStart")}</Text>
                </Button>
              </View>
            </View>
          </ScreenStage>
        </View>
      </Show>
      <Show when={open("menu")}>
        <View class={layer("menu")} modal focusGroup="stop" focusMemory>
          <ScreenStage
            stageClass="@container/stage"
            screen="menu"
            keyArt={backdrop()}
            veil="side"
            mainClass="items-start justify-center gap-y-2xl"
            footer={() => <ScreenFooter hints={[{ action: "confirm", label: t("shell.select") }]} />}
          >
            <Wordmark name={shellConfig.name} logo={logo()} align="start" size="menu" />
            <MenuList label={shellConfig.name}>
              <Show when={saved()}>
                <MenuEntry
                  id="continue"
                  label={t("shell.continue")}
                  line={t("shell.played", { played: formatDuration(slot().played) })}
                  autofocus={saved()}
                  onPress={() => send("load")}
                />
              </Show>
              <MenuEntry id="new" label={t("shell.newGame")} autofocus={!saved()} onPress={() => send("new")} />
              <MenuEntry id="settings" label={t("shell.settings")} onPress={() => send("settings")} />
              <MenuEntry id="credits" label={t("shell.credits")} minor onPress={() => send("credits")} />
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
      <Show when={open("paused")}>
        <View class={layer("paused")} modal focusGroup="stop" focusMemory>
          <ScreenStage
            stageClass="@container/stage"
            screen="paused"
            veil="side"
            mainClass="items-start justify-center gap-y-xl"
            onAction={{ back: () => send("resume"), start: () => send("resume") }}
            footer={() => (
              <ScreenFooter
                hints={[
                  { action: "confirm", label: t("shell.select") },
                  { action: "back", label: t("shell.resume"), onPress: () => send("resume") },
                ]}
              />
            )}
          >
            <View class="gap-y-xs">
              <Text role="heading" level={1} class={`text-display-xl ${packClass("Screen", "heading")}`}>{t("shell.paused")}</Text>
              <Text class={packClass("Screen", "note")}>{t("shell.played", { played: formatDuration(played()) })}</Text>
            </View>
            <MenuList wrap label={t("shell.paused")}>
              <MenuEntry id="resume" label={t("shell.resume")} size="md" autofocus onPress={() => send("resume")} />
              <MenuEntry id="settings" label={t("shell.settings")} size="md" onPress={() => send("settings")} />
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
                <MenuEntry id="save" label={t("shell.saveGame")} size="md" onPress={() => send("save-menu")} />
                <MenuEntry id="load" label={t("shell.loadGame")} size="md" onPress={() => send("load-menu")} />
              </Show>
              <MenuEntry id="controls" label={t("shell.controls")} size="md" onPress={() => send("controls")} />
              <MenuEntry id="quit-to-menu" label={t("shell.quitToMenu.confirm")} size="md" danger minor onPress={() => send("ask", "quit-to-menu")} />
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
      <Show when={open("flowchart")}>
        <View class={layer("flowchart")} modal focusGroup="stop" focusMemory>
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
      <Show when={open("chapters")}>
        <View class={layer("chapters")} modal focusGroup="stop" focusMemory>
          <FlowChaptersPanel chapters={chapterRows()} selected={flow().selectedChapter}
            onSelect={(_, key) => { if (key) send("flow-chapter", key); }}
            onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={open("gallery")}>
        <View class={layer("gallery")} modal focusGroup="stop" focusMemory>
          <FlowGalleryPanel endings={endingRows()} selected={flow().selectedEnding}
            onSelect={(_, key) => { if (key) send("flow-ending", key); }}
            onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={open("settings")}>
        <View class={layer("settings")} modal focusGroup="stop" focusMemory>
          <SettingsPanel note="" pages={[{ id: "general", name: t("shell.general") }]} page="general" pending={false}
            entries={[
              { id: "volume", page: "general", name: t("shell.volume"), description: t("shell.volume.about"), kind: "range", value: settings().volume, min: 0, max: 1, step: 0.05 },
              { id: "music", page: "general", name: t("shell.music"), description: t("shell.music.about"), kind: "range", value: settings().music, min: 0, max: 1, step: 0.05 },
              { id: "effects", page: "general", name: t("shell.effects"), description: t("shell.effects.about"), kind: "range", value: settings().effects, min: 0, max: 1, step: 0.05 },
              { id: "textScale", page: "general", name: t("shell.textScale"), description: t("shell.textScale.about"), kind: "range", value: settings().textScale, min: 1, max: 1.5, step: 0.1, format: (v) => `${Math.round(v * 100)}%` },
              { id: "reducedMotion", page: "general", name: t("shell.reducedMotion"), description: t("shell.reducedMotion.about"), kind: "toggle", value: settings().reducedMotion },
              { id: "language", page: "general", name: t("shell.language"), description: t("shell.language.about"), kind: "select", value: names[settings().language] ?? settings().language, options: shellConfig.lang.map((l) => names[l] ?? l) },
            ]}
            onChange={(_, id, value) => send("setting", JSON.stringify({ id, value: id === "language" ? tagOf(String(value)) : value }))}
            onDefaults={() => send("defaults")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={open("loading")}>
        <View class={layer("loading")} modal focusGroup="stop" focusMemory>
          <LoadingPanel keyArt={keyArt()} place={shellConfig.name} tip={t("shell.tip")} progress={loading().progress} ready={loading().progress >= 1} />
        </View>
      </Show>
      <Show when={open("controls")}>
        <View class={layer("controls")} modal focusGroup="stop" focusMemory>
          <ControlsPanel bindings={bindings()} listening={listening()} hidePad={shellConfig.input === "touch"}
            onRebind={(_, id, device) => send("rebind", `${id}:${device}`)} onReset={() => send("reset-bindings")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={open("credits")}>
        <View class={layer("credits")} modal focusGroup="stop" focusMemory>
          <CreditsPanel sections={[]} offset={credits()} keyArt={backdrop()} logo={logo()} name={shellConfig.name}
            onFaster={() => send("faster")} onBack={() => send("back")} />
        </View>
      </Show>
      <Show when={open("save") || open("load")}>
        <View class={view() === "save" || view() === "load" ? "absolute inset-0" : "hidden"} modal focusGroup="stop" focusMemory>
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
