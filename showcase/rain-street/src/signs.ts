// The street's own light: signs and lamps. A lit box or tube is drawn by its
// emission and lights the street through an og.RectLight of the same luminance.
import { math, og, type Color, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { DOOR_OFF, FRONT, KERB, ROOMS, WINDOW_OFF, type Kit } from "./street.ts";

/** cd/m², in the engine's unit of light. */
const nits = (v: number) => v / 28571;
/** cd, in the engine's unit of light. */
const candela = (v: number) => v / 28571;

interface Sign { image: string; x: number; side: -1 | 1; y: number; height: number; aspect: number; blade: boolean; nits: number; light: Color; share: number }
const SIGNS: readonly Sign[] = [
  { image: "noodle", x: -0.4, side: 1, y: 3.55, height: 0.98, aspect: 4.531, blade: false, nits: 80, light: { r: 1, g: 0.78, b: 0.48 }, share: 2.2 },
  { image: "pharmacy", x: -3, side: -1, y: 3.55, height: 0.98, aspect: 4.43, blade: false, nits: 150, light: { r: 0.16, g: 1, b: 0.36 }, share: 2 },
  { image: "pawn-name", x: -11, side: -1, y: 3.55, height: 1.05, aspect: 3.723, blade: false, nits: 90, light: { r: 1, g: 0.55, b: 0.25 }, share: 1.6 },
  { image: "pawn", x: -7.9, side: -1, y: 6.4, height: 2.3, aspect: 0.799, blade: true, nits: 700, light: { r: 1, g: 0.07, b: 0.04 }, share: 1 },
  { image: "hotel", x: -17, side: -1, y: 7.2, height: 3.4, aspect: 0.489, blade: true, nits: 700, light: { r: 1, g: 0.2, b: 0.62 }, share: 1 },
  { image: "hotel", x: 35, side: 1, y: 7.6, height: 3, aspect: 0.489, blade: true, nits: 420, light: { r: 0.35, g: 0.6, b: 1 }, share: 1 },
  { image: "billiard", x: -36, side: 1, y: 6.4, height: 2.7, aspect: 0.486, blade: true, nits: 420, light: { r: 1, g: 0.6, b: 0.2 }, share: 1 },
  { image: "billiard", x: 6.4, side: -1, y: 6.2, height: 2.7, aspect: 0.486, blade: true, nits: 420, light: { r: 1, g: 0.8, b: 0.3 }, share: 1 },
];

export function lightStreet(world: World, k: Kit): void {
  const plane = must(og.render.planeGeometry(world, { width: 1, height: 1 }));
  const spawnLight = (name: string, position: { x: number; y: number; z: number }, heading: number) => must(world.spawn({ name, position, quaternion: og.transform.fromHeading(heading) }));
  for (const s of SIGNS) {
    const w = s.height * s.aspect;
    const face = must(og.render.standardMaterial(world, { color: { r: 0.03, g: 0.03, b: 0.03 }, roughness: 0.25, emissive: { r: 1, g: 1, b: 1 }, emissiveMap: must(og.load.texture(world, `base/textures/sign-${s.image}`)), emissiveIntensity: nits(s.nits) }));
    // A name board lies over its shop; a blade stands out from the wall and is read along the street.
    const z = s.blade ? s.side * (FRONT - 0.35 - w / 2) : s.side * (FRONT - 0.16);
    const out = s.side < 0 ? 0 : Math.PI;
    const thick = 0.2;
    k.box(`sign/${s.image}${s.x}/box`, { x: s.x, y: s.y, z }, s.blade ? { x: thick, y: s.height + 0.08, z: w + 0.08 } : { x: w + 0.08, y: s.height + 0.08, z: thick }, k.black, 0);
    if (s.blade) for (const dy of [-0.35, 0.35]) k.box(`sign/${s.image}${s.x}/arm${dy}`, { x: s.x, y: s.y + dy * s.height, z: s.side * (FRONT - 0.18) }, { x: 0.05, y: 0.05, z: 0.4 }, k.black, 0);
    const headings = s.blade ? [Math.PI / 2, -Math.PI / 2] : [out];
    for (const [i, h] of headings.entries()) {
      const dir = { x: math.sin(h), z: math.cos(h) };
      const e = must(world.spawn({ name: `sign/${s.image}${s.x}/face${i}`, position: { x: s.x + dir.x * (thick / 2 + 0.012), y: s.y, z: z + dir.z * (thick / 2 + 0.012) }, quaternion: og.transform.fromHeading(h), scale: { x: w, y: s.height, z: 1 } }));
      must(world.insert(e, og.Mesh, { geometry: plane, material: face }));
      // A rect light shines down its own -z.
      const l = spawnLight(`sign/${s.image}${s.x}/light${i}`, { x: s.x + dir.x * (thick / 2 + 0.05), y: s.y, z: z + dir.z * (thick / 2 + 0.05) }, h + Math.PI);
      must(world.insert(l, og.RectLight, { color: s.light, intensity: nits(s.nits * s.share), width: w, height: s.height }));
    }
  }

  // A bulkhead lamp by each shop's door.
  const bulkhead = k.glow({ r: 1, g: 0.8, b: 0.52 }, nits(3000));
  for (const [i, r] of Object.values(ROOMS).entries()) {
    const side = r.side, x = r.x - side * DOOR_OFF;
    const at = { x, y: 2.86, z: side * (FRONT - 0.12) };
    k.box(`bulkhead${i}/cage`, { ...at, y: 2.95, z: side * (FRONT - 0.09) }, { x: 0.3, y: 0.05, z: 0.18 }, k.black, 0);
    k.box(`bulkhead${i}/glass`, at, { x: 0.22, y: 0.11, z: 0.11 }, bulkhead, 0);
    const l = must(world.spawn({ name: `bulkhead${i}/light`, position: { ...at, y: 2.8, z: side * (FRONT - 0.3) } }));
    must(world.insert(l, og.PointLight, { color: { r: 1, g: 0.74, b: 0.44 }, intensity: candela(110), distance: 9, radius: 0.06 }));
  }

  // A lit shop throws its light out over the street through its window: the only light on whoever stands between two lamps.
  for (const [name, luminance, color] of [["noodle", 260, { r: 1, g: 0.8, b: 0.55 }], ["pharmacy", 320, { r: 0.8, g: 1, b: 0.9 }], ["pawn", 220, { r: 1, g: 0.7, b: 0.42 }]] as const) {
    const r = ROOMS[name], out = r.side < 0 ? 0 : Math.PI;
    must(world.insert(spawnLight(`${name}/window-light`, { x: r.x + r.side * WINDOW_OFF, y: KERB + 1.62, z: r.side * (FRONT - 0.05) }, out + Math.PI), og.RectLight, { color, intensity: nits(luminance), width: 4.2, height: 2.15 }));
  }

  // The closed fronts keep a light over their shutters, a few of them a cold tube.
  for (const [i, [x, side, cold]] of ([[6, -1, true], [9.6, 1, false], [-8.5, 1, true], [20, -1, false], [-20.5, -1, false], [-19.5, 1, true], [20.5, 1, true]] as const).entries()) {
    const color = cold ? { r: 0.72, g: 0.9, b: 1 } : { r: 1, g: 0.72, b: 0.42 }, z = side * (FRONT - 0.2);
    k.box(`front${i}/cover`, { x, y: 3.12, z }, { x: cold ? 1.3 : 0.34, y: 0.05, z: 0.26 }, k.black, 0);
    k.box(`front${i}/glass`, { x, y: 3.06, z }, { x: cold ? 1.2 : 0.2, y: 0.05, z: 0.06 }, k.glow(color, nits(2600)), 0);
    const l = must(world.spawn({ name: `front${i}/light`, position: { x, y: 2.95, z: side * (FRONT - 0.9) } }));
    must(world.insert(l, og.PointLight, { color, intensity: candela(cold ? 260 : 130), distance: 14, radius: 0.08 }));
  }

  // Sodium lamps on posts, in turn on either pavement.
  const lampGlow = k.glow({ r: 1, g: 0.62, b: 0.26 }, nits(9000));
  for (const [i, [x, side]] of ([[-19, 1], [-9.4, -1], [6.2, 1], [15, -1], [-31, -1], [-43, 1], [-55, -1], [28, 1], [41, -1], [54, 1]] as const).entries()) {
    const z = side * 3.5;
    k.box(`lamp${i}/post`, { x, y: 2.9, z }, { x: 0.11, y: 5.8, z: 0.11 }, k.black);
    k.box(`lamp${i}/arm`, { x, y: 5.75, z: z - side * 0.6 }, { x: 0.07, y: 0.07, z: 1.3 }, k.black, 0, undefined, false);
    k.box(`lamp${i}/head`, { x, y: 5.7, z: z - side * 1.3 }, { x: 0.24, y: 0.12, z: 0.62 }, k.black, 0, undefined, false);
    k.box(`lamp${i}/glass`, { x, y: 5.62, z: z - side * 1.3 }, { x: 0.18, y: 0.05, z: 0.5 }, lampGlow, 0, undefined, false);
    const at = { x, y: 5.55, z: z - side * 1.3 };
    const l = must(world.spawn({ name: `lamp${i}/light`, position: at, quaternion: og.transform.lookAt(at, { x: x + 0.01, y: 0, z: z - side * 1.6 }) }));
    must(world.insert(l, og.SpotLight, { color: { r: 1, g: 0.6, b: 0.27 }, intensity: candela(3400), distance: 19, angle: 1.2, penumbra: 0.7, radius: 0.12, castShadow: Math.abs(x) < 20 }));
  }

  // Between two posts that stand far apart, a lamp hangs from a wire over the middle of the street.
  const hung = { x: 0.6, y: 5.3, z: 0 };
  k.box("hung/wire", { ...hung, y: 5.72 }, { x: 0.025, y: 0.025, z: FRONT * 2 }, k.black, 0, undefined, false);
  k.box("hung/stem", { ...hung, y: 5.56 }, { x: 0.03, y: 0.32, z: 0.03 }, k.black, 0, undefined, false);
  k.box("hung/shade", { ...hung, y: 5.38 }, { x: 0.46, y: 0.07, z: 0.46 }, k.black, 0, undefined, false);
  k.box("hung/glass", { ...hung, y: 5.32 }, { x: 0.24, y: 0.06, z: 0.24 }, lampGlow, 0, undefined, false);
  const l = must(world.spawn({ name: "hung/light", position: { ...hung, y: 5.26 }, quaternion: og.transform.lookAt(hung, { x: hung.x + 0.01, y: 0, z: 0 }) }));
  must(world.insert(l, og.SpotLight, { color: { r: 1, g: 0.66, b: 0.34 }, intensity: candela(2200), distance: 15, angle: 1.25, penumbra: 0.7, radius: 0.12, castShadow: true }));
}
