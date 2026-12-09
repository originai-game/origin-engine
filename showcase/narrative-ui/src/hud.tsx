import { og, type World } from "@origingame/engine";
import { For, Image, Scroll, Show, Text, View, createEffect, type ChangeDetails, createToastQueue, t, useClock, useRead, useRecord, useResource, useStore, useWorld } from "@origingame/engine/ui";
import { Button, InputGlyph, Pressable, Progress, RadialMenu, RadioGroup, RadioItem, RichText, SafeFrame, Tab, Tabs, Toaster } from "@origingame/engine/ui/controls";
import { Achievements } from "./achievements.ts";
import { readQuests, readTracked } from "./case.ts";
import { heldEvidence, type EvidenceKind } from "./evidence.ts";
import { FolioList } from "./folio-list.tsx";
import { STUDY_LOCALES, readCaseHeader, requestLocale } from "./locale.ts";
import { CaseSave } from "./save.ts";
import { Investigation, STUDY_CONSTANTS } from "./state.ts";
import { readCaseMap, readFlowSnapshot, readTranscript, sendChoice } from "./story.ts";
import { TrustGauge } from "./study.ts";
import { readBark, readLine } from "./testimony.ts";
import { request, type NarrativeUiStores } from "./ui.tsx";

const LOCALE_LABELS: Readonly<Record<string, string>> = { en: "EN", "zh-CN": "中文", ar: "العربية" };

const TONE_CLASS: Readonly<Record<string, string>> = {
  trust: "text-emerald-300 border-emerald-400/30 bg-emerald-950/50",
  clue: "text-amber-300 border-amber-400/35 bg-amber-950/55",
  secret: "text-orange-300 border-orange-400/35 bg-orange-950/55",
  replay: "text-amber-200 border-amber-300/30 bg-amber-950/45",
};

const JOURNAL_TABS = ["clues", "artifacts", "notes", "map", "transcript"] as const;
const TAB_KIND: Readonly<Record<string, EvidenceKind>> = { clues: "clue", artifacts: "artifact", notes: "note" };

/** A world read that answers `fallback` until its first read at a tick boundary. */
function readOr<T>(read: (world: World) => T, fallback: NoInfer<T>): () => T {
  const value = useRead(read);
  return () => value() ?? fallback;
}

