import { og } from "@origingame/engine";
import { Case, foundOf } from "./case.ts";
import { startPeople } from "./people.ts";
import { Doors, Player, Speaking, startPlayer } from "./player.ts";
import { furnish } from "./rooms.ts";
import { lightStreet } from "./signs.ts";
import { startNight } from "./sky.ts";
import { buildStreet, kit } from "./street.ts";
import { Conversation, Talk, Verdict } from "./talk.ts";
import { mountTalk } from "./talk-ui.tsx";
import { must } from "./must.ts";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  resources: [Case, Speaking, Talk],
  systems: [screens.router, NewGame, ...og.systems.interact, Player, Doors, Conversation, Verdict, ...og.systems.rig],
  commands: screens.commands,
  commandHelp: screens.commandHelp,
  start(world) {
    startNight(world);
    const k = kit(world);
    const doors = buildStreet(world, k);
    lightStreet(world, k);
    furnish(world, k);
    startPeople(world);
    startPlayer(world, doors);
    startUi(world);
  },
  ui(world) {
    mountUi(world);
    mountTalk(world);
  },
  facts(world) {
    const c = must(world.resource(Case)), talk = must(world.resource(Talk)), me = world.get(world.find("detective")!, og.Transform);
    return {
      tick: world.tick,
      found: foundOf(c.found).length, latest: c.latest, ending: c.ending || "none", indoors: must(world.resource(Speaking)).indoors,
      talkingTo: talk.with || "nobody", line: talk.line || talk.key, asks: talk.asks, answered: talk.answered, written: talk.written,
      position: me.ok ? [me.value.position.x, me.value.position.y, me.value.position.z].map((v) => Number(v.toFixed(2))) : [],
    };
  },
});
