import { defineSystem, og, type Entity, type World } from "@origingame/engine";

/** Solen speaks off camera: frame the open ledger during testimony, then push in on the seal. */
const SHOTS = [
  { name: "shot-study", at: { x: 0.4, y: 2.1, z: 4.4 }, look: "oak-desk", offset: { x: 0, y: 1.1, z: 0 }, fov: 44, priority: 1 },
  { name: "shot-solen", at: { x: 0.55, y: 2.05, z: 1.25 }, look: "oak-desk", offset: { x: 0, y: 0.79, z: 0 }, fov: 32, priority: 0 },
  { name: "shot-codex", at: { x: -0.22, y: 1.24, z: 0.34 }, look: "vault-reliquary", offset: { x: 0, y: 0.13, z: 0 }, fov: 26, priority: 0 },
] as const;

/** Spawns the virtual cameras story lines name as their `shot`, and how the brain blends between them. */
export function startShots(world: World): void {
  for (const shot of SHOTS) {
    const target = world.find(shot.look);
    const e = world.spawn({ name: shot.name, position: shot.at });
    if (!e.ok) throw new Error(e.reason);
    world.insert(e.value, og.VirtualCamera, {
      priority: shot.priority,
      enabled: shot.priority > 0,
      lookAt: target ?? (0 as Entity),
      lookOffset: shot.offset,
      fov: shot.fov,
      blendTime: -1,
    });
  }
  const brain = world.resource(og.CameraBrain);
  if (brain.ok) {
    brain.value.enabled = true;
    brain.value.blendTime = 0.9;
    brain.value.blendEase = "power2.inOut";
  }
  const story = world.resource(og.Story);
  if (story.ok) story.value.shotBlend = 0.8;
}

/** Notes each cut the brain makes to a line's shot. */
export const ShotDirector = defineSystem("ShotDirector", { reads: [og.CameraCut], access: { resources: [og.CameraBrain, og.Story] } }, (_q, _t, world) => {
  const brain = world.resource(og.CameraBrain);
  if (!brain.ok || brain.value.solo === 0) return;
  const solo = world.nameOf(brain.value.solo) ?? "";
  og.assert.sometimes(brain.value.live === brain.value.solo, "a line's shot is live", { shot: solo });
  og.assert.each(solo, solo.startsWith("shot-"), "a story solo is one of the study's shots");
});

/** Camera facts for tests. */
export function shotFacts(world: World) {
  const brain = world.resource(og.CameraBrain);
  const story = world.resource(og.Story);
  return {
    liveShot: brain.ok && brain.value.live !== 0 ? world.nameOf(brain.value.live) ?? "" : "",
    soloShot: brain.ok && brain.value.solo !== 0 ? world.nameOf(brain.value.solo) ?? "" : "",
    shotBlend: story.ok ? story.value.shotBlend : 0,
  };
}