/** The study's HUD: Solen's trust and the case's quest, the language switch, the folio, the dialogue box, barks, toasts and the action wheel. */
export function NarrativeHud(props: { ui: NarrativeUiStores }) {
  const world = useWorld();
  const ui = props.ui;
  const inv = useResource(Investigation);
  const flow = readOr(readFlowSnapshot, { node: "", held: false, paused: false, windowOpen: false, choices: [], hotspots: [] });
  const line = readOr(readLine, null);
  const bark = readOr(readBark, null);
  const captions = readOr((w) => og.timeline.captions(w).map((c) => ({ id: c.id, text: c.text, speaker: c.speaker })), []);
  const tracked = readOr(readTracked, null);
  const header = readOr(readCaseHeader, { opened: "", elapsed: "", charter: "", clues: "", trust: "" });
  const locale = readOr((w) => ({ active: og.i18n.locale(w).active, direction: og.i18n.locale(w).direction }), { active: "en", direction: "ltr" });
  const gauge = useRecord("trust-gauge", TrustGauge);
  const clock = useClock();

  const drawerOpen = useStore(ui.drawerOpen);
  const activeTab = useStore(ui.activeTab);
  const selectedEntry = useStore(ui.selectedEntry);
  const wheelOpen = useStore(ui.wheelOpen);

  const toasts = createToastQueue({ now: () => clock().tick * clock().dt, max: 2 });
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
  createEffect<number>((prev) => {
    const mask = inv()?.clueMask ?? 0;
    if (prev !== undefined && mask !== prev) {
      const fresh = heldEvidence(world, "clue").filter((e) => (prev & e.bit) === 0);
      for (const e of fresh) toasts.add({ title: t(e.title), description: t("story.tag.clue"), tone: "warning", duration: 3 });
    }
    return mask;
  });

  const rapport = () => gauge()?.shown ?? inv()?.rapport ?? STUDY_CONSTANTS.initialRapport;
  const node = () => flow().node || inv()?.currentNode || "arrival";
  const nodeTitle = () => t(`story.node.${node().replace(/_.*$/, "")}`);
  const isRtl = () => locale().direction === "rtl";

  const toggleJournal = () => {
    const open = !drawerOpen();
    ui.drawerOpen.set(open);
    if (open) request(world, "journal");
  };

  const entries = () => {
    const kind = TAB_KIND[activeTab()];
    if (!kind) return [];
    inv();
    return heldEvidence(world, kind);
  };
  const caseMap = readOr(readCaseMap, []);
  const transcript = readOr(readTranscript, []);
  const quests = readOr(readQuests, []);

  const wheelItems = [
    { id: "journal", label: t("study.wheel.journal"), icon: "book" },
    { id: "replay", label: t("study.wheel.replay"), icon: "refresh" },
    { id: "skip", label: t("study.wheel.skip"), icon: "fast-forward" },
    { id: "settings", label: t("study.wheel.settings"), icon: "settings" },
  ];
  const pickWheel = (id: string) => {
    ui.wheelOpen.set(false);
    if (id === "journal") toggleJournal();
    else if (id === "settings") ui.settingsOpen.set(true);
    else request(world, id);
  };

  return (
    <SafeFrame class="pointer-events-none">
      {/* Chapter, the beat, Solen's trust and the tracked quest */}
      <View class="absolute top-5 start-6 w-pane-xs flex-col gap-y-2 backdrop-blur-md backdrop-saturate-125 bg-[#120c08]/86 border border-amber-200/20 border-t-amber-300/40 border-s-2 border-s-amber-400/85 surface-grain surface-rim rounded-sm px-4 py-3 shadow-panel">
        <View class="flex-row items-center justify-between gap-x-2">
          <Text class="font-title text-[10px] tracking-[0.11em] uppercase text-amber-300/90 whitespace-nowrap">{t("story.chapter.1")}</Text>
          <View class="px-2 py-0.5 rounded-sm bg-amber-500/15 border border-amber-400/35 flex-none">
            <Text class="font-mono text-[11px] font-semibold text-amber-200 tabular-nums whitespace-nowrap text-trim">{header().clues}</Text>
          </View>
        </View>
        <Text role="heading" level={2} class="font-serif text-lg font-semibold text-amber-50 text-start">{nodeTitle()}</Text>
        <View class="flex-col gap-y-1.5 pt-0.5">
          <View class="flex-row items-center justify-between">
            <Text class="font-sans text-xs text-amber-100/75">{t("study.rapport")}</Text>
            <Text class="font-mono text-xs font-semibold text-amber-300 tabular-nums">{t("study.rapport.value", { value: header().trust, max: STUDY_CONSTANTS.maxRapport })}</Text>
          </View>
          <Progress size="sm" value={rapport()} label={t("study.rapport")} class="bg-black/60 border-amber-200/18" fillClass="bg-gradient-to-r from-amber-600 to-amber-300" />
        </View>
        <Show when={tracked() !== null}>
          <View class="flex-col gap-y-1 pt-1 border-t border-amber-200/12">
            <Text class="font-title text-[11px] tracking-[0.1em] uppercase text-amber-200/90 text-start">{tracked()?.title ?? ""}</Text>
            <For each={tracked()?.objectives ?? []} key={(o) => o.id}>
              {(o) => <Text class={`font-sans text-xs text-start ${o().done ? "text-emerald-300/85 line-through" : "text-amber-100/80"}`}>{o().text}</Text>}
            </For>
          </View>
        </Show>
      </View>

      {/* Language, writing direction and the folio */}
      <View class="absolute top-5 end-6 flex-row items-center gap-x-2 backdrop-blur-md backdrop-saturate-125 bg-[#120c08]/86 border border-amber-200/22 border-t-amber-300/38 surface-rim rounded-sm px-2.5 py-1.5 shadow-panel pointer-events-auto">
        <RadioGroup
          variant="segmented"
          orientation="horizontal"
          value={locale().active}
          onValueChange={(lang: string) => requestLocale(world, lang)}
          label={t("shell.language")}
          class="bg-transparent border-0 p-0 gap-x-1"
          itemClass="px-2.5 py-1 rounded-sm text-xs font-semibold text-amber-100/80 hover:bg-amber-200/12 checked:bg-amber-500/95 checked:text-[#140c05] checked:border checked:border-amber-200/65"
        >
          {STUDY_LOCALES.map((tag) => (
            <RadioItem id={`locale-${tag}`} value={tag} label={LOCALE_LABELS[tag] ?? tag}>
              <Text class={`text-xs font-semibold text-trim ${locale().active === tag ? "text-[#140c05]" : "text-amber-100/85"}`}>{LOCALE_LABELS[tag] ?? tag}</Text>
            </RadioItem>
          ))}
        </RadioGroup>
        <View class="h-4 w-px bg-amber-200/20" />
        <View class="px-2 py-0.5 rounded-sm border border-amber-200/20 bg-black/40">
          <Text class="font-mono text-[10px] font-semibold tracking-wider text-amber-200/85 text-trim">{isRtl() ? t("study.dir.rtl") : t("study.dir.ltr")}</Text>
        </View>
        <Button
          id="toggle-journal"
          size="sm"
          variant={drawerOpen() ? "primary" : "neutral"}
          onPress={toggleJournal}
          label={drawerOpen() ? t("study.journal.close") : t("study.journal.open")}
          class={drawerOpen() ? "bg-amber-500/95 border border-amber-200/65 px-3 py-1 rounded-sm" : "bg-[#221810]/92 hover:bg-[#2e2015] border border-amber-300/35 px-3 py-1 rounded-sm"}
        >
          <Text class={`font-title text-xs tracking-wider uppercase text-trim ${drawerOpen() ? "text-[#140c05] font-bold" : "text-amber-100"}`}>
            {drawerOpen() ? t("study.journal.close") : t("study.journal.open")}
          </Text>
        </Button>
      </View>

      {/* Solen's bark, over the vault curtain */}
      <Show when={bark() !== null}>
        <View class="absolute top-48 start-[30%] max-w-[26%] px-3 py-2 rounded-sm bg-[#1a120c]/90 border border-amber-300/35 shadow-panel starting:opacity-0 transition duration-200">
          <Text class="font-serif text-sm italic text-amber-50/95 text-start">{bark()?.text ?? ""}</Text>
        </View>
      </Show>

      {/* The Inspector's Folio */}
      <Show when={drawerOpen()}>
        <View
          class="absolute top-20 end-6 bottom-72 w-pane-md max-w-[44%] flex-col backdrop-blur-md backdrop-saturate-125 bg-[#130d09]/92 border border-amber-200/24 border-t-amber-300/45 surface-grain surface-filigree surface-rim rounded-sm shadow-float overflow-hidden pointer-events-auto starting:translate-x-6 starting:opacity-0 exit:translate-x-6 exit:opacity-0 transition duration-200 ease-out"
          role="region"
          label={t("study.journal.title")}
        >
          <View class="flex-col gap-y-0.5 px-4 py-3 border-b border-amber-200/15 bg-[#1b140d]/80">
            <View class="flex-row items-center justify-between">
              <Text role="heading" level={2} class="font-title text-sm tracking-[0.14em] uppercase text-amber-100">{t("study.journal.title")}</Text>
              <Text class="font-mono text-[11px] font-semibold text-amber-300/90 tabular-nums">{header().clues}</Text>
            </View>
            <Text class="font-sans text-[11px] text-amber-100/65 text-start">{header().opened}</Text>
            <Text class="font-sans text-[11px] text-amber-100/65 text-start">{header().elapsed}</Text>
            <Text class="font-sans text-[11px] text-amber-100/65 text-start">{header().charter}</Text>
          </View>
          {/* The folio opens with the focus on its first tab: Tab then enters its entries. */}
          <View class="px-3 pt-1.5 border-b border-amber-200/15 bg-[#16100b]/75">
            <Tabs value={activeTab()} onValueChange={(v: string) => ui.activeTab.set(v)} variant="underline" bumpers={false} label={t("study.journal.title")}>
              {JOURNAL_TABS.map((tab) => (
                <Tab value={tab} markClass="bg-amber-400" autofocus={tab === JOURNAL_TABS[0]}>
                  <Text>{t(`study.tab.${tab}`)}</Text>
                </Tab>
              ))}
            </Tabs>
          </View>
          <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-y-2.5 p-3">
            <Show when={TAB_KIND[activeTab()] !== undefined}>
              <Show
                when={entries().length > 0}
                fallback={
                  <View class="bg-[#1b140e]/75 border border-amber-200/15 rounded-sm p-3">
                    <Text class="font-serif text-sm text-amber-100/75 text-start">{t("study.empty.clues")}</Text>
                  </View>
                }
              >
                <FolioList.Root
                  id="folio-entries"
                  items={entries().map((e) => e.id)}
                  value={selectedEntry().id}
                  onValueChange={(id: string, d: ChangeDetails) => ui.selectedEntry.set({ id, source: d.source })}
                  label={t("study.folio.entries")}
                >
                  <For each={entries()} key={(entry) => entry.id}>
                    {(entry) => (
                      <FolioList.Item
                        id={entry().id}
                        class={`w-full items-start gap-x-3 rounded-sm border p-2.5 text-start transition duration-150 ${
                          selectedEntry().id === entry().id ? "bg-amber-950/60 border-amber-300/60 surface-rim" : "bg-[#1a130e]/82 hover:bg-[#241a13]/92 border-amber-200/15"
                        }`}
                      >
                        <Image src={entry().icon} class="w-11 h-11 rounded-sm border border-amber-300/35 object-cover flex-none" />
                        <View class="flex-1 min-w-0 flex-col gap-y-0.5">
                          <Text class="font-serif text-sm font-semibold text-amber-50 text-start">{t(entry().title)}</Text>
                          <Text class="font-sans text-xs leading-snug text-amber-100/75 text-start">{t(entry().body)}</Text>
                          <Show when={entry().archive !== ""}>
                            <Text class="font-sans text-[10px] uppercase tracking-wider text-amber-300/70 text-start">{t("study.folio.filedFrom", { archive: t(entry().archive) })}</Text>
                          </Show>
                        </View>
                      </FolioList.Item>
                    )}
                  </For>
                </FolioList.Root>
              </Show>
              <Show when={activeTab() === "notes"}>
                <For each={quests()} key={(q) => q.id}>
                  {(q) => (
                    <View class="flex-row items-center justify-between rounded-sm border border-amber-200/15 bg-[#1a130e]/82 px-2.5 py-2">
                      <Text class="font-serif text-sm text-amber-50 text-start">{q().title}</Text>
                      <Text class="font-mono text-[10px] uppercase tracking-wider text-amber-300/85">{q().status}</Text>
                    </View>
                  )}
                </For>
              </Show>
            </Show>
            <Show when={activeTab() === "map"}>
              <For each={caseMap()} key={(n) => n.node}>
                {(n) => (
                  <View class={`flex-row items-center gap-x-2 rounded-sm border px-2.5 py-2 ${n().reached ? "border-amber-300/45 bg-amber-950/45" : "border-amber-200/10 bg-black/30"}`}>
                    <Text class={`font-serif text-sm text-start ${n().reached ? "text-amber-50" : "text-amber-100/40"}`}>{n().reached ? t(n().title) : t("study.map.unvisited")}</Text>
                  </View>
                )}
              </For>
            </Show>
            <Show when={activeTab() === "transcript"}>
              <For each={transcript()} key={(l) => String(l.seq)}>
                {(l) => (
                  <Text class={`font-serif text-xs leading-snug text-start ${l().chosen ? "text-amber-300/90 italic" : "text-amber-100/80"}`}>
                    {l().speaker ? `${l().speaker}: ${l().text}` : l().text}
                  </Text>
                )}
              </For>
            </Show>
          </Scroll>
        </View>
      </Show>

      {/* The dialogue box: a line of Solen's, else the beat's caption, and the replies */}
      <View class="absolute bottom-5 start-1/2 -translate-x-1/2 rtl:translate-x-1/2 w-pane-lg max-w-[54%] flex-col backdrop-blur-md backdrop-saturate-125 bg-[#100b07]/90 border border-amber-200/24 border-t-amber-300/48 surface-grain surface-filigree surface-rim rounded-sm shadow-float pointer-events-auto overflow-hidden">
        <View class="flex-row items-center gap-x-4 px-5 pt-4 pb-3 border-b border-amber-200/14">
          <Show when={(line()?.portrait ?? "base/ui/solen-portrait") !== ""}>
            <Image src={line()?.portrait ?? "base/ui/solen-portrait"} class="w-16 h-16 rounded-sm border border-amber-300/45 object-cover flex-none shadow-plate" />
          </Show>
          <View class="flex-1 min-w-0 flex-col gap-y-1">
            <Text class="font-title text-xs tracking-[0.2em] uppercase text-amber-300/95 text-start">
              {line() !== null ? (line()?.speakerId === "narrator" ? t("story.speaker.narrator") : t("story.speaker.solen")) : (captions()[0]?.speaker ?? "")}
            </Text>
            <RichText markup={line()?.text ?? captions()[0]?.text ?? ""} class="font-serif text-[15px] leading-snug text-amber-50/95 text-start" />
          </View>
          <Show when={line() !== null}>
            <Button id="continue-line" size="sm" variant="neutral" onPress={() => request(world, "advance")} label={t("study.hint.continue")} class="bg-[#221810]/92 border border-amber-300/35 px-3 py-1 rounded-sm flex-none">
              <InputGlyph action="advance" size="sm" />
            </Button>
          </Show>
        </View>

        <Show when={flow().hotspots.length > 0}>
          <View class="flex-row gap-x-2 px-4 pt-2">
            <For each={flow().hotspots} key={(h) => h.id}>
              {(h) => (
                <Button id={`inspect-${h().id}`} size="sm" variant="ghost" disabled={h().inspected} onPress={() => request(world, "inspect", h().id)} label={t(h().label)}>
                  <Text class="font-sans text-xs text-amber-200/90">{t(h().label)}</Text>
                </Button>
              )}
            </For>
          </View>
        </Show>

        <Show when={flow().windowOpen && flow().choices.length > 0}>
          <View class="flex-col gap-y-1.5 px-4 py-3 bg-black/28">
            <For each={flow().choices} key={(c) => String(c.index)}>
              {(reply) => (
                <Pressable
                  class="w-full flex-row items-center justify-between gap-x-3 px-3 py-2 rounded-sm border border-amber-200/14 bg-[#1a130d]/76 hover:bg-amber-500/16 hover:border-amber-300/50 transition duration-150"
                  disabled={!reply().enabled}
                  onPress={() => sendChoice(world, reply().index)}
                >
                  <View class="flex-1 min-w-0 flex-row items-center gap-x-3">
                    <InputGlyph action={reply().index === 0 ? "choice1" : "choice2"} keyLabel={String(reply().index + 1)} size="sm" />
                    <Text class="flex-1 min-w-0 font-serif text-sm leading-snug text-amber-50/95 text-start">{reply().text}</Text>
                  </View>
                  <Show when={reply().kind !== ""}>
                    <View class={`px-2 py-0.5 rounded-sm border flex-none ${TONE_CLASS[reply().kind] ?? TONE_CLASS.replay}`}>
                      <Text class="font-title text-[10px] tracking-[0.14em] uppercase text-trim">{t(`story.tag.${reply().kind}`)}</Text>
                    </View>
                  </Show>
                </Pressable>
              )}
            </For>
          </View>
        </Show>
      </View>

      {/* Key hints; key-only actions name their key cap on a pad too */}
      <View class="absolute bottom-5 end-6 flex-col items-end gap-y-1.5">
        {[
          { action: "choice1", label: t("study.hint.choice1"), keyLabel: "1" },
          { action: "choice2", label: t("study.hint.choice2"), keyLabel: "2" },
          { action: "skip", label: t("study.hint.skip") },
          { action: "journal", label: t("study.hint.journal") },
          { action: "wheel", label: t("study.hint.wheel") },
          { action: "locale_cycle", label: t("study.hint.locale"), keyLabel: "L" },
        ].map((h: { action: string; label: string; keyLabel?: string }) => (
          <View class="flex-row items-center gap-x-2 px-2 py-0.5 rounded-sm backdrop-blur-sm bg-[#0f0b08]/72 border border-amber-200/15">
            <InputGlyph action={h.action} keyLabel={h.keyLabel} size="sm" />
            <Text class="font-sans text-[11px] tracking-wider uppercase text-amber-100/85 whitespace-nowrap text-shadow-sm">{h.label}</Text>
          </View>
        ))}
      </View>

      <Show when={wheelOpen()}>
        <View class="absolute inset-0 items-center justify-center pointer-events-auto">
          <RadialMenu id="action-wheel" label={t("study.hint.wheel")} items={wheelItems} open={wheelOpen()} onPick={pickWheel} />
        </View>
      </Show>

      {/* Under the chapter panel, clear of the folio drawer and the dialogue. */}
      <Toaster queue={toasts} position="top-start" class="mt-44" itemClass="w-72" label={t("study.journal.title")} />
    </SafeFrame>
  );
}
