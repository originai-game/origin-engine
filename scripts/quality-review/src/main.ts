// No look or hidden lighting rig: geometric lighting and material witnesses,
// with a separate pinned showcase-art route. Commands select a scene and pass.
import { og, defineResource, defineSystem, bool, u32, str, math, type Geometry, type Material, type Result, type StandardMaterialDesc, type Vector3, type World } from "@origingame/engine";

const v = (x: number, y: number, z: number): Vector3 => ({ x, y, z });
const rgb = (r: number, g = r, b = r) => ({ r, g, b });
function take<T>(r: Result<T>): T { if (!r.ok) throw new Error(r.reason); return r.value; }
const Review = defineResource("QualityReview", { scene: str(16, "daylight"), feature: str(16, "all"), moving: bool(), began: u32() });

const Move = defineSystem("ReviewCamera", { writes: [Review, og.Camera] }, (_q, time, world) => {
  const r = take(world.resource(Review));
  if (!r.moving) return;
  const t = Math.max(0, (time.tick - r.began) / 60);
  const x = r.scene === "interior" ? 100 : 0;
  const a = (r.scene === "interior" ? 0.61 : 0.70) + t * (r.scene === "interior" ? -0.07 : 0.12);
  const radius = (r.scene === "interior" ? 12.2 : 17) - t * 0.25;
  const eye = v(x + math.sin(a) * radius, r.scene === "interior" ? 3.6 : 7, math.cos(a) * radius);
  Object.assign(take(world.resource(og.Camera)), { position: eye, quaternion: og.transform.lookAt(eye, v(x, 1.1, -1)) });
});

function configure(world: World): void {
  const { scene, feature } = take(world.resource(Review));
  const sun = world.find("sun");
  if (sun === null) throw new Error("missing sun");
  const night = scene === "night";
  const interior = scene === "interior";
  const x = scene === "materials" ? 300 : night ? 200 : interior ? 100 : 0;
  const eye = scene === "materials" ? v(x + 0.4, 3, 11) : interior ? v(x + 7, 3.6, 10) : v(x + 11, 7, 13);
  const target = scene === "materials" ? v(x, 1.4, 0) : v(x, 1.1, -1);
  const camera = take(world.resource(og.Camera));
  Object.assign(camera, { position: eye, quaternion: og.transform.lookAt(eye, target), fov: scene === "materials" ? 49 : 52, near: 0.1, far: 70 });
  // Night and the interior: the sky's sun set (og.DayNight at midnight), the
  // moon's light alone; by day the sun this light places.
  take(world.set(sun, og.DirectionalLight, {
    intensity: interior ? 0.05 : 1,
    castShadow: true,
    shadowDistance: 55,
    angularRadius: feature === "hard" ? 0 : 0.27,
  }));
  Object.assign(take(world.resource(og.DayNight)), { enabled: night || interior, start: 0, speed: 0 });
  Object.assign(take(world.resource(og.Sky)), { stars: night ? 0.6 : 0, moonSize: night ? 0.26 : 0 });
  Object.assign(take(world.resource(og.Fog)), {
    enabled: feature === "fog" || feature === "plain-fog",
    density: 0.008, color: rgb(0.8, 0.86, 0.95), scattering: 0.8, anisotropy: 0.35,
  });
  // The same fog lit in closed form, as the tiers without the volume draw it.
  if (feature === "plain-fog") take(world.resource(og.RenderSettings)).volumetricFog = false;
  // Each route starts a fresh process. The all route leaves PostEffects
  // and lazy GI untouched, exercising the engine's unauthored defaults.
  if (feature !== "all" && feature !== "no-bloom" && feature !== "no-ssr" && feature !== "no-gi" && feature !== "no-shadows") {
    const post = take(world.resource(og.PostEffects));
    post.ssr = feature === "ssr";
    post.ao = feature === "ao";
    Object.assign(take(world.resource(og.GlobalIllumination)), {
      enabled: feature === "ssgi" || feature === "probes",
      method: feature === "ssgi" ? "screen" : "probes",
    });
    take(world.resource(og.RenderSettings)).contactShadows = feature === "contact";
  }
  if (feature === "no-bloom") take(world.resource(og.RenderSettings)).bloom = false;
  if (feature === "no-ssr") take(world.resource(og.PostEffects)).ssr = false;
  if (feature === "no-gi") take(world.resource(og.GlobalIllumination)).enabled = false;
  if (feature === "no-shadows") {
    take(world.set(sun, og.DirectionalLight, { castShadow: false }));
    for (const name of ["warm", "cool"]) {
      const e = world.find(`${scene}-${name}`);
      if (e !== null) take(world.set(e, og.PointLight, { castShadow: false }));
    }
  }
}

