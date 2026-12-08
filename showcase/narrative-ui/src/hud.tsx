import { For, Image, Scroll, Show, Text, View, t, useRead, useResource, useStore, useWorld } from "@origingame/engine/ui";
import { Button, InputGlyph, Pressable, Progress, SafeFrame, Tab, Tabs } from "@origingame/engine/ui/controls";
import { ARTIFACT_ENTRIES, CLUE_ENTRIES, Investigation, NODE_CHOICES, NOTE_ENTRIES, STUDY_CONSTANTS, type JournalEntryDef } from "./state.ts";
import { readFlowSnapshot, sendChoice } from "./story.ts";
import { narrativeUiStores, setStudyLocale } from "./ui.tsx";

const LOCALE_BUTTONS = [
  { tag: "en", label: "EN" },
  { tag: "ar", label: "العربية" },
  { tag: "zh-CN", label: "中文" },
] as const;

const ENTRY_ICONS: Readonly<Record<string, string>> = {
  ledger: "base/ui/item-margin-ink",
  seal: "base/ui/item-wax-seal",
  cipher: "base/ui/item-cipher-lens",
  oath: "base/ui/item-wax-seal",
  wax: "base/ui/item-wax-seal",
  key: "base/ui/item-brass-key",
  ribbon: "base/ui/item-cipher-lens",
  solen: "base/ui/solen-portrait",
  sanctum: "base/ui/item-brass-key",
  verdict: "base/ui/item-margin-ink",
};

const TONE_CLASS: Readonly<Record<string, string>> = {
  success: "text-emerald-300 border-emerald-400/30 bg-emerald-950/50",
  gold: "text-amber-300 border-amber-400/35 bg-amber-950/55",
  warn: "text-orange-300 border-orange-400/35 bg-orange-950/55",
  info: "text-sky-300 border-sky-400/30 bg-sky-950/50",
  accent: "text-amber-200 border-amber-300/30 bg-amber-950/45",
};

function lineKeyFor(node: string, rapport: number): string {
  if (node === "reckoning") {
    return rapport >= STUDY_CONSTANTS.highTrustThreshold
      ? "story.line.reckoning.high"
      : "story.line.reckoning.low";
  }
  if (node === "ledger") return "story.line.ledger";
  if (node === "seal") return "story.line.seal";
  return "story.line.arrival";
}

function speakerKeyFor(node: string): string {
  return node === "ledger" ? "story.speaker.narrator" : "story.speaker.solen";
}

/**
 * Reactive narrative HUD built directly on dark-stage frosted glass primitives:
 * - Reads ECS Investigation + og.flow state via useResource / useRead (0-FFI on idle ticks).
 * - Zero HUD overlap between the bottom dialogue box and upper-right Inspector's Folio drawer.
 */
