// The whole case, played by hand with no model to answer: the title, the rooms,
// the talk (a question of his own too), an accusation that fails and one that holds.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

type At = readonly [x: number, z: number, heading: number];

/** Writes a script by hand's order: each call's seconds follow the last's step. */
function script() {
  const steps: string[] = [];
  const at = (dt: number, step: string) => { if (dt) steps.push(`wait:${dt}`); steps.push(step); };
  const key = (code: string, held = 0.1) => { at(0.1, `key_down:${code}`); at(held, `key_up:${code}`); };
  return {
    at, key,
    /** Stands him somewhere, a step short of what he faces, and lets him walk to it. */
    go([x, z, heading]: At) {
      at(0.1, `teleport:detective:${x},0.2,${z}`);
      at(0, `set:detective.og.OrbitCamera.azimuth=${(heading + Math.PI).toFixed(3)}`);
      at(0.3, "key_down:KeyW"); at(0.2, "key_up:KeyW"); at(0.4, "expect:state:talkingTo==nobody");
    },
    talk(who: string, at_: At) { this.go(at_); key("KeyE"); at(0.1, `wait:2:state:talkingTo==${who}`); },
    look(fact: string, at_: At) { this.go(at_); key("KeyE"); at(0.1, `wait:1:state:latest==${fact}`); },
    leave() { at(0.2, "ui:activate:#leave"); at(0.1, "wait:2:state:talkingTo==nobody"); },
    pick(n: number, line: string) { key(`Digit${n}`); at(0.1, `wait:2:state:line==a.${line}`); },
    accuse(who: string, presence: string, alibi: string, motive: string) {
      at(0.2, "ui:activate:#accuse"); at(0.6, `ui:select:#accuse-who:${who}`);
      for (const [part, name] of Object.entries({ presence, alibi, motive })) at(0.3, `ui:select:#accuse-${part}:${name}`);
      at(0.3, "ui:activate:#accuse-go");
    },
    done: () => steps.join(";"),
  };
}

const NORTH = Math.PI, SOUTH = 0, EAST = Math.PI / 2;

test("the case can be solved with no model, after a wrong and a thin accusation", async () => {
  const s = script();
  s.at(0, "wait:2:state:built==true"); s.at(0, "show:playing");
  s.at(0.5, "expect:state:found==0");

  // Through the noodle shop's door on foot, then to the counter.
  s.go([-2.3, 4.0, SOUTH]); s.key("KeyE"); s.at(0.8, "key_down:KeyW"); s.at(1.6, "expect:state:indoors==true"); s.at(0, "key_up:KeyW");
  s.talk("mei", [-0.3, 8.5, SOUTH]);
  s.pick(1, "mei.saw"); s.pick(2, "mei.power");
  // In his own words: nobody answers but the written line nearest to them.
  s.at(0.2, "ui:type:#say:J1 小高来取过外卖吗"); s.at(1, "expect:state:line==a.mei.power"); s.key("Enter"); s.at(0.1, "wait:12:state:line==a.mei.gao");
  s.leave();
  s.look("register", [1.2, 8.4, SOUTH]);

  s.talk("officer", [-7.7, -2.9, NORTH]);
  s.pick(3, "officer.rule");
  s.accuse("gao", "mei.saw", "register", "register"); s.at(0.2, "wait:2:state:ending==wrong"); s.at(0.8, "ui:activate:#again");

  s.look("umbrella", [-9.2, -6.0, EAST]);
  s.look("safe", [-8.6, -10.6, NORTH]);
  s.look("clock", [-9.6, -11.2, NORTH]);
  s.look("pledge", [-4.9, -8.8, NORTH]);
  s.look("scale", [-2.4, -8.8, NORTH]);
  s.talk("song", [-3.6, -8.8, NORTH]); s.pick(1, "song.alibi"); s.pick(3, "song.pledge"); s.leave();
  s.talk("gao", [1.9, 2.9, SOUTH]); s.pick(3, "gao.tape"); s.leave();

  s.talk("officer", [-7.7, -2.9, NORTH]);
  s.accuse("song", "mei.saw", "scale", "song.pledge"); s.at(0.2, "wait:2:state:ending==thin"); s.at(0.8, "ui:activate:#again");
  s.talk("officer", [-7.7, -2.9, NORTH]);
  s.accuse("song", "gao.tape", "scale", "pledge"); s.at(0.2, "wait:2:state:ending==solved");
  // Over again: nothing is known.
  s.at(1, "ui:activate:#restart"); s.at(1, "expect:state:found==0"); s.at(0, "expect:state:ending==none"); s.at(0.1, "quit");

  const run = await runPlaytest({ commands: s.done() });
  expect(run.quit).toBe(true);
}, 240_000);