function build(world: World): void {
  const box = take(og.render.boxGeometry(world, { width: 1, height: 1, depth: 1 }));
  const ball = take(og.render.sphereGeometry(world, { radius: 1, widthSegments: 64, heightSegments: 40 }));
  const mat = (d: StandardMaterialDesc) => take(og.render.standardMaterial(world, d));
  const stone = mat({ color: rgb(0.45, 0.43, 0.39), roughness: 0.65 });
  const plaster = mat({ color: rgb(0.72, 0.7, 0.65), roughness: 0.85 });
  const dark = mat({ color: rgb(0.025, 0.032, 0.04), metalness: 0.6, roughness: 0.25 });
  const red = mat({ color: rgb(0.46, 0.015, 0.008), roughness: 0.3, metalness: 0.45, clearcoat: 1, clearcoatRoughness: 0.08 });
  const chrome = mat({ color: rgb(0.8, 0.82, 0.86), metalness: 1, roughness: 0.13 });
  const put = (name: string, geometry: Geometry, material: Material, position: Vector3, scale: Vector3) => {
    const e = take(world.spawn({ name: `${name}_${position.x}_${position.y}_${position.z}`, position, scale }));
    take(world.insert(e, og.Mesh, { geometry, material, castShadow: true, receiveShadow: true }));
    return e;
  };
  const slab = (name: string, m: Material, x: number, y: number, z: number, sx: number, sy: number, sz: number) =>
    put(name, box, m, v(x, y, z), v(sx, sy, sz));
  const lamp = (x: number, z: number, warm: boolean) => {
    const light = take(world.spawn({ name: `${x < 150 ? "interior" : "night"}-${warm ? "warm" : "cool"}`, position: v(x, 3.5, z) }));
    take(world.insert(light, og.PointLight, { color: warm ? rgb(1, 0.63, 0.32) : rgb(0.5, 0.7, 1), intensity: 12, distance: 13, radius: 0.08, castShadow: true }));
    put("lamp", ball, mat({ color: rgb(0.9), emissive: warm ? rgb(5, 2.5, 0.8) : rgb(1.5, 3, 5) }), v(x, 3.8, z), v(0.12, 0.12, 0.12));
  };
  for (const offset of [0, 100, 200]) {
    slab("foundation", stone, offset, -0.18, 0, 23, 0.3, 22);
    for (let z = -4; z <= 4; z++) for (let x = -4; x <= 4; x++) {
      slab("limestone-tile", (x + z) % 3 === 0 ? plaster : stone, offset + x * 2.15, 0, z * 2.15, 2.1, 0.07, 2.1);
    }
    slab("reflective-inlay", mat({ color: rgb(0.12, 0.14, 0.16), roughness: 0.18, metalness: 0.5 }), offset, 0.048, 2, 9, 0.025, 5);
    slab("back-wall", plaster, offset, 2.5, -6, 14, 5, 0.4);
    for (const x of [-5, -2.5, 0, 2.5, 5]) {
      slab("column", plaster, offset + x, 2, -4, 0.4, 4, 0.45);
      slab("column-foot", stone, offset + x, 0.2, -4, 0.7, 0.3, 0.7);
    }
    slab("lintel", plaster, offset, 4.2, -4, 12, 0.35, 1.3);
    for (const x of [-3, 0, 3]) {
      slab("plinth", dark, offset + x, 0.45, -0.7, 1.8, 0.8, 1.8);
      put("sculpture", ball, x === 0 ? chrome : red, v(offset + x, 1.55, -0.7), v(0.68, 0.68, 0.68));
    }
    if (offset !== 0) {
      lamp(offset - 3.7, 1, true);
      lamp(offset + 3.7, -2, false);
    }
    if (offset === 100) {
      slab("ceiling", plaster, offset, 4.65, -1, 14, 0.3, 10);
      slab("left-wall", mat({ color: rgb(0.38, 0.035, 0.02), roughness: 0.9 }), offset - 7, 2.3, -1, 0.3, 4.6, 10);
      slab("right-wall", mat({ color: rgb(0.025, 0.22, 0.08), roughness: 0.9 }), offset + 7, 2.3, -1, 0.3, 4.6, 10);
      slab("bounce-witness", plaster, offset - 5.8, 0.6, -0.5, 1.2, 1.2, 1.2);
    }
  }
  slab("material-stage", stone, 300, 0, 0, 16, 0.15, 8);
  const materials: [string, StandardMaterialDesc][] = [
    ["clearcoat-paint", { color: rgb(0.4, 0.012, 0.005), metalness: 0.4, roughness: 0.3, clearcoat: 1, clearcoatRoughness: 0.06 }],
    ["transmission-glass", { color: rgb(1), transmission: 1, thickness: 0.5, ior: 1.5, roughness: 0.04, attenuationColor: rgb(0.7, 0.92, 0.87), attenuationDistance: 1.5 }],
    ["brushed-metal", { color: rgb(0.66, 0.7, 0.76), metalness: 1, roughness: 0.28, anisotropy: 0.85, anisotropyRotation: 0.3 }],
    ["skin", { color: rgb(0.62, 0.3, 0.19), roughness: 0.48, subsurface: 0.8, thickness: 0.015 }],
    ["hair", { color: rgb(0.08, 0.024, 0.009), roughness: 0.38, hair: 1, anisotropy: 0.7, thickness: 0.01 }],
    ["sheen-cloth", { color: rgb(0.025, 0.045, 0.15), roughness: 0.85, sheen: 1, sheenColor: rgb(0.3, 0.45, 0.8), sheenRoughness: 0.55, side: "double" }],
  ];
  for (let i = 0; i < materials.length; i++) {
    const [name, desc] = materials[i];
    const x = 300 + (i - 2.5) * 2.25;
    slab(`${name}-plinth`, plaster, x, 0.35, 0, 1.8, 0.55, 1.8);
    if (name === "sheen-cloth") {
      const positions: number[] = [], uvs: number[] = [], indices: number[] = [];
      for (let y = 0; y <= 32; y++) for (let u = 0; u <= 32; u++) {
        positions.push((u / 32 - 0.5) * 1.6, y / 32 * 1.7, math.sin(u / 32 * Math.PI * 6) * 0.15);
        uvs.push(u / 32, 1 - y / 32);
        if (u < 32 && y < 32) { const n = y * 33 + u; indices.push(n, n + 1, n + 33, n + 1, n + 34, n + 33); }
      }
      const cloth = take(og.render.bufferGeometry(world, { positions: new Float32Array(positions), uvs: new Float32Array(uvs), indices: new Uint32Array(indices), physics: false }));
      put(name, cloth, mat(desc), v(x, 0.65, 0), v(1, 1, 1));
    } else {
      put(name, ball, mat(desc), v(x, 1.4, 0), name === "hair" ? v(0.62, 0.85, 0.62) : v(0.72, 0.72, 0.72));
    }
    if (name === "transmission-glass") {
      slab("glass-background", plaster, x, 1.4, -1.2, 1.8, 1.7, 0.1);
      for (const dx of [-0.5, 0, 0.5]) slab("glass-stripe", red, x + dx, 1.4, -1.1, 0.2, 1.7, 0.05);
    }
  }
  // Match the renderer's unauthored 40° side light, not a hidden photo rig.
  const sun = take(world.spawn({ name: "sun", quaternion: og.transform.lookAt(v(0, 0, 0), v(-0.8, -0.84, 0.6)) }));
  take(world.insert(sun, og.DirectionalLight, {}));
}

