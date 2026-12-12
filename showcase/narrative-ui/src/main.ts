import { og, type World } from "@origingame/engine";
import { ArchiveCatalogue, ArchiveRecord, archiveCommands, archiveFacts, startArchive } from "./archive.ts";
import { Achievements, StudyAchievements, achievementFacts, startAchievements } from "./achievements.ts";
import { StudyMix, StudySound, soundFacts, startSound } from "./audio.ts";
import { CaseLog, CaseQuests, caseFacts, startCase } from "./case.ts";
import { ControlsLog, StudyControls, controlsFacts, defineStudyInputs } from "./controls.ts";
import { Cutscene, ReliquaryCutscene, cutsceneFacts, startCutscene } from "./cutscene.ts";
import { EvidenceLedger, evidenceFacts, startEvidence } from "./evidence.ts";
import { LoadingGate, loadingFacts, reportLoading } from "./loading.ts";
import { CaseClock, LocaleSwitch, localeFacts, startLocale } from "./locale.ts";
import { Preferences, StudyPreferences, preferenceFacts, startPreferences } from "./preferences.ts";
import { CaseSave, CaseSaves, SAVE_MIGRATIONS, SAVE_VERSION, saveFacts, startSave } from "./save.ts";
import { ShotDirector, shotFacts, startShots } from "./shots.ts";
import { Investigation } from "./state.ts";
import { ChapterBookmark, StudyStory, startStudyStory, storyFacts } from "./story.ts";
import { PropMotion, StudyMotion, buildStudy, studyFacts } from "./study.ts";
import { SolenTestimony, Testimony, sayWelcome, startTestimony, testimonyFacts } from "./testimony.ts";
import { StudyShell, mountUi, narrativeUiStores, screens, startUi } from "./ui.tsx";

function uiFacts(world: World) {
  const ui = narrativeUiStores(world);
  return {
    drawerOpen: ui.scope.get(ui.drawerOpen) ? 1 : 0,
    activeTab: ui.scope.get(ui.activeTab),
    settingsOpen: ui.scope.get(ui.settingsOpen) ? 1 : 0,
    wheelOpen: ui.scope.get(ui.wheelOpen) ? 1 : 0,
    selectedEntry: ui.scope.get(ui.selectedEntry).id,
    selectedBy: ui.scope.get(ui.selectedEntry).source,
  };
}

export default og.game({
  states: screens.states,
  saveVersion: SAVE_VERSION,
  migrations: SAVE_MIGRATIONS,
  resources: [Investigation, ChapterBookmark, Testimony, CaseLog, Cutscene, StudySound, CaseClock, ControlsLog, Preferences, CaseSave, Achievements, PropMotion, ArchiveRecord],
  systems: [
    screens.router,
    StudyShell,
    StudyControls,
    LocaleSwitch,
    StudyStory,
    EvidenceLedger,
    ArchiveCatalogue,
    SolenTestimony,
    CaseQuests,
    ReliquaryCutscene,
    ShotDirector,
    StudyMotion,
    StudyMix,
    StudyAchievements,
    LoadingGate,
    StudyPreferences,
    CaseSaves,
  ],
  commands: { ...screens.commands, ...archiveCommands },
  start(world) {
    defineStudyInputs(world);
    startLocale(world);
    reportLoading(world, "strings", 0.2);
    buildStudy(world);
    reportLoading(world, "study", 0.5);
    startEvidence(world);
    startArchive(world);
    startStudyStory(world);
    startTestimony(world);
    startShots(world);
    sayWelcome(world);
    startCase(world);
    startCutscene(world);
    reportLoading(world, "story", 0.8);
    startSound(world);
    startPreferences(world);
    startAchievements(world);
    startSave(world);
    startUi(world);
    const start = world.saveCheckpoint("start");
    if (!start.ok) throw new Error(start.reason);
  },
  ui: mountUi,
  facts: (world) => ({
    tick: world.tick,
    ...storyFacts(world),
    ...evidenceFacts(world),
    ...archiveFacts(world),
    ...testimonyFacts(world),
    ...caseFacts(world),
    ...cutsceneFacts(world),
    ...shotFacts(world),
    ...studyFacts(world),
    ...soundFacts(world),
    ...localeFacts(world),
    ...controlsFacts(world),
    ...preferenceFacts(world),
    ...saveFacts(world),
    ...achievementFacts(world),
    ...loadingFacts(world),
    ...uiFacts(world),
  }),
});
