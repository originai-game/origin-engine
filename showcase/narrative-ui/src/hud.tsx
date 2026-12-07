import { For, Scroll, Show, Text, View, t, useRead, useResource, useStore, useWorld } from "@origingame/engine/ui";
import { Badge, Button, Divider, HudDock, Progress, Tab, Tabs } from "@origingame/engine/ui/controls";
import { ActionHints, Conversation, HudLabel, HudPlate } from "@origingame/engine/ui/game";
import { shellConfig } from "./shell-config.ts";
import { applySettings, narrativeUiStores, shellStores } from "./shell-state.ts";
import { ARTIFACT_ENTRIES, CLUE_ENTRIES, Investigation, NODE_CHOICES, NOTE_ENTRIES, STUDY_CONSTANTS, type JournalEntryDef } from "./state.ts";
import { readFlowSnapshot, sendChoice } from "./story.ts";

const LOCALE_BUTTONS = [
  { tag: "en", label: "EN" },
  { tag: "ar", label: "العربية" },
  { tag: "zh-CN", label: "中文" },
] as const;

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
 * Reactive narrative HUD:
 * - Reads ECS Investigation + og.flow state via useResource / useRead (0-FFI on idle ticks).
 * - Holds UI-session state (journal drawer, active tab, selected note) strictly in useStore.
 */
