import { og } from "@origingame/engine";
import { Archive, ArchiveSystem, archiveCommands, archiveFacts } from "./archive.ts";
import { Film, openStage } from "./film.ts";
import { renderHud } from "./hud.tsx";
import { Shell, shellCommands, shellStates, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";

// Embers of the Archive: a short film (prologue footage, a live vigil on the
// Ember Dais, three rites) that ends in the Archive of Spells, the gallery of
// every VFX pack. The flow paces it (started from the stage delivery pack,
// src/film.ts); this game holds the conversation that picks the rite and
// turns the gallery's pages.
export default og.game({
  states: shellStates,
  resources: [Archive, Film],
  systems: [Shell, ArchiveSystem],
  commands: { ...shellCommands, ...archiveCommands },
  start(world) {
    openStage(world);
    startShell(world);
  },
  ui(world) {
    mountShell(world, () => renderHud(world));
  },
  facts: archiveFacts,
});
