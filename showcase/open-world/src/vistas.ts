import { defineResource, defineSystem, Entity, f32, i32, og, type Vector3, type World } from "@origingame/engine";
import { GROTTO_ARCH, GROTTO_BLOWHOLE, GROTTO_CHAMBER, GROTTO_MOUTH } from "../lib/landmarks.ts";
import { barrowAt, Earthworks } from "./earthworks.ts";
import { groundAt, Island, type Settlement } from "./island.ts";
import { Lodge } from "./lodge.ts";

/** A named viewpoint: its eye and what it looks at; with `ground`, each y is metres above the ground there. */
interface Vista {
  readonly name: string;
  readonly eye: Vector3;
  readonly at: Vector3;
  readonly ground?: boolean;
  /** On the first road: eye and at are then in the road's frame (x across it, z along it) about its station a third of the way along. */
  readonly road?: boolean;
  /**
   * At the lodge (src/lodge.ts): eye and at are then in its front door's frame (x to the right seen from outside,
   * z out from the door) about its foot, y above the ground outside, the front door's floor or the upper floor's.
   */
  readonly lodge?: "outside" | "floor" | "upper";
  /** About the barrow (src/earthworks.ts): eye and at are then metres from its middle. */
  readonly barrow?: boolean;
}

/** The island's fixed viewpoints: the grotto's in metres, the lodge's about its front door. */
const FIXED: readonly Vista[] = [
  { name: "the island from the sea", eye: { x: 0, y: 260, z: 300 }, at: { x: 0, y: 20, z: 0 } },
  { name: "the village from the air", eye: { x: 60, y: 80, z: 140 }, at: { x: -15, y: 22, z: 60 } },
  { name: "the grotto's mouth", eye: { x: GROTTO_MOUTH.x + 4, y: 6, z: GROTTO_MOUTH.z + 16 }, at: { x: GROTTO_MOUTH.x, y: 4, z: GROTTO_MOUTH.z - 2 } },
  { name: "the sea arch", eye: { x: GROTTO_ARCH.x - 2, y: 4, z: GROTTO_ARCH.z + 16 }, at: { x: GROTTO_ARCH.x, y: 5, z: GROTTO_ARCH.z } },
  { name: "the grotto's chamber", eye: { x: GROTTO_CHAMBER.x + 2.4, y: GROTTO_CHAMBER.y + 1.6, z: GROTTO_CHAMBER.z + 7.2 }, at: { x: GROTTO_CHAMBER.x - 0.8, y: GROTTO_CHAMBER.y + 1.9, z: GROTTO_CHAMBER.z - 1.8 } },
  { name: "the blowhole", eye: { x: GROTTO_BLOWHOLE.x + 7, y: 31, z: GROTTO_BLOWHOLE.z + 8 }, at: { x: GROTTO_BLOWHOLE.x, y: 8, z: GROTTO_BLOWHOLE.z } },
  { name: "the lodge from the street", eye: { x: -2, y: 1.7, z: 12 }, at: { x: 0, y: 2, z: 0 }, lodge: "outside" },
  { name: "the lodge's foundation and steps", eye: { x: 5, y: 1.4, z: 5 }, at: { x: 0, y: 0.6, z: 0 }, lodge: "outside" },
  { name: "the lodge's hall", eye: { x: 0.3, y: 1.6, z: -1.2 }, at: { x: 0, y: 0.8, z: -6 }, lodge: "floor" },
  { name: "the lodge's upper floor", eye: { x: 0.3, y: 1.6, z: -1.5 }, at: { x: 0, y: 0.9, z: -6 }, lodge: "upper" },
];

/** The island's viewpoints, V steps through them and back to the explorer's own camera: the fixed ones, then the first road's. */
export const VISTAS: readonly Vista[] = [
  ...FIXED,
  { name: "down the road", eye: { x: 0, y: 1.7, z: 0 }, at: { x: 0, y: 1.2, z: 20 }, ground: true, road: true },
  { name: "the road's cut and verge", eye: { x: 9, y: 3, z: 0 }, at: { x: 0, y: 0.3, z: 0 }, ground: true, road: true },
  { name: "the barrow", eye: { x: -5, y: 3.5, z: 4 }, at: { x: 0, y: -0.3, z: 0 }, ground: true, barrow: true },
];

