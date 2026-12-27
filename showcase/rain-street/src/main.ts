import { og } from "@origingame/engine";
import { Case, foundOf } from "./case.ts";
import { Build, Loading, LoadingDone, built, startLoading } from "./loading.ts";
import { Doors, Player, Speaking, TalkView, startPlayer } from "./player.ts";
import { startHour } from "./sky.ts";
import { Conversation, Faces, Talk, Verdict } from "./talk.ts";
import { mountTalk } from "./talk-ui.tsx";
import { must } from "./must.ts";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  resources: [Loading, Case, Speaking, Talk],
  go: { entity: "detective", move: "move" },
  systems: [Build, LoadingDone, screens.router, NewGame, ...og.systems.interact, Player, Doors, TalkView, Conversation, Faces, Verdict, ...og.systems.rig],
  commands: screens.commands,
  commandHelp: screens.commandHelp,
  start(world) {
    startHour(world);
    startPlayer(world);
    startUi(world);
    startLoading(world);
  },
  ui(world) {
    mountUi(world);
    mountTalk(world);
  },
  facts(world) {
    const c = must(world.resource(Case)), talk = must(world.resource(Talk)), him = world.find("detective"), me = him === null ? null : world.get(him, og.Transform);
    return {
      tick: world.tick, built: built(world),
      found: foundOf(c.found).length, latest: c.latest, ending: c.ending || "none", indoors: must(world.resource(Speaking)).indoors,
      talkingTo: talk.with || "nobody", line: talk.line || talk.key, asks: talk.asks, answered: talk.answered, written: talk.written,
      position: me?.ok ? [me.value.position.x, me.value.position.y, me.value.position.z].map((v) => Number(v.toFixed(2))) : [],
    };
  },
});
