// Audio events: each a set of variations on an entity that a system triggers
// (og.AudioEvent), pitched and levelled a little differently every time.
import { og, type Entity, type World } from "@origingame/engine";
import { must } from "./util.ts";

export interface SfxDesc {
  volume?: number;
  pitchJitter?: number;
  volumeJitter?: number;
  cooldown?: number;
  maxVoices?: number;
  playbackRate?: number;
}

/** An audio event named `name` under `parent`, heard where it stands. */
export function sfx(world: World, parent: Entity, name: string, sounds: readonly string[], d: SfxDesc = {}): Entity {
  const e = must(world.spawn({ name: `${world.nameOf(parent)}/${name}`, parent, position: { x: 0, y: 1.2, z: 0 } }));
  must(world.insert(e, og.AudioEvent, {
    sounds: sounds.map((s) => must(og.load.sound(world, `base/sounds/${s}`))),
    volume: d.volume ?? 1,
    pitchJitter: d.pitchJitter ?? 1.5,
    volumeJitter: d.volumeJitter ?? 1.5,
    cooldown: d.cooldown ?? 0,
    maxVoices: d.maxVoices ?? 3,
    playbackRate: d.playbackRate ?? 1,
    spatial: true,
    refDistance: 3,
    maxDistance: 40,
  }));
  return e;
}

/** Play `parent`'s audio event `name`. */
export function play(world: World, parent: Entity, name: string): void {
  const e = world.find(`${world.nameOf(parent)}/${name}`);
  if (e !== null) must(world.set(e, og.AudioEvent, { trigger: true }));
}