export function NarrativeHud() {
  const world = useWorld();
  const inv = useResource(Investigation);
  const flow = useRead(readFlowSnapshot);
  const ui = narrativeUiStores(world);

  const drawerOpen = useStore(ui.drawerOpen);
  const activeTab = useStore(ui.activeTab);
  const selectedEntry = useStore(ui.selectedEntry);
  const language = useStore(ui.language);

  const currentNode = () => flow()?.node || inv()?.currentNode || "arrival";
  const rapport = () => inv()?.rapport ?? STUDY_CONSTANTS.initialRapport;
  const maxRapport = () => inv()?.maxRapport ?? STUDY_CONSTANTS.maxRapport;
  const clueMask = () => inv()?.clueMask ?? 0;
  const clueCount = () => inv()?.clueCount ?? 0;
  const artifactMask = () => inv()?.artifactMask ?? 1;
  const artifactCount = () => inv()?.artifactCount ?? 1;
  const isRtl = () => language() === "ar";
  const isNarrator = () => currentNode() === "ledger";

  const replies = () => {
    const f = flow();
    if (!f || !f.windowOpen) return [];
    const metaList = NODE_CHOICES[currentNode()] ?? [];
    return f.choices.map((c, idx) => {
      const meta = metaList[c.index];
      return {
        id: String(c.index),
        number: idx + 1,
        text: meta ? t(meta.textKey) : c.text,
        tag: meta ? t(meta.tagKey) : "",
        tagTone: meta?.tagTone ?? "accent",
      };
    });
  };

  const visibleEntries = (): readonly JournalEntryDef[] => {
    const tab = activeTab();
    if (tab === "clues") {
      return CLUE_ENTRIES.filter((entry) => (clueMask() & entry.bit) !== 0);
    }
    if (tab === "artifacts") {
      return ARTIFACT_ENTRIES.filter((entry) => (artifactMask() & entry.bit) !== 0);
    }
    return NOTE_ENTRIES;
  };

  const setLocale = (lang: string) => setStudyLocale(world, lang);

  return (
    <SafeFrame class="pointer-events-none">
      {/* Top-start: Chapter & Solen's Trust frosted obsidian card */}
      <View class="absolute top-5 start-6 w-pane-xs flex-col gap-y-2 backdrop-blur-md bg-[#120d09]/82 border border-amber-200/20 border-s-2 border-s-amber-400/80 rounded-sm px-4 py-3 shadow-float">
        <View class="flex-row items-center justify-between gap-x-2">
          <Text class="font-title text-[11px] tracking-[0.16em] uppercase text-amber-300/85">
            {t("story.chapter.1")}
          </Text>
          <View class="px-2 py-0.5 rounded-sm bg-amber-500/15 border border-amber-400/30 flex-none">
            <Text class="font-mono text-[11px] font-semibold text-amber-200 tabular-nums whitespace-nowrap">
              {t("study.clues.count", { count: clueCount(), total: STUDY_CONSTANTS.totalClues })}
            </Text>
          </View>
        </View>
        <Text role="heading" level={2} class="font-serif text-lg font-semibold text-amber-50 text-start">
          {t(`story.node.${currentNode()}`)}
        </Text>
        <View class="flex-col gap-y-1.5 pt-0.5">
          <View class="flex-row items-center justify-between">
            <Text class="font-sans text-xs text-amber-100/70">{t("study.rapport")}</Text>
            <Text class="font-mono text-xs font-semibold text-amber-300 tabular-nums">
              {t("study.rapport.value", { value: rapport(), max: maxRapport() })}
            </Text>
          </View>
          <Progress size="sm" value={rapport()} label={t("study.rapport")} />
        </View>
      </View>

      {/* Top-end: Locale switcher, direction indicator & Inspector's Folio toggle */}
      <View class="absolute top-5 end-6 flex-row items-center gap-x-2 backdrop-blur-md bg-[#120d09]/82 border border-amber-200/20 rounded-sm px-2.5 py-1.5 shadow-float pointer-events-auto">
        <View class="flex-row items-center gap-x-1" role="group" label={t("shell.language")}>
          {LOCALE_BUTTONS.map((loc) => (
            <Button
              id={`locale-${loc.tag}`}
              size="sm"
              variant={language() === loc.tag ? "primary" : "ghost"}
              onPress={() => setLocale(loc.tag)}
              label={loc.label}
              class={
                language() === loc.tag
                  ? "bg-amber-500/90 text-[#120b05] border border-amber-300/60 px-2.5 py-1 rounded-sm"
                  : "text-amber-100/80 hover:bg-amber-200/10 px-2.5 py-1 rounded-sm"
              }
            >
              <Text class={`text-xs font-semibold ${language() === loc.tag ? "text-[#120b05]" : "text-amber-100/85"}`}>
                {loc.label}
              </Text>
            </Button>
          ))}
        </View>
        <View class="h-4 w-px bg-amber-200/20" />
        <View class="px-2 py-0.5 rounded-sm border border-amber-200/20 bg-black/35">
          <Text class="font-mono text-[10px] font-semibold tracking-wider text-amber-200/85">
            {isRtl() ? t("study.dir.rtl") : t("study.dir.ltr")}
          </Text>
        </View>
        <Button
          id="toggle-journal"
          size="sm"
          variant={drawerOpen() ? "primary" : "neutral"}
          onPress={() => ui.drawerOpen.set(!drawerOpen())}
          label={drawerOpen() ? t("study.journal.close") : t("study.journal.open")}
          class={
            drawerOpen()
              ? "bg-amber-500/90 border border-amber-300/60 px-3 py-1 rounded-sm"
              : "bg-[#221911]/90 hover:bg-[#2d2116] border border-amber-300/30 px-3 py-1 rounded-sm"
          }
        >
          <Text class={`font-title text-xs tracking-wider uppercase ${drawerOpen() ? "text-[#120b05] font-bold" : "text-amber-100"}`}>
            {drawerOpen() ? t("study.journal.close") : t("study.journal.open")}
          </Text>
        </Button>
      </View>

      {/* Upper-right Inspector's Folio drawer: anchored above bottom-60 so it NEVER overlaps the dialogue box */}
      <Show when={drawerOpen()}>
        <View
          class="absolute top-20 end-6 bottom-72 w-pane-xs max-w-[38%] flex-col backdrop-blur-md bg-[#130e0a]/90 border border-amber-200/25 rounded-sm shadow-float overflow-hidden pointer-events-auto"
          role="region"
          label={t("study.journal.title")}
        >
          <View class="flex-row items-center justify-between px-4 py-3 border-b border-amber-200/15 bg-[#1b140e]/75">
            <Text role="heading" level={2} class="font-title text-sm tracking-[0.14em] uppercase text-amber-100">
              {t("study.journal.title")}
            </Text>
            <Text class="font-mono text-[11px] font-semibold text-amber-300/90 tabular-nums">
              {t("study.clues.count", { count: clueCount(), total: STUDY_CONSTANTS.totalClues })}
            </Text>
          </View>

          <View class="px-3 pt-1.5 border-b border-amber-200/15 bg-[#15100b]/70">
            <Tabs
              value={activeTab()}
              onValueChange={(v) => ui.activeTab.set(v)}
              variant="underline"
              bumpers={false}
              label={t("study.journal.title")}
            >
              <Tab value="clues" badge={clueCount()}>
                <Text>{t("study.tab.clues")}</Text>
              </Tab>
              <Tab value="artifacts" badge={artifactCount()}>
                <Text>{t("study.tab.artifacts")}</Text>
              </Tab>
              <Tab value="notes" badge={NOTE_ENTRIES.length}>
                <Text>{t("study.tab.notes")}</Text>
              </Tab>
            </Tabs>
          </View>

          <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-y-2.5 p-3">
            <Show
              when={visibleEntries().length > 0}
              fallback={
                <View class="bg-[#1b140e]/70 border border-amber-200/15 rounded-sm p-3">
                  <Text class="font-serif text-sm text-amber-100/70 text-start">{t("study.empty.clues")}</Text>
                </View>
              }
            >
              <For each={visibleEntries()} key={(entry) => entry.id}>
                {(entry) => (
                  <Pressable
                    class={`w-full flex-row items-start gap-x-3 rounded-sm border p-2.5 text-start ${
                      selectedEntry() === entry().id
                        ? "bg-amber-950/55 border-amber-400/60"
                        : "bg-[#1a130e]/80 hover:bg-[#231912]/90 border-amber-200/15"
                    }`}
                    onPress={() => ui.selectedEntry.set(entry().id)}
                  >
                    <Image
                      src={ENTRY_ICONS[entry().id] ?? "base/ui/item-margin-ink"}
                      class="w-11 h-11 rounded-sm border border-amber-300/30 object-cover flex-none"
                    />
                    <View class="flex-1 min-w-0 flex-col gap-y-0.5">
                      <Text class="font-serif text-sm font-semibold text-amber-50 text-start">
                        {t(entry().titleKey)}
                      </Text>
                      <Text class="font-sans text-xs leading-snug text-amber-100/75 text-start">
                        {t(entry().bodyKey)}
                      </Text>
                    </View>
                  </Pressable>
                )}
              </For>
            </Show>
          </Scroll>
        </View>
      </Show>

      {/* Bottom-center Dialogue Box: dark frosted obsidian glass, portrait, serif copy & choice rows */}
      <View class="absolute bottom-5 start-1/2 -translate-x-1/2 w-pane-lg max-w-[54%] flex-col backdrop-blur-md bg-[#110c08]/88 border border-amber-200/25 rounded-sm shadow-float pointer-events-auto overflow-hidden">
        <View class="flex-row items-center gap-x-4 px-5 pt-4 pb-3 border-b border-amber-200/12">
          <Image
            src={isNarrator() ? "base/ui/item-margin-ink" : "base/ui/solen-portrait"}
            class="w-16 h-16 rounded-sm border border-amber-300/35 object-cover flex-none"
          />
          <View class="flex-1 min-w-0 flex-col gap-y-1">
            <Text class="font-title text-xs tracking-[0.2em] uppercase text-amber-300/90 text-start">
              {t(speakerKeyFor(currentNode()))}
            </Text>
            <Text class="font-serif text-base leading-relaxed text-amber-50/95 text-start">
              {t(lineKeyFor(currentNode(), rapport()))}
            </Text>
          </View>
        </View>

        <Show when={replies().length > 0}>
          <View class="flex-col gap-y-1.5 px-4 py-3 bg-black/25">
            <For each={replies()} key={(r) => r.id}>
              {(reply) => (
                <Pressable
                  class="w-full flex-row items-center justify-between gap-x-3 px-3 py-2 rounded-sm border border-amber-200/12 bg-[#1a130d]/70 hover:bg-amber-500/15 hover:border-amber-300/45"
                  onPress={() => {
                    const index = Number(reply().id);
                    if (Number.isInteger(index) && index >= 0) sendChoice(world, index);
                  }}
                >
                  <View class="flex-1 min-w-0 flex-row items-center gap-x-3">
                    <View class="w-5 h-5 rounded-sm bg-amber-500/20 border border-amber-300/40 items-center justify-center flex-none">
                      <Text class="font-mono text-[11px] font-bold text-amber-200">{String(reply().number)}</Text>
                    </View>
                    <Text class="flex-1 min-w-0 font-serif text-sm text-amber-50/95 text-start">
                      {reply().text}
                    </Text>
                  </View>
                  <Show when={reply().tag.length > 0}>
                    <View class={`px-2 py-0.5 rounded-sm border flex-none ${TONE_CLASS[reply().tagTone] ?? TONE_CLASS.accent}`}>
                      <Text class="font-title text-[10px] tracking-[0.14em] uppercase">
                        {reply().tag}
                      </Text>
                    </View>
                  </Show>
                </Pressable>
              )}
            </For>
          </View>
        </Show>
      </View>

      {/* Bottom-end subtle key hints */}
      <View class="absolute bottom-5 end-6 flex-col items-end gap-y-1.5">
        {[
          { action: "choice1", label: t("study.hint.choice1") },
          { action: "choice2", label: t("study.hint.choice2") },
          { action: "journal", label: t("study.hint.journal") },
          { action: "locale_cycle", label: t("study.hint.locale") },
        ].map((h) => (
          <View class="flex-row items-center gap-x-2 px-2 py-0.5 rounded-sm bg-[#0f0b08]/68 border border-amber-200/12">
            <InputGlyph action={h.action} size="sm" />
            <Text class="font-sans text-[11px] tracking-wider uppercase text-amber-100/80 whitespace-nowrap">{h.label}</Text>
          </View>
        ))}
      </View>
    </SafeFrame>
  );
}
