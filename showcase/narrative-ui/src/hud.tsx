import { og } from "@origingame/engine";
import { For, Show, Text, View, createEffect, createSignal, createToastQueue, t, untrack, useClock, useRead, useResource, useStore, useViewport, useWorld } from "@origingame/engine/ui";
import { Button, ChoiceList, DialogueBox, InputGlyph, RadialMenu, SafeFrame, Toaster, TouchPause } from "@origingame/engine/ui/controls";
import { Achievements } from "./achievements.ts";
import { Cutscene } from "./cutscene.ts";
import { Folio } from "./folio.tsx";
import { CaseSave } from "./save.ts";
import { Investigation } from "./state.ts";
import { readFlowSnapshot, sendChoice } from "./story.ts";
import { readBark, readLine } from "./testimony.ts";
import { request, type NarrativeUiStores } from "./ui.tsx";

export function NarrativeHud(props: { ui: NarrativeUiStores }) {
  const world = useWorld();
  const viewport = useViewport();
  const compact = () => viewport().height < 550 || viewport().width < 900;
  const ui = props.ui;
  const drawerOpen = useStore(ui.drawerOpen);
  const wheelOpen = useStore(ui.wheelOpen);
  const settingsOpen = useStore(ui.settingsOpen);
  const inv = useResource(Investigation);
  const flow = useRead(readFlowSnapshot);
  const cutscene = useResource(Cutscene);
  const inCutscene = () => (cutscene()?.started ?? 0) > (cutscene()?.ended ?? 0);
  const line = useRead(readLine);
  const bark = useRead(readBark);
  const caption = useRead((w) => og.timeline.captions(w)[0]);
  const clock = useClock();
  const now = () => clock().tick * clock().dt;

  // A new beat, not a translation or another frame, starts the title's clock.
  const node = () => flow()?.node ?? "arrival";
  const titleUntil = createSignal(0);
  const change = createSignal({ delta: 0, until: 0 });
  createEffect<string>((prev) => {
    const next = node();
    if (next !== prev) titleUntil.set(untrack(now) + 3);
    return next;
  });
  createEffect<number | undefined>((prev) => {
    const next = inv()?.rapport;
    if (prev !== undefined && next !== undefined && next !== prev) change.set({ delta: next - prev, until: untrack(now) + 2 });
    return next;
  });

  const toasts = createToastQueue({ now, max: 1 });
  const achievements = useResource(Achievements);
  const save = useResource(CaseSave);
  createEffect<number>((prev) => {
    const n = achievements()?.fresh ?? 0;
    if (prev !== undefined && n > prev) toasts.add({ title: t("shell.achievement"), description: t("achievement.verdict"), tone: "success", duration: 4 });
    return n;
  });
  createEffect<number>((prev) => {
    const n = save()?.saved ?? 0;
    if (prev !== undefined && n > prev) toasts.add({ title: t("shell.saved"), tone: "info", duration: 2.5 });
    return n;
  });

  const toggleJournal = () => {
    const open = !drawerOpen();
    ui.drawerOpen.set(open);
    if (open) request(world, "journal");
  };
  const wheelItems = () => [
    { id: "journal", label: t("study.journal.open"), icon: "book" },
    { id: "replay", label: t("study.wheel.replay"), icon: "refresh" },
    { id: "skip", label: t("study.wheel.skip"), icon: "play" },
    { id: "settings", label: t("shell.settings"), icon: "settings" },
  ];
  const pickWheel = (id: string) => {
    ui.wheelOpen.set(false);
    if (id === "journal") toggleJournal();
    else if (id === "settings") ui.settingsOpen.set(true);
    else request(world, id);
  };

  return (
    <SafeFrame>
      <Show when={!settingsOpen() && !wheelOpen()}>
        <View class={`absolute z-10 flex-row items-center gap-x-2 ${compact() ? "top-1 end-3" : "top-5 end-6"} pointer-events-auto`}>
          <Button id="toggle-journal" size="sm" variant="ghost" onPress={toggleJournal} label={t(drawerOpen() ? "study.journal.close" : "study.journal.open")}>
            <InputGlyph action="journal" shortcut size="sm" />
            <Text class="font-serif text-sm text-amber-100 text-shadow-sm">{t(drawerOpen() ? "study.journal.close" : "study.journal.open")}</Text>
          </Button>
          <TouchPause label={t("shell.pause")} />
        </View>
        <Show when={drawerOpen()} fallback={
          <>
            <View class={`absolute ${compact() ? "top-3 start-4" : "top-7 start-8"} w-[40%] flex-col gap-y-1`} live="polite">
              <Show when={now() < titleUntil()}>
                <View class={`flex-col gap-y-1 transition duration-300 ${now() > titleUntil() - 0.3 ? "opacity-0" : "opacity-100"}`}>
                  <Show when={node() === "arrival"}>
                    <Text class="font-title text-xs tracking-widest uppercase text-amber-300 text-shadow-sm text-start">{t("story.chapter.1")}</Text>
                  </Show>
                  <Text role="heading" level={2} class={`font-serif ${compact() ? "text-lg" : "text-2xl"} text-amber-50 text-shadow-lg text-start`}>{t(`story.node.${node().replace(/_.*$/, "")}`)}</Text>
                </View>
              </Show>
              <Show when={now() < change().until}>
                <Text class="font-serif text-sm text-amber-200 text-shadow-sm text-start">{`${t("study.rapport")}  ${change().delta > 0 ? "+" : ""}${change().delta}`}</Text>
              </Show>
              <Show when={bark()?.text}>
                <Text class="font-serif text-sm italic text-amber-50 text-shadow-sm text-start">{bark()?.text}</Text>
              </Show>
            </View>
            <Toaster queue={toasts} position="top-start" class={compact() ? "mt-24 w-56" : "mt-32"} dismissible={false} label={t("study.notices")} />
          </>
        }>
          <Folio ui={ui} compact={compact()} />
        </Show>
      </Show>

      {/* Keep the wheel's return focus mounted, but remove dialogue entirely while reading. */}
      <Show when={!drawerOpen() && !settingsOpen()}>
        <DialogueBox
          class={wheelOpen() ? "opacity-20" : ""}
          speaker={line() ? (line()?.speakerId === "narrator" ? t("story.speaker.narrator") : t("story.speaker.solen")) : caption()?.speaker}
          portrait={compact() ? undefined : line()?.portrait}
          markup={line()?.text ?? caption()?.text ?? ""}
          advance={line() ? "advance" : undefined}
          onAdvance={() => { if (line()) request(world, "advance"); }}
          speakerClass="font-title text-base tracking-[0.2em] uppercase text-accent-ink"
          textClass={compact() ? "font-serif text-base leading-snug" : "font-serif text-2xl leading-snug"}
        >
          <For each={flow()?.hotspots.filter((h) => !h.inspected) ?? []} key={(h) => h.id}>
            {(h) => (
              <Button id={`inspect-${h().id}`} size="sm" variant="ghost" onPress={() => request(world, "inspect", h().id)} label={t(h().label)} class="self-start pointer-events-auto">
                <Text class="font-sans text-xs text-amber-200/90">{t(h().label)}</Text>
              </Button>
            )}
          </For>
          <Show when={flow()?.windowOpen && !inCutscene()}>
            <ChoiceList
              class={compact() ? "" : "w-[38rem] ms-auto -mb-6"}
              itemClass={compact() ? "font-serif" : "font-serif min-h-10 gap-x-3 ps-4 pe-5 py-1.5"}
              choices={flow()?.choices}
              actions={["choice1", "choice2"]}
              kindLabel={(kind) => (compact() || kind === "" ? undefined : t(`story.tag.${kind}`))}
              kindTone={(kind) => (kind === "trust" ? "success" : kind === "secret" ? "warn" : "accent")}
              onChoose={(index) => sendChoice(world, index)}
            />
          </Show>
        </DialogueBox>
      </Show>
      <Show when={wheelOpen()}>
        <View class="absolute inset-0 items-center justify-center pointer-events-auto bg-shade/55 backdrop-blur-sm">
          <RadialMenu id="action-wheel" label={t("study.hint.wheel")} items={wheelItems()} open={wheelOpen()} onPick={pickWheel} />
        </View>
      </Show>
    </SafeFrame>
  );
}