export default og.game({
  seed: 7, tick: 60, resources: [Review], systems: [Move],
  start(world) { build(world); },
  commands: {
    scene(world, args) { take(world.resource(Review)).scene = args[0] ?? "daylight"; configure(world); },
    tier(world, args) { take(og.render.applyQuality(world, (args[0] ?? "high") as "high" | "medium" | "low")); configure(world); },
    feature(world, args) { take(world.resource(Review)).feature = args[0] ?? "all"; configure(world); },
    motion(world) { const r = take(world.resource(Review)); r.moving = true; r.began = world.tick; },
    fixed(world, args) {
      take(world.resource(og.RenderSettings)).autoExposure = false;
      take(world.resource(og.Camera)).exposure = Number(args[0] ?? 1);
    },
    fog(world) { take(world.resource(og.Fog)).enabled = true; },
    environment(world, args) { take(world.resource(og.RenderSettings)).environmentIntensity = Number(args[0] ?? 0.55); },
    floor(world, args) {
      for (const x of [0, 100, 200]) {
        const e = world.find(`reflective-inlay_${x}_0.048_2`);
        if (e === null) throw new Error("missing reflective floor");
        take(og.render.updateMaterial(world, take(world.get(e, og.Mesh)).material, { roughness: Number(args[0] ?? 0.1) }));
      }
    },
    horizon(world, args) {
      const eye = v(400, Number(args[0] ?? 4), 100);
      Object.assign(take(world.resource(og.Camera)), { position: eye, quaternion: og.transform.lookAt(eye, v(eye.x, eye.y, 101)), fov: 20 });
    },
    sun(world, args) {
      const e = world.find("sun");
      if (e === null) throw new Error("missing sun");
      if (args[0]) take(world.set(e, og.DirectionalLight, { intensity: Number(args[0]) }));
      if (args[1]) take(world.set(e, og.Transform, { quaternion: og.transform.lookAt(v(0, 0, 0), v(-0.8, -Number(args[1]), 0.6)) }));
    },
    upscaler(world, args) { take(world.resource(og.RenderSettings)).upscaler = args[0] === "fsr3" ? "fsr3" : "taau"; },
    glass(world, args) {
      const depth = Number(args[0] ?? 3);
      for (const [name, x, z] of [["glass-background", 296.625, -1.2], ...[-0.5, 0, 0.5].map(dx => ["glass-stripe", 296.625 + dx, -1.1])] as [string, number, number][]) {
        const e = world.find(`${name}_${x}_1.4_${z}`);
        if (e !== null) {
          const position = take(world.get(e, og.Transform)).position;
          take(world.set(e, og.Transform, { position: { ...position, z: z - depth + 1.2 } }));
        }
      }
    },
    sky(world) {
      const eye = v(11, 3, 13);
      Object.assign(take(world.resource(og.Camera)), { position: eye, quaternion: og.transform.lookAt(eye, v(11.55, 3.75, 13.3)), fov: 70 });
    },
    glass_camera(world) {
      const eye = v(296.625, 1.4, 4);
      Object.assign(take(world.resource(og.Camera)), { position: eye, quaternion: og.transform.lookAt(eye, v(296.625, 1.4, 0)), fov: 38 });
    },
    content(world) {
      const camera = take(world.resource(og.Camera));
      const eye = v(409, 4, 12);
      Object.assign(camera, { position: eye, quaternion: og.transform.lookAt(eye, v(400, 2, 0)), fov: 52 });
      for (const [asset, position, scale] of [["cottage", v(400, 2.1, 0), 5.3], ["boulder", v(405, 0.4, 3), 1.4], ["boulder", v(394, 0.3, -1), 2]] as const) {
        const e = take(world.spawn({ position, scale: v(scale, scale, scale) }));
        take(world.insert(e, og.Model, { asset: take(og.load.gltf(world, `base/${asset}`)) }));
      }
      const e = take(world.spawn({ name: "content-ground", position: v(400, -0.1, 0) }));
      take(world.insert(e, og.Mesh, {
        geometry: take(og.render.boxGeometry(world, { width: 32, height: 0.2, depth: 32 })),
        material: take(og.render.standardMaterial(world, { map: take(og.load.texture(world, "base/ground")), mapRepeat: { x: 6, y: 6 }, roughness: 0.95 })),
        castShadow: true, receiveShadow: true,
      }));
    },
    depth(world) {
      const eye = v(409, 4, 26);
      Object.assign(take(world.resource(og.Camera)), { position: eye, quaternion: og.transform.lookAt(eye, v(400, 2, -20)), far: 400 });
      for (const z of [-55, -130, -240]) {
        const e = take(world.spawn({ position: v(400, 2.1, z), scale: v(5.3, 5.3, 5.3) }));
        take(world.insert(e, og.Model, { asset: take(og.load.gltf(world, "base/cottage")) }));
      }
      const ground = world.find("content-ground");
      if (ground === null) throw new Error("depth requires content");
      take(world.set(ground, og.Mesh, {
        geometry: take(og.render.boxGeometry(world, { width: 240, height: 0.2, depth: 700 })),
        material: take(og.render.standardMaterial(world, { map: take(og.load.texture(world, "base/ground")), mapRepeat: { x: 45, y: 130 }, roughness: 0.95 })),
      }));
    },
    probe(world) {
      const { scene } = take(world.resource(Review));
      const x = scene === "interior" ? 100 : 200;
      const e = take(world.spawn({ position: v(x, 2, 0) }));
      take(world.insert(e, og.ReflectionProbe, { resolution: 256 }));
      take(world.insert(e, og.Volume, { size: v(14, 6, 14), fade: 2 }));
    },
  },
});
