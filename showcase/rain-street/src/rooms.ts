// The three open shops, furnished. A room is written in its own frame: `across`
// runs along the street (+x), `back` goes from the shop front (0) to the rear
// wall. Every light a room has is one that hangs in it.
import { og, type Color, type Entity, type Material, type Vector3, type World } from "@origingame/engine";
import { must } from "./must.ts";
import { FRONT, KERB, LAYER_LOW, ROOMS, painted, type Kit, type Shop } from "./street.ts";

const c = (r: number, g: number, b: number): Color => ({ r, g, b });
const nits = (v: number) => v / 28571;

interface Room { at(across: number, y: number, back: number): Vector3; size(w: number, h: number, d: number): Vector3; /** Faces the street door. */ out: number; name: Shop }
function room(name: Shop): Room {
  const r = ROOMS[name];
  return {
    name,
    at: (across, y, back) => ({ x: r.x + across, y: KERB + 0.02 + y, z: r.side * (FRONT + 0.25 + back) }),
    size: (w, h, d) => ({ x: w, y: h, z: d }),
    out: r.side < 0 ? 0 : Math.PI,
  };
}

export function furnish(world: World, k: Kit): void {
  const quad = must(og.render.planeGeometry(world, { width: 1, height: 1 }));
  const model = (name: string, as: string, position: Vector3, heading: number, solid?: { w: number; h: number; d: number }): Entity => {
    const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${name}`)), { name: as, position, quaternion: og.transform.fromHeading(heading) }));
    if (solid) must(world.insert(e, og.Collider, { shape: "box", size: { x: solid.w, y: solid.h, z: solid.d }, offset: { x: 0, y: solid.h / 2, z: 0 }, layers: LAYER_LOW }));
    return e;
  };
  /** A picture on a wall, `w` by `h`. */
  const panel = (name: string, position: Vector3, heading: number, w: number, h: number, material: Material) => {
    const e = must(world.spawn({ name, position, quaternion: og.transform.fromHeading(heading), scale: { x: w, y: h, z: 1 } }));
    must(world.insert(e, og.Mesh, { geometry: quad, material }));
  };
  const picture = (texture: string, more: object = {}) => must(og.render.standardMaterial(world, { map: must(og.load.texture(world, `base/textures/${texture}`)), roughness: 0.6, weathering: 0, ...more }));
  /** A fluorescent batten under the ceiling, along x. */
  const tube = (r: Room, i: number, across: number, back: number, color: Color, length = 1.2, luminance = 2600, shadow = false) => {
    k.box(`${r.name}/batten${i}`, r.at(across, 3.2, back), r.size(length + 0.1, 0.07, 0.16), k.steel, 0);
    k.box(`${r.name}/tube${i}`, r.at(across, 3.14, back), r.size(length, 0.045, 0.1), k.glow(color, nits(luminance)), 0);
    const at = r.at(across, 3.1, back);
    const l = must(world.spawn({ name: `${r.name}/tube-light${i}`, position: at, quaternion: og.transform.lookAt(at, { x: at.x, y: 0, z: at.z + 0.001 }) }));
    must(world.insert(l, og.RectLight, { color, intensity: nits(luminance), width: length, height: 0.14, castShadow: shadow }));
  };
  /** An enamel shade on a cord with a warm bulb in it. */
  const pendant = (r: Room, i: number, across: number, y: number, back: number, cd: number, shadow = false) => {
    k.box(`${r.name}/cord${i}`, r.at(across, (y + 3.3) / 2 + 0.1, back), r.size(0.012, 3.3 - y - 0.1, 0.012), k.black, 0);
    const shade = must(world.spawn({ name: `${r.name}/shade${i}`, position: r.at(across, y + 0.12, back) }));
    must(world.insert(shade, og.Mesh, { geometry: must(og.render.cylinderGeometry(world, { radiusTop: 0.05, radiusBottom: 0.19, height: 0.15, radialSegments: 28, openEnded: true })), material: must(og.render.standardMaterial(world, { color: c(0.02, 0.09, 0.06), roughness: 0.3, side: "double", weathering: 0 })), castShadow: true }));
    const bulb = must(world.spawn({ name: `${r.name}/bulb${i}`, position: r.at(across, y + 0.05, back) }));
    must(world.insert(bulb, og.Mesh, { geometry: must(og.render.sphereGeometry(world, { radius: 0.035 })), material: k.glow(c(1, 0.78, 0.52), nits(30000)) }));
    must(world.insert(bulb, og.PointLight, { color: c(1, 0.76, 0.5), intensity: cd / 28571, distance: 7, radius: 0.04, castShadow: shadow }));
  };
  const stool = (r: Room, i: number, across: number, back: number) => {
    const e = must(world.spawn({ name: `${r.name}/stool${i}`, position: r.at(across, 0.225, back) }));
    must(world.insert(e, og.Mesh, { geometry: must(og.render.cylinderGeometry(world, { radiusTop: 0.15, radiusBottom: 0.19, height: 0.45, radialSegments: 24 })), material: must(og.render.standardMaterial(world, { color: c(0.45, 0.03, 0.025), roughness: 0.35, weathering: 0 })), castShadow: true }));
    must(world.insert(e, og.Collider, { shape: "cylinder", radius: 0.18, height: 0.45, layers: LAYER_LOW }));
  };
  const table = (r: Room, i: number, across: number, back: number, w = 1.1, d = 0.7) => {
    k.box(`${r.name}/table${i}`, r.at(across, 0.75, back), r.size(w, 0.04, d), k.wood, LAYER_LOW);
    for (const [a, b] of [[-1, -1], [1, -1], [-1, 1], [1, 1]] as const) k.box(`${r.name}/table${i}/leg${a}${b}`, r.at(across + a * (w / 2 - 0.06), 0.365, back + b * (d / 2 - 0.06)), r.size(0.045, 0.73, 0.045), k.black, 0);
  };
  const ceramic = must(og.render.standardMaterial(world, { color: c(0.75, 0.76, 0.74), roughness: 0.18, clearcoat: 0.6, weathering: 0 }));
  const bowl = (r: Room, i: string, across: number, y: number, back: number) => {
    const e = must(world.spawn({ name: `${r.name}/bowl${i}`, position: r.at(across, y + 0.04, back) }));
    must(world.insert(e, og.Mesh, { geometry: must(og.render.cylinderGeometry(world, { radiusTop: 0.1, radiusBottom: 0.05, height: 0.08, radialSegments: 28 })), material: ceramic, castShadow: true }));
  };

  // 梅記麵家: a counter across the back third with the stove behind it, tables by the window.
  const n = room("noodle");
  k.box("noodle/counter", n.at(-0.7, 0.5, 4.3), n.size(5, 1, 0.55), painted(world, "walltile", 0.9, { weathering: 0, color: c(0.45, 0.62, 0.55) }), LAYER_LOW);
  k.box("noodle/counter-top", n.at(-0.7, 1.02, 4.25), n.size(5.1, 0.045, 0.75), k.wood, 0);
  model("stove", "noodle/stove", n.at(-1.6, 0, 6.4), n.out, { w: 1.2, h: 0.95, d: 0.7 });
  model("register", "noodle/register", n.at(1.2, 1.04, 4.25), n.out);
  k.box("noodle/shelf", n.at(-1.4, 1.95, 6.95), n.size(3.2, 0.04, 0.3), k.wood, 0);
  for (let i = 0; i < 9; i++) bowl(n, `s${i}`, -2.7 + i * 0.31, 1.97, 6.93);
  for (const [i, [a, b]] of ([[0.1, 1.3], [2.4, 1.3], [2.6, 3.1]] as const).entries()) {
    table(n, i, a, b);
    stool(n, i * 2, a - 0.28, b + 0.62);
    stool(n, i * 2 + 1, a + 0.3, b - 0.6);
    bowl(n, `t${i}`, a - 0.2, 0.77, b + 0.12);
  }
  pendant(n, 0, 2.4, 2.15, 1.3, 75);
  pendant(n, 1, 0.1, 2.15, 1.3, 75, true);
  pendant(n, 2, -1.7, 2.2, 4.3, 70, true);
  pendant(n, 3, 0.7, 2.2, 4.3, 70);
  // The kitchen's tube is cold, so whoever stands at the counter parts from the wall behind.
  tube(n, 0, -1.4, 6.2, c(0.74, 0.92, 1), 1.2, 3200);
  const steam = must(world.spawn({ name: "noodle/steam", position: n.at(-1.6, 1.5, 6.2) }));
  must(world.insert(steam, og.Volume, { size: { x: 1.6, y: 1.4, z: 1 }, fade: 0.6 }));
  must(world.insert(steam, og.FogVolume, { density: 0.05, color: c(1, 1, 1) }));

  // 柏年藥房: the drawers fill the back wall; a glass-topped counter with the scale stands before them.
  const p = room("pharmacy");
  const drawers = painted(world, "drawers", 1, { weathering: 0, mapRepeat: { x: 1, y: 1 }, normalMapRepeat: { x: 1, y: 1 }, metalnessMapRepeat: { x: 1, y: 1 }, aoMapRepeat: { x: 1, y: 1 } });
  k.box("pharmacy/cabinet", p.at(0, 1.3, 6.85), p.size(7, 2.6, 0.45), k.darkWood);
  for (const i of [-1, 1]) panel(`pharmacy/drawers${i}`, p.at(i * 1.72, 1.32, 6.615), p.out, 3.36, 2.44, drawers);
  k.box("pharmacy/counter", p.at(-0.6, 0.5, 4.6), p.size(5, 1, 0.6), k.darkWood, LAYER_LOW);
  k.box("pharmacy/counter-top", p.at(-0.6, 1.02, 4.6), p.size(5.1, 0.04, 0.72), k.wood, 0);
  model("scale", "pharmacy/scale", p.at(0.6, 1.04, 4.6), p.out);
  k.box("pharmacy/pledge", p.at(-1.9, 1.045, 4.55), p.size(0.16, 0.006, 0.22), must(og.render.standardMaterial(world, { color: c(0.62, 0.5, 0.32), roughness: 0.9, weathering: 0 })), 0);
  model("stand", "pharmacy/stand", p.at(2.9, 0, 0.5), p.out);
  k.box("pharmacy/bench", p.at(-3.1, 0.42, 2.4), p.size(0.42, 0.06, 1.8), k.wood, LAYER_LOW);
  k.box("pharmacy/bench-foot", p.at(-3.1, 0.2, 2.4), p.size(0.3, 0.4, 1.5), k.darkWood);
  tube(p, 0, -1.6, 2.6, c(0.82, 1, 0.9), 1.2, 2800);
  tube(p, 1, 1.6, 2.6, c(0.82, 1, 0.9), 1.2, 2800, true);
  tube(p, 2, 0, 5.4, c(0.86, 1, 0.92), 1.2, 2800);

  // 永昌當舖: a high counter behind bars, the shelves of pledges, a safe standing open.
  const w = room("pawn");
  k.box("pawn/counter", w.at(-0.9, 0.7, 3.9), w.size(5, 1.4, 0.5), k.darkWood, LAYER_LOW);
  k.box("pawn/counter-top", w.at(-0.9, 1.42, 3.9), w.size(5.1, 0.05, 0.62), k.darkWood, 0);
  for (let i = 0; i < 24; i++) k.box(`pawn/bar${i}`, w.at(-3.3 + i * 0.209, 2.05, 3.85), w.size(0.018, 1.25, 0.018), k.steel, 0);
  k.box("pawn/rail", w.at(-0.9, 2.7, 3.85), w.size(5, 0.06, 0.06), k.darkWood, 0);
  panel("pawn/shelves", w.at(-1.4, 1.45, 7.05), w.out, 4.3, 2.72, picture("shelf"));
  panel("pawn/shelves-side", w.at(3.72, 1.45, 2.2), -Math.PI / 2, 3.4, 2.1, picture("shelf"));
  model("safe", "pawn/safe", w.at(2.4, 0, 6.5), w.out, { w: 0.85, h: 1.15, d: 0.8 });
  model("clock", "pawn/clock", w.at(1.4, 1.95, 7.0), w.out);
  model("stand", "pawn/stand", w.at(3.1, 0, 0.55), w.out);
  // The black umbrella the caller left, furled, standing in it.
  k.box("pawn/umbrella", w.at(3.12, 0.56, 0.55), w.size(0.055, 0.86, 0.055), k.black, 0, { x: 0.05, y: 0, z: 0.07, w: 0.996 });
  pendant(w, 0, -1.2, 2.3, 2.2, 55, true);
  pendant(w, 1, 1.9, 2.2, 5.6, 50, true);
  pendant(w, 2, -1.6, 2.3, 5.8, 45);

  // Each room reflects and gathers its own light, so its look holds from the street and from within.
  for (const name of ["noodle", "pharmacy", "pawn"] as const) {
    const r = ROOMS[name], centre = { x: r.x, y: KERB + r.height / 2, z: r.z };
    const box = { x: r.width, y: r.height, z: r.depth };
    const probe = must(world.spawn({ name: `${name}/probe`, position: { ...centre, y: 1.7 } }));
    must(world.insert(probe, og.Volume, { size: box, fade: 0.3 }));
    must(world.insert(probe, og.ReflectionProbe, { resolution: 256 }));
    const region = must(world.spawn({ name: `${name}/irradiance`, position: centre }));
    must(world.insert(region, og.Volume, { size: box }));
    must(world.insert(region, og.IrradianceRegion, { spacing: 0.9, update: "live" }));
  }

  // Outside: what the shops keep on the pavement.
  const south = (x: number, z: number, y = KERB) => ({ x, y, z });
  model("motorbike", "motorbike", south(2.9, 4.0), -1.25, { w: 0.6, h: 1, d: 1.7 });
  model("crates", "crates", south(-5.2, 4.6), 0.2, { w: 0.9, h: 1, d: 0.7 });
  model("crates", "crates-n", south(3.4, -4.6), 2.9, { w: 0.9, h: 1, d: 0.7 });
  for (const [i, [x, y, side]] of ([[-13.2, 4.9, -1], [-1.2, 5.0, -1], [-2.9, 5.1, 1], [8, 5, 1], [2.6, 8, 1], [-5.2, 8.1, -1]] as const).entries()) model("ac", `ac${i}`, south(x, side * (FRONT - 0.3), y), side < 0 ? 0 : Math.PI);
}
