import { For, Image, Scroll, Show, Text, View, type ChangeDetails, t, useRead, useStore } from "@origingame/engine/ui";
import { Backlog, Tab, Tabs } from "@origingame/engine/ui/controls";
import { readQuests } from "./case.ts";
import { heldEvidence, type EvidenceKind } from "./evidence.ts";
import { FolioList } from "./folio-list.tsx";
import { readCaseHeader } from "./locale.ts";
import { STUDY_CONSTANTS } from "./state.ts";
import { readCaseMap, readTranscript } from "./story.ts";
import type { NarrativeUiStores } from "./ui.tsx";

const JOURNAL_TABS = ["clues", "artifacts", "notes", "map", "transcript"] as const;
const TAB_KIND: Readonly<Record<string, EvidenceKind>> = { clues: "clue", artifacts: "artifact", notes: "note" };

export function Folio(props: { ui: NarrativeUiStores; compact: boolean }) {
  const ui = props.ui;
  const activeTab = useStore(ui.activeTab);
  const selectedEntry = useStore(ui.selectedEntry);
  const header = useRead(readCaseHeader);
  const quests = useRead(readQuests);
  const caseMap = useRead(readCaseMap);
  const transcript = useRead(readTranscript);
  const evidence = useRead((w) => ({ clue: heldEvidence(w, "clue"), artifact: heldEvidence(w, "artifact"), note: heldEvidence(w, "note") }));
  const entries = () => {
    const kind = TAB_KIND[activeTab()];
    return kind ? evidence()?.[kind] ?? [] : [];
  };
  const selection = () => {
    const entry = entries().find((e) => e.id === selectedEntry().id);
    return entry ? t(entry.title) : "";
  };

  return (
    <View class="absolute inset-0 pointer-events-none bg-gradient-to-l rtl:bg-gradient-to-r from-shade via-shade/90 to-transparent">
      <View role="region" label={t("study.journal.title")} class={`absolute ${props.compact ? "inset-x-3 top-10 bottom-2 bg-shade/85 px-2" : "end-8 top-20 bottom-8 w-[46%] min-w-[31rem]"} flex-col pointer-events-auto`}>
        <View class="flex-row items-center justify-between py-2">
          <Text role="heading" level={2} class={`font-serif ${props.compact ? "text-lg" : "text-2xl"} text-amber-50`}>{t("study.journal.title")}</Text>
          <View class="flex-row gap-x-3 items-center">
            <Text class="font-serif text-sm text-amber-100">{t("study.rapport")}</Text>
            <Text class="text-sm text-amber-300 tabular-nums">{t("study.rapport.value", { value: header()?.trust ?? "", max: STUDY_CONSTANTS.maxRapport })}</Text>
            <Text class="text-sm text-amber-200">{header()?.clues}</Text>
          </View>
        </View>
        <Tabs value={activeTab()} onValueChange={(v: string) => ui.activeTab.set(v)} variant="underline" bumpers={false} label={t("study.journal.title")}>
          {JOURNAL_TABS.map((tab) => (
            <Tab value={tab} class="px-2" markClass="bg-amber-400" autofocus={tab === activeTab()}>
              <Text class="font-serif text-sm">{t(`study.tab.${tab}`)}</Text>
            </Tab>
          ))}
        </Tabs>
        <Show when={activeTab() !== "transcript"} fallback={<Backlog class="flex-1 p-3" label={t("study.tab.transcript")} lines={transcript() ?? []} textClass="font-serif text-sm leading-snug" />}>
          <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-y-3 py-3">
            <Show when={TAB_KIND[activeTab()] !== undefined}>
              <Show when={entries().length > 0} fallback={<Text class="font-serif italic text-amber-100/75 text-start">{t("study.empty.clues")}</Text>}>
                <FolioList.Root
                  id="folio-entries"
                  items={entries().map((e) => e.id)}
                  value={selectedEntry().id}
                  valueText={selection()}
                  onValueChange={(id: string, d: ChangeDetails) => ui.selectedEntry.set({ id, source: d.source })}
                  label={t("study.folio.entries")}
                >
                  <For each={entries()} key={(entry) => entry.id}>
                    {(entry) => (
                      <FolioList.Item id={entry().id} class="w-full items-start border-s-2 border-transparent selected:border-amber-300 hover:bg-amber-200/5 selected:bg-gradient-to-r rtl:selected:bg-gradient-to-l selected:from-amber-300/15 selected:to-transparent">
                        <Image src={entry().icon} class="size-11 object-cover flex-none" />
                        <View class="flex-1 min-w-0 flex-col gap-y-1">
                          <Text class="font-serif text-base text-amber-50 text-start">{t(entry().title)}</Text>
                          <Text class="font-serif text-sm leading-snug text-amber-100/80 text-start">{t(entry().body)}</Text>
                          <Show when={entry().archive !== ""}>
                            <Text class="text-xs italic text-amber-300/75 text-start">{t("study.folio.filedFrom", { archive: t(entry().archive) })}</Text>
                          </Show>
                        </View>
                      </FolioList.Item>
                    )}
                  </For>
                </FolioList.Root>
              </Show>
              <Show when={activeTab() === "clues"}>
                <For each={quests() ?? []} key={(q) => q.id}>
                  {(q) => (
                    <View class="flex-col gap-y-1 border-t border-amber-200/20 pt-3">
                      <View class="flex-row items-center gap-x-3">
                        <Text class="font-serif text-base text-amber-200 text-start">{q().title}</Text>
                        <Show when={q().status === "failed" || q().status === "completed"}>
                          <Text class="font-serif text-sm italic text-amber-100/70">{t(`quest.${q().status}`)}</Text>
                        </Show>
                      </View>
                      <For each={q().objectives} key={(o) => o.id}>
                        {(o) => <Text class={`font-serif text-sm text-start ${o().done ? "text-amber-100/50 line-through" : "text-amber-100/90"}`}>{o().text}</Text>}
                      </For>
                    </View>
                  )}
                </For>
              </Show>
              <Show when={activeTab() === "notes"}>
                <Text class="font-serif text-sm italic text-amber-200/80 text-start">{header()?.charter}</Text>
                <Text class="font-serif text-xs text-amber-100/70 text-start">{header()?.opened}</Text>
                <Text class="font-serif text-xs text-amber-100/70 text-start">{header()?.elapsed}</Text>
              </Show>
            </Show>
            <Show when={activeTab() === "map"}>
              <For each={caseMap() ?? []} key={(n) => n.node}>
                {(n) => <Text class={`font-serif text-base text-start ${n().reached ? "text-amber-50" : "text-amber-100/50 italic"}`}>{n().reached ? t(n().title) : t("study.map.unvisited")}</Text>}
              </For>
            </Show>
          </Scroll>
        </Show>
      </View>
    </View>
  );
}
