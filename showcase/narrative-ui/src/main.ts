import { og, type World } from "@origingame/engine";
import { Investigation } from "./state.ts";
import { StudyStory, defineStudyInputs, readFlowSnapshot, startStudyStory } from "./story.ts";
import { StudyAmbience, buildStudy } from "./study.ts";
import { UiRouter, gameCommands, gameStates, mountUi, narrativeUiStores, startUi } from "./ui.tsx";

function studyFacts(world: World) {
  const inv = world.resource(Investigation);
  const flow = readFlowSnapshot(world);
  const locale = og.i18n.locale(world);
  const ui = narrativeUiStores(world);
  return {
    tick: world.tick,
    node: inv.ok ? inv.value.currentNode : "",
    flowNode: flow.node,
    held: flow.held ? 1 : 0,
    windowOpen: flow.windowOpen ? 1 : 0,
    choiceCount: flow.choices.length,
    choicesTaken: inv.ok ? inv.value.choicesTaken : 0,
    lastChoice: inv.ok ? inv.value.lastChoice : "",
    rapport: inv.ok ? inv.value.rapport : 0,
    clueMask: inv.ok ? inv.value.clueMask : 0,
    clueCount: inv.ok ? inv.value.clueCount : 0,
    artifactMask: inv.ok ? inv.value.artifactMask : 0,
    artifactCount: inv.ok ? inv.value.artifactCount : 0,
    endingsReached: inv.ok ? inv.value.endingsReached : 0,
    locale: locale.active,
    direction: locale.direction,
    drawerOpen: ui.scope.get(ui.drawerOpen) ? 1 : 0,
    activeTab: ui.scope.get(ui.activeTab),
  };
}

export default og.game({
  states: gameStates,
  resources: [Investigation],
  systems: [UiRouter, StudyStory, StudyAmbience],
  commands: gameCommands,
  start(world) {
    defineStudyInputs(world);
    buildStudy(world);
    startStudyStory(world);
    startUi(world);
  },
  ui: mountUi,
  facts: studyFacts,
});