/** Which viewpoint is shown (-1: none, the explorer's camera) and the virtual camera that shows it. */
export const Vistas = defineResource("Vistas", {
  index: i32(-1),
  shown: i32(-1),
  vcam: Entity(),
  /** The first road's station a third of the way along it, and its direction there. */
  roadX: f32(0),
  roadZ: f32(0),
  alongX: f32(0),
  alongZ: f32(1),
});

function defineVistaInputs(world: World): void {
  og.input.defineAction(world, { name: "vista", label: "Vista", actionMap: "gameplay", bindings: [{ control: "KeyV" }] });
}

export function startVistas(world: World, { roads }: Settlement): void {
  defineVistaInputs(world);
  const cam = world.spawn({ name: "cam/vista" });
  if (!cam.ok) return;
  world.insert(cam.value, og.VirtualCamera, { priority: 40, enabled: false, fov: 55, blendTime: 0 });
  const vistas = world.resource(Vistas);
  if (!vistas.ok) return;
  vistas.value.vcam = cam.value;
  const stations = roads[0]?.stations ?? [];
  const i = Math.floor(stations.length / 3);
  const a = stations[i]?.position;
  const b = stations[Math.min(stations.length - 1, i + 4)]?.position;
  if (a === undefined || b === undefined) return;
  const len = Math.hypot(b.x - a.x, b.z - a.z) || 1;
  Object.assign(vistas.value, { roadX: a.x, roadZ: a.z, alongX: (b.x - a.x) / len, alongZ: (b.z - a.z) / len });
}

/** V steps to the next viewpoint; the vista camera cuts to it, or lets the explorer's cameras go live again. */
export const VistaCamera = defineSystem(
  "VistaCamera",
  { reads: [og.Terrain, Island, Lodge, Earthworks], writes: [Vistas, og.VirtualCamera, og.Transform], state: "session", value: "playing" },
  (_q, _time, world) => {
    const vistas = world.resource(Vistas);
    if (!vistas.ok || vistas.value.vcam === 0) return;
    const v = vistas.value;
    if (og.input.isActionJustPressed(world, "vista")) v.index = v.index + 1 >= VISTAS.length ? -1 : v.index + 1;
    if (v.index === v.shown) return;
    v.shown = v.index;
    const vista = VISTAS[v.index];
    world.set(v.vcam, og.VirtualCamera, { enabled: vista !== undefined });
    if (vista === undefined) return;
    // A road vista's x is across the road and its z along it; a lodge vista's x to the door's right and z out of it.
    const lodge = world.resource(Lodge);
    const l = lodge.ok ? lodge.value : null;
    const place = (p: Vector3) => {
      if (vista.barrow) {
        const b = barrowAt(world);
        return { x: b.x + p.x, y: p.y, z: b.z + p.z };
      }
      if (vista.road) return { x: v.roadX + v.alongZ * p.x + v.alongX * p.z, y: p.y, z: v.roadZ - v.alongX * p.x + v.alongZ * p.z };
      if (vista.lodge !== undefined && l !== null) {
        const floor = vista.lodge === "floor" ? l.frontY : vista.lodge === "upper" ? l.upperY : 0;
        return { x: l.frontX - l.outZ * p.x + l.outX * p.z, y: floor + p.y, z: l.frontZ + l.outX * p.x + l.outZ * p.z };
      }
      return p;
    };
    const lift = (q: Vector3) => {
      const p = place(q);
      return vista.ground || vista.lodge === "outside" ? { x: p.x, y: groundAt(world, p.x, p.z) + p.y, z: p.z } : p;
    };
    const eye = lift(vista.eye);
    const target = lift(vista.at);
    // On the downhill side a road cut can be taller than the camera.
    if (vista.road && vista.eye.x !== 0) eye.y = Math.max(eye.y, target.y + vista.eye.y);
    world.set(v.vcam, og.Transform, { position: eye, quaternion: og.transform.lookAt(eye, target) });
    og.assert.reachable(vista.name);
  },
);

export function vistaFacts(world: World) {
  const vistas = world.resource(Vistas);
  return { vista: vistas.ok ? vistas.value.shown : -1 };
}