export function NarrativeHud() {
  const world = useWorld();
  const inv = useResource(Investigation);
  const flow = useRead(readFlowSnapshot);
  const ui = narrativeUiStores(world);
  const shell = shellStores(world);

  const drawerOpen = useStore(ui.drawerOpen);
  const activeTab = useStore(ui.activeTab);
  const selectedEntry = useStore(ui.selectedEntry);
  const settings = useStore(shell.settings);

  const currentNode = () => flow()?.node || inv()?.currentNode || "arrival";
  const rapport = () => inv()?.rapport ?? STUDY_CONSTANTS.initialRapport;
  const maxRapport = () => inv()?.maxRapport ?? STUDY_CONSTANTS.maxRapport;
  const clueMask = () => inv()?.clueMask ?? 0;
  const clueCount = () => inv()?.clueCount ?? 0;
  const artifactMask = () => inv()?.artifactMask ?? 1;
  const artifactCount = () => inv()?.artifactCount ?? 1;
  const isRtl = () => settings().language === "ar";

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
        used: false,
        ...(meta ? { tag: t(meta.tagKey), tagTone: meta.tagTone } : {}),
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

  const setLocale = (lang: string) => {
    if (!shellConfig.lang.includes(lang as (typeof shellConfig.lang)[number])) return;
    applySettings(world, { ...settings(), language: lang });
  };

  return (
    <>
      <HudDock slot="objectives" fallbackZone="top-start">
        <HudPlate variant="tactical" accent="start" class="w-pane-sm max-w-full bg-layer-1 border border-border gap-y-2">
          <View class="flex-row flex-wrap items-center justify-between gap-2">
            <HudLabel>{t("story.chapter.1")}</HudLabel>
            <Badge tone="gold" variant="soft">
              {t("study.clues.count", { count: clueCount(), total: STUDY_CONSTANTS.totalClues })}
            </Badge>
          </View>
          <Text role="heading" level={2} class="text-base font-semibold text-fg text-start">
            {t(`story.node.${currentNode()}`)}
          </Text>
          <View class="flex-col gap-y-1">
            <View class="flex-row items-center justify-between">
              <Text class="text-xs text-fg-muted">{t("study.rapport")}</Text>
              <Text class="text-xs font-semibold text-accent tabular-nums">
                {t("study.rapport.value", { value: rapport(), max: maxRapport() })}
              </Text>
            </View>
            <Progress size="sm" value={rapport()} label={t("study.rapport")} />
          </View>
        </HudPlate>
      </HudDock>

      <HudDock slot="minimap" fallbackZone="top-end">
        <View class="flex-row flex-wrap items-center gap-2 bg-layer-1 border border-border rounded-lg p-2">
          <View class="flex-row items-center gap-1" role="group" label={t("shell.language")}>
            {LOCALE_BUTTONS.map((loc) => (
              <Button
                id={`locale-${loc.tag}`}
                size="sm"
                variant={settings().language === loc.tag ? "primary" : "ghost"}
                onPress={() => setLocale(loc.tag)}
                label={loc.label}
              >
                <Text>{loc.label}</Text>
              </Button>
            ))}
          </View>
          <Badge tone={isRtl() ? "accent" : "neutral"} variant="outline">
            {isRtl() ? t("study.dir.rtl") : t("study.dir.ltr")}
          </Badge>
          <Button
            id="toggle-journal"
            size="sm"
            variant={drawerOpen() ? "primary" : "neutral"}
            onPress={() => ui.drawerOpen.set(!drawerOpen())}
            label={drawerOpen() ? t("study.journal.close") : t("study.journal.open")}
          >
            <Text>{drawerOpen() ? t("study.journal.close") : t("study.journal.open")}</Text>
          </Button>
        </View>
      </HudDock>

      <Show when={drawerOpen()}>
        <HudDock slot="drawer" zone="center-end">
          <View
            class="w-pane-sm h-full max-w-full max-h-full flex-col bg-layer-1 border border-border rounded-lg overflow-hidden"
            role="region"
            label={t("study.journal.title")}
          >
            <View class="flex-row items-center justify-between bg-layer-2 px-4 py-3">
              <Text role="heading" level={2} class="text-base font-semibold text-fg">
                {t("study.journal.title")}
              </Text>
              <Badge tone="info" variant="soft">
                {t("study.clues.count", { count: clueCount(), total: STUDY_CONSTANTS.totalClues })}
              </Badge>
            </View>
            <Divider />
            <View class="bg-layer-2 px-3 pt-1">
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
            <Divider />
            <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-y-2 p-3">
              <Show
                when={visibleEntries().length > 0}
                fallback={
                  <View class="bg-layer-2 border border-border rounded-md p-3">
                    <Text class="text-sm text-fg-muted text-start">{t("study.empty.clues")}</Text>
                  </View>
                }
              >
                <For each={visibleEntries()} key={(entry) => entry.id}>
                  {(entry) => (
                    <View
                      class={`flex-col gap-y-1 rounded-md border p-3 ${
                        selectedEntry() === entry().id
                          ? "bg-layer-3 border-accent"
                          : "bg-layer-2 border-border"
                      }`}
                      role="button"
                      tabIndex={0}
                      onPress={() => ui.selectedEntry.set(entry().id)}
                    >
                      <Text class="text-sm font-semibold text-fg text-start">
                        {t(entry().titleKey)}
                      </Text>
                      <Text class="text-xs text-fg-muted text-start">
                        {t(entry().bodyKey)}
                      </Text>
                    </View>
                  )}
                </For>
              </Show>
            </Scroll>
          </View>
        </HudDock>
      </Show>

      <HudDock slot="dialogue" fallbackZone="bottom-center">
        <View class="w-pane-lg max-w-full">
          <Conversation
            speaker={t(speakerKeyFor(currentNode()))}
            portrait={0}
            line={t(lineKeyFor(currentNode(), rapport()))}
            replies={replies()}
            selected=""
            onReply={(_e, key) => {
              const index = Number(key);
              if (Number.isInteger(index) && index >= 0) sendChoice(world, index);
            }}
          />
        </View>
      </HudDock>

      <HudDock slot="hints" fallbackZone="bottom-end">
        <ActionHints
          hints={[
            { action: "choice1", hint: t("study.hint.choice1") },
            { action: "choice2", hint: t("study.hint.choice2") },
            { action: "journal", hint: t("study.hint.journal") },
            { action: "locale_cycle", hint: t("study.hint.locale") },
          ]}
        />
      </HudDock>
    </>
  );
}
