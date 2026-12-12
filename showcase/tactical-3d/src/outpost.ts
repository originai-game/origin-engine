// Aegis Outpost: Arctic tactical 3D command & volumetric operations showcase.
// Covers an 8-unit Crowd squad (six on og.AnimationGraph, two on og.CrowdAnimation), PanCamera <-> FirstPersonCamera
// blending via VirtualCamera/CameraBrain, Aurora, FogVolume, LensFlare,
// RectLight, Mirror, IrradianceRegion, River, Fluid3D + ForceField,
// Lines + Points overlays, WorldOrigin / WorldBounds / PersistentId,
// procedural bunker/conifers, and ambient outpost audio.
import {
  defineEvent,
  defineResource,
  defineSystem,
  ClipAsset,
  f32,
  og,
  str,
  u32,
  type Entity,
  type World,
} from "@origingame/engine";

export const SQUAD_COUNT = 8;
/** The first squad member drawn by og.CrowdAnimation; those before it play the commando's og.AnimationGraph. */
const CROWD_FROM = 6;
/** Navigation cap and Run_02's authored planted-foot speed, in m/s (see content/anim/commando). */
const RUN_PACE = 3.7;
const RUN_STRIDE_SPEED = 4.66;

function perimeter(i: number, radius = 1) {
  const angle = i * Math.PI / 4;
  return { x: Math.cos(angle) * 5.2 * radius, y: 0.07, z: 2.2 + Math.sin(angle) * 3.8 * radius };
}

export const OutpostState = defineResource("OutpostState", {
  cameraMode: str(16, "pan"),
  formation: str(16, "perimeter"),
  rallyCount: u32(0),
  // One-based callsign, or zero when no point unit has been assigned.
  pointUnit: u32(0),
  order: str(16, ""),
  orderTicks: u32(0),
  vortexOn: u32(1),
  squadMoved: f32(0),
  fluidCount: u32(0),
  originShifts: u32(0),
  // The crowd members' clips (og.load.animation's assets): standing and running.
  stanceClip: ClipAsset(),
  runClip: ClipAsset(),
});

export const OutpostAction = defineEvent("OutpostAction", {
  action: str(16),
  value: str(24),
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

function named(world: World, name: string): Entity {
  const e = world.find(name);
  if (e === null) throw new Error(`missing entity: ${name}`);
  return e;
}

export function startOutpost(world: World): void {
  // Large-world bounds contract (WorldOrigin is read by OutpostDirector).
  Object.assign(must(world.resource(og.WorldBounds)), {
    min: { x: -120, y: -15, z: -120 },
    max: { x: 120, y: 80, z: 120 },
    off: false,
  });

  // Optical lens flare from the outpost floodlight & radar beacon.
  Object.assign(must(world.resource(og.LensFlare)), {
    enabled: true,
    intensity: 0.16,
    ghosts: 3,
    ghostSpacing: 0.3,
    ghostThreshold: 3.5,
    haloRadius: 0.3,
    haloThickness: 0.08,
    haloThreshold: 3.5,
    chromaticAberration: 0.004,
    starburst: true,
    sun: 0.4,
    lights: 0.35,
  });

  // The look holds the clock at midnight (og.DayNight) and draws the aurora; this is the sun and
  // moon's light on the land, for its shadows' reach.
  const sun = must(world.spawn({ name: "arctic-sun" }));
  must(world.insert(sun, og.DirectionalLight, {
    color: { r: 0.7, g: 0.82, b: 1.0 },
    intensity: 1.0,
    castShadow: true,
    shadowDistance: 55,
  }));
  // Night magnitudes: one unit of light is 28 571 cd/m² (og.DirectionalLight.intensity 1 is the
  // sun), a full moon lights the snow to about 2e-6, so every local light, emissive and line
  // colour here is 1e-5 to 1e-2 and auto exposure does the rest.
  // Two mast floodlights on the pad's near corners, crossed over the squad: the key light of both views.
  for (const [i, x] of [-11, 11].entries()) {
    const at = { x, y: 8.5, z: 11.5 };
    const flood = must(world.spawn({ name: `plaza-flood-${i}`, position: at, quaternion: og.transform.lookAt(at, { x: -x * 0.25, y: 0.8, z: 2.5 }) }));
    must(world.insert(flood, og.SpotLight, { color: i ? { r: 0.21, g: 0.52, b: 1 } : { r: 0.68, g: 0.9, b: 1 }, intensity: i ? 0.016 : 0.042, distance: 34, angle: 0.53, penumbra: 0.6, castShadow: i === 0 }));
  }

  const fill = must(world.spawn({ position: { x: 0, y: 5, z: 2.5 } }));
  must(world.insert(fill, og.PointLight, { color: { r: 0.52, g: 0.77, b: 1 }, intensity: 0.007, distance: 12 }));

  // A broad light from the river side catches the armour below the overhead floods.
  const rimAt = { x: 0, y: 3, z: 9 };
  const rim = must(world.spawn({ position: rimAt, quaternion: og.transform.lookAt(rimAt, { x: 0, y: 1, z: 0 }) }));
  must(world.insert(rim, og.RectLight, { width: 12, height: 1, color: { r: 0.48, g: 0.88, b: 1 }, intensity: 0.001 }));

  // Snow-covered Arctic basin terrain slab + reinforced concrete landing pad.
  const snowMat = must(og.render.standardMaterial(world, { color: { r: 0.72, g: 0.79, b: 0.88 }, roughness: 0.86 }));
  const ground = must(world.spawn({ name: "arctic-ground", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(ground, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 160, height: 0.5, depth: 160 })),
    material: snowMat,
    receiveShadow: true,
    castShadow: false,
  }));
  must(world.insert(ground, og.Collider, { shape: "box", size: { x: 160, y: 0.5, z: 160 } }));

  const padMat = must(og.render.standardMaterial(world, { color: { r: 0.22, g: 0.26, b: 0.31 }, roughness: 0.44, metalness: 0.32 }));
  const pad = must(world.spawn({ name: "landing-pad", position: { x: 0, y: 0.03, z: 2.0 } }));
  must(world.insert(pad, og.Mesh, {
    geometry: must(og.render.boxGeometry(world, { width: 18, height: 0.08, depth: 14 })),
    material: padMat,
    receiveShadow: true,
    castShadow: false,
  }));

  // Distant snowy mountain ridge surrounding the outpost valley.
  const ridgeMat = must(og.render.standardMaterial(world, { color: { r: 0.52, g: 0.62, b: 0.74 }, roughness: 0.92 }));
  const peaks: ReadonlyArray<readonly [number, number, number, number, number]> = [
    [-38, -46, 22, 16, 18],
    [-8, -54, 28, 22, 20],
    [28, -48, 26, 18, 19],
    [-52, -16, 20, 14, 24],
    [52, -14, 22, 15, 24],
  ];
  for (let i = 0; i < peaks.length; i++) {
    const [x, z, sx, sy, sz] = peaks[i]!;
    const p = must(world.spawn({ name: `peak-${i}`, position: { x, y: sy * 0.3, z }, scale: { x: sx, y: sy, z: sz } }));
    must(world.insert(p, og.Mesh, {
      geometry: must(og.render.coneGeometry(world, { radius: 1, height: 1.6, radialSegments: 7 })),
      material: ridgeMat,
      castShadow: false,
      receiveShadow: false,
    }));
  }

  // Procedural fortified command bunker with PersistentId + warm RectLight bay floodlight + IrradianceRegion.
  const bunkerModel = must(og.load.gltf(world, "base/models/bunker"));
  const bunker = must(world.instantiate(bunkerModel, { name: "command-bunker", position: { x: 0, y: 0, z: -8.5 } }));
  must(world.insert(bunker, og.PersistentId, { hi: 0xae91, lo: 1001 }));
  must(world.insert(bunker, og.Collider, { shape: "box", size: { x: 10.2, y: 3.6, z: 7.6 } }));

  const bayLight = must(world.spawn({
    name: "bunker-rect-light",
    position: { x: 0, y: 3.2, z: -4.2 },
    quaternion: og.transform.lookAt({ x: 0, y: 3.2, z: -4.2 }, { x: 0, y: 0, z: 3.0 }),
  }));
  must(world.insert(bayLight, og.RectLight, {
    color: { r: 1.0, g: 0.41, b: 0.1 },
    intensity: 0.004,
    width: 5.5,
    height: 1.2,
  }));

  const beaconLight = must(world.spawn({ name: "beacon-light", position: { x: 3.2, y: 9.4, z: -10.1 } }));
  must(world.insert(beaconLight, og.PointLight, { color: { r: 0.25, g: 0.85, b: 1.0 }, intensity: 0.006, distance: 26 }));

  for (const x of [-9, 9]) {
    const lamp = must(world.spawn({ position: { x, y: 1.8, z: -2.8 } }));
    must(world.insert(lamp, og.PointLight, { color: x < 0 ? { r: 1, g: 0.28, b: 0.05 } : { r: 0.04, g: 0.9, b: 1 }, intensity: 0.003, distance: 12 }));
  }

  // IrradianceRegion for GI light probes over the outpost plaza.
  const giRegion = must(world.spawn({ name: "outpost-gi", position: { x: 0, y: 2.5, z: -1.0 }, scale: { x: 24, y: 8, z: 24 } }));
  must(world.insert(giRegion, og.Volume, {}));
  must(world.insert(giRegion, og.IrradianceRegion, { spacing: 4.0, update: "live", intensity: 1.15 }));

  // Planar surveillance Mirror panel mounted beside the bunker bay.
  const mirrorRt = must(og.render.renderTarget(world, { width: 512, height: 512 }));
  const mirrorMat = must(og.render.standardMaterial(world, {
    color: { r: 0.92, g: 0.96, b: 1.0 },
    emissive: { r: 0.06, g: 0.42, b: 0.55 },
    emissiveIntensity: 0.000018,
    map: mirrorRt.texture,
    roughness: 0.06,
    metalness: 0.88,
  }));
  const display = { x: -6.8, y: 2.1, z: -4.4 };
  const mirror = must(world.spawn({
    name: "optic-mirror",
    position: display,
  }));
  must(world.insert(mirror, og.Mesh, {
    geometry: must(og.render.planeGeometry(world, { width: 3.2, height: 2.4 })),
    material: mirrorMat,
    castShadow: false,
  }));
  must(world.insert(mirror, og.Mirror, {
    target: mirrorRt.target,
    width: 512,
    height: 512,
    everyTicks: 2,
    active: true,
  }));

  // Snow-dusted Arctic conifers framing the tactical perimeter.
  const pine = must(og.load.gltf(world, "base/models/arctic-pine"));
  const pines: ReadonlyArray<readonly [number, number, number]> = [
    [-14, -12, 1.15],
    [-17, -4, 1.0],
    [-15, 6, 1.2],
    [14, -11, 1.1],
    [17, -2, 1.25],
    [15, 7, 1.05],
    [-9, -18, 1.3],
    [9, -17, 1.2],
    [-10, -8, 0.8], [-12, -15, 1.7], [-13, 1, 0.65], [-17, 3, 1.35],
    [11, -8, 0.85], [15, -17, 1.7], [12, 2, 0.75], [19, 5, 1.5],
  ];
  for (let i = 0; i < pines.length; i++) {
    const [x, z, s] = pines[i]!;
    must(world.instantiate(pine, { name: `pine-${i}`, position: { x, y: 0, z }, scale: { x: s, y: s, z: s } }));
  }

  // Winding arctic meltwater River along a spline path + volumetric FogVolume mist.
  const riverPath = must(og.path.create(world, {
    points: [
      { x: -28, y: 0.06, z: 12 },
      { x: -12, y: 0.06, z: 10.5 },
      { x: 4, y: 0.06, z: 11.8 },
      { x: 24, y: 0.06, z: 10.2 },
    ],
  }));
  const river = must(world.spawn({ name: "arctic-river" }));
  must(world.insert(river, og.River, { path: riverPath, width: 4.5, speed: 1.4, mist: 0.65 }));

  // A low mist lying on the river: the cameras stand clear of it and look over it.
  const fogVol = must(world.spawn({ name: "river-fog", position: { x: 0, y: 0.7, z: 11.2 }, scale: { x: 34, y: 1.4, z: 5.0 } }));
  must(world.insert(fogVol, og.Volume, { fade: 1.0 }));
  must(world.insert(fogVol, og.FogVolume, { color: { r: 0.45, g: 0.68, b: 0.88 }, density: 0.12, scattering: 0.7 }));

  // Glowing 3D plasma coolant Fluid3D containment tank + ForceField vortex on the east flank.
  const tank = must(world.spawn({ name: "coolant-fluid", position: { x: 6.4, y: 1.4, z: -2.6 } }));
  must(world.insert(tank, og.Fluid3D, {
    count: 140,
    size: { x: 2.2, y: 1.6, z: 2.2 },
    bounds: { x: 2.8, y: 2.8, z: 2.8 },
    radius: 0.14,
    viscosity: 0.08,
    stiffness: 0.45,
    color: { r: 0.12, g: 0.88, b: 1.0 },
    opacity: 0.86,
    reflectivity: 0.5,
    drawScale: 1.35,
    visible: true,
    seed: 17,
  }));

  const field = must(world.spawn({ name: "coolant-vortex", position: { x: 6.4, y: 1.4, z: -2.6 }, scale: { x: 2.8, y: 2.8, z: 2.8 } }));
  must(world.insert(field, og.Volume, {}));
  must(world.insert(field, og.ForceField, {
    kind: "vortex",
    direction: { x: 0, y: 1, z: 0 },
    strength: 9.5,
    enabled: true,
  }));

  // Tactical perimeter laser grid (Lines) + radar contact cloud on the west display (Points).
  const gridGeo = must(og.render.bufferGeometry(world, {
    positions: new Float32Array([
      -9, 0.25, -4, 9, 0.25, -4,
      9, 0.25, -4, 9, 0.25, 8.5,
      9, 0.25, 8.5, -9, 0.25, 8.5,
      -9, 0.25, 8.5, -9, 0.25, -4,
      -1.4, 0.1, -4, -1.4, 0.1, -2,
      1.4, 0.1, -4, 1.4, 0.1, -2,
    ]),
  }));
  const laserGrid = must(world.spawn({ name: "tactical-grid" }));
  must(world.insert(laserGrid, og.Lines, {
    geometry: gridGeo,
    mode: "segments",
    color: { r: 0.00001, g: 0.00007, b: 0.00006 },
    opacity: 0.52,
    width: 1.5,
    dashSize: 0.4,
    gapSize: 0.6,
    visible: true,
  }));

  const radarPts: number[] = [];
  for (let i = 0; i < 36; i++) {
    const a = (i / 36) * Math.PI * 2;
    const r = i % 3 === 0 ? 0.52 : 0.94;
    radarPts.push(Math.cos(a) * r, Math.sin(a) * r, 0.05);
  }
  const radarGeo = must(og.render.bufferGeometry(world, { positions: new Float32Array(radarPts) }));
  const radarCloud = must(world.spawn({ name: "radar-points", position: display }));
  must(world.insert(radarCloud, og.Points, {
    geometry: radarGeo,
    color: { r: 0.00003, g: 0.00009, b: 0.00007 },
    opacity: 0.9,
    size: 0.08,
    sizeAttenuation: true,
    visible: true,
  }));

  // Build NavMesh flush with the reinforced concrete landing pad (y = 0.07) for the 8-unit Crowd squad.
  const nav = must(og.nav.build(world, {
    min: { x: -20, y: 0.07, z: -20 },
    max: { x: 20, y: 6, z: 20 },
    agentRadius: 0.45,
    agentHeight: 1.85,
  }));

  // 8-unit armoured commando squad: Crowd and NavAgent move it, og.AnimationGraph and og.CrowdAnimation pose it.
  const commandoModel = must(og.load.gltf(world, "base/models/commando"));
  const commandoAnim = must(og.load.animation(world, "base/models/commando"));
  const clipOf = (name: string) => {
    const clip = og.anim.clip(commandoAnim, name);
    if (!clip) throw new Error(`the commando has no ${name} clip`);
    return clip;
  };
  const commandoGraph = must(og.load.animgraph(world, "base/anim/commando"));
  const squad = must(world.resource(OutpostState));
  squad.stanceClip = clipOf("Combat_Stance");
  squad.runClip = clipOf("Run_02");
  for (let i = 0; i < SQUAD_COUNT; i++) {
    const unit = must(world.instantiate(commandoModel, {
      name: `commando-${i}`,
      position: perimeter(i, 0.72),
      quaternion: og.transform.fromHeading(0),
    }));
    must(world.insert(unit, og.PersistentId, { hi: 0xae91, lo: 2000 + i }));
    if (i >= CROWD_FROM) {
      // Drawn on the GPU as a crowd: og.CrowdAnimation poses a model that has no og.Skeleton.
      must(world.insert(unit, og.CrowdAnimation, {
        skeleton: commandoAnim.skeleton,
        clip: squad.stanceClip,
        fade: 0.14,
        offset: i * 0.17,
        loop: true,
        rate: 30,
      }));
    } else {
      must(world.insert(unit, og.Skeleton, { asset: commandoAnim.skeleton, rootMotion: "off" }));
      must(world.insert(unit, og.AnimationGraph, { asset: commandoGraph }));
    }
    must(world.insert(unit, og.NavAgent, {
      nav: nav.mesh,
      target: perimeter(i),
      seeking: true,
      speed: RUN_PACE,
      radius: 0.45,
      faceMovement: true,
      turnBeforeMoving: true,
      turnSpeed: 16,
    }));
    must(world.insert(unit, og.Crowd, {
      neighbours: 8,
      horizon: 2.2,
      obstacleHorizon: 0.8,
      weight: 0.7,
    }));
  }

  // Dual cameras blended via CameraBrain + VirtualCamera:
  // 1) PanCamera (Tactical RTS elevated vista framing squad, bunker, mirror, fluid & aurora)
  // 2) FirstPersonCamera (Recon leader eye-level view looking across the squad toward the bunker)
  const panVcam = must(world.spawn({ name: "pan-vcam", position: { x: 0, y: 7, z: 18 } }));
  must(world.insert(panVcam, og.VirtualCamera, { priority: 20, fov: 39 }));
  const panRig = must(world.spawn({ name: "pan-rig", position: { x: 0, y: 1.9, z: 1.35 } }));
  must(world.insert(panRig, og.PanCamera, {
    distance: 19,
    minDistance: 10,
    maxDistance: 36,
    pitch: 0.49,
    yaw: 0.15,
    vcam: panVcam,
    enabled: true,
  }));

  const fpsVcam = must(world.spawn({ name: "fps-vcam", position: { x: -2.2, y: 1.72, z: 12 } }));
  must(world.insert(fpsVcam, og.VirtualCamera, { priority: 10, fov: 60 }));
  const recon = must(world.spawn({ name: "recon-fp", position: { x: -2.2, y: 0.07, z: 12 } }));
  must(world.insert(recon, og.FirstPersonCamera, {
    eyeOffset: { x: 0, y: 1.68, z: 0 },
    yaw: -0.19,
    pitch: 0.14,
    vcam: fpsVcam,
    enabled: false,
  }));

  Object.assign(must(world.resource(og.CameraBrain)), { enabled: true, blendTime: 0.35 });

  // Commercial ElevenLabs Arctic command ambient audio.
  const ambient = must(og.load.sound(world, "base/sounds/outpost-ambient"));
  const audio = must(world.spawn({ name: "outpost-audio" }));
  must(world.insert(audio, og.AudioSource, { sound: ambient, bus: "music", loop: true, volume: 0.55, playing: true }));

  must(og.input.defineAction(world, { name: "toggleCam", label: "Switch View", actionMap: "gameplay", bindings: [{ control: "KeyV" }] }));
  must(og.input.defineAction(world, { name: "rallySquad", label: "Rally Squad", actionMap: "gameplay", bindings: [{ control: "KeyR" }] }));
  must(og.input.defineAction(world, { name: "toggleVortex", label: "Coolant Vortex", actionMap: "gameplay", bindings: [{ control: "KeyF" }] }));
}

function setCameraMode(world: World, mode: string): void {
  const st = must(world.resource(OutpostState));
  const isFps = mode === "fps";
  st.cameraMode = isFps ? "fps" : "pan";
  must(world.set(named(world, "pan-vcam"), og.VirtualCamera, { priority: isFps ? 10 : 30 }));
  must(world.set(named(world, "fps-vcam"), og.VirtualCamera, { priority: isFps ? 30 : 10 }));
  must(world.set(named(world, "pan-rig"), og.PanCamera, { enabled: !isFps }));
  must(world.set(named(world, "recon-fp"), og.FirstPersonCamera, { enabled: isFps }));
  og.assert.reachable("tactical camera switched", { mode: st.cameraMode });
}

function issueRally(world: World, form: string): void {
  const st = must(world.resource(OutpostState));
  st.formation = form === "wedge" ? "wedge" : "perimeter";
  st.rallyCount += 1;
  const wedge = st.formation === "wedge";
  const units = Array.from({ length: SQUAD_COUNT }, (_, i) => named(world, `commando-${i}`));
  const slots = units.map((_, i) => wedge
    ? { x: (i - 3.5) * 1.45, y: 0.07, z: 1.5 + Math.abs(i - 3.5) * 1.1 }
    : perimeter(i));
  if (st.pointUnit) {
    const [leader] = units.splice(st.pointUnit - 1, 1);
    const [target] = slots.splice(wedge ? 3 : 6, 1);
    must(world.set(leader!, og.NavAgent, { target: target!, seeking: true }));
  }
  const assigned = must(og.nav.formationSlots(units.map(unit => must(world.get(unit, og.Transform)).position), slots));
  units.forEach((unit, i) => must(world.set(unit, og.NavAgent, { target: slots[assigned[i]!]!, seeking: true })));
  og.assert.reachable("squad crowd rallied", { formation: st.formation });
}

export const OutpostDirector = defineSystem(
  "OutpostDirector",
  {
    reads: [OutpostAction],
    writes: [OutpostState, og.VirtualCamera, og.PanCamera, og.FirstPersonCamera, og.NavAgent, og.ForceField, og.CrowdAnimation, og.AnimationGraph],
    access: {
      read: [og.Transform, og.Fluid3D],
      resources: [og.Input, og.WorldOrigin],
    },
  },
  (_q, time, world) => {
    const st = must(world.resource(OutpostState));
    if (st.orderTicks) st.orderTicks--;
    const { cameraMode, rallyCount, vortexOn, pointUnit } = st;

    for (const ev of world.events(OutpostAction)) {
      if (ev.action === "point") {
        const unit = Number(ev.value);
        if (Number.isInteger(unit) && unit >= 0 && unit <= SQUAD_COUNT) st.pointUnit = unit;
      } else if (ev.action === "cam") {
        setCameraMode(world, ev.value);
      } else if (ev.action === "rally") {
        issueRally(world, ev.value);
      } else if (ev.action === "vortex") {
        const on = ev.value === "on" || (ev.value === "" && st.vortexOn === 0);
        st.vortexOn = on ? 1 : 0;
        must(world.set(named(world, "coolant-vortex"), og.ForceField, { enabled: on }));
        og.assert.reachable("coolant force field toggled", { on: st.vortexOn });
      }
    }

    if (og.input.isActionJustPressed(world, "toggleCam")) {
      setCameraMode(world, st.cameraMode === "pan" ? "fps" : "pan");
    }
    if (og.input.isActionJustPressed(world, "rallySquad")) {
      issueRally(world, st.formation === "perimeter" ? "wedge" : "perimeter");
    }
    if (og.input.isActionJustPressed(world, "toggleVortex")) {
      const on = st.vortexOn === 0;
      st.vortexOn = on ? 1 : 0;
      must(world.set(named(world, "coolant-vortex"), og.ForceField, { enabled: on }));
    }

    const order = cameraMode !== st.cameraMode ? "cam" : rallyCount !== st.rallyCount ? "rally"
      : vortexOn !== st.vortexOn ? "vortex" : pointUnit !== st.pointUnit ? "point" : "";
    if (order) {
      st.order = order;
      st.orderTicks = 84;
    }

    // Both animation paths use actual ground speed, including braking and avoidance.
    let moved = 0;
    for (let i = 0; i < SQUAD_COUNT; i++) {
      const unit = named(world, `commando-${i}`);
      const at = must(world.get(unit, og.Transform)).position;
      const start = perimeter(i, 0.72);
      moved += Math.hypot(at.x - start.x, at.z - start.z);
      const v = must(world.get(unit, og.NavAgent)).velocity;
      const speed = Math.hypot(v.x, v.z);
      if (i < CROWD_FROM) {
        must(og.anim.setParams(world, unit, { speed }));
      } else {
        // Keep the same stride through braking
        // and use separate start/stop thresholds so residual drift cannot chatter.
        const play = must(world.get(unit, og.CrowdAnimation));
        const running = speed > (play.clip === st.runClip ? 0.05 : 0.1);
        const clip = running ? st.runClip : st.stanceClip;
        const playback = running ? Math.fround(speed / RUN_STRIDE_SPEED) : 1;
        if (play.clip !== clip || play.speed !== playback) {
          must(world.set(unit, og.CrowdAnimation, { clip, speed: playback }));
        }
      }
    }
    st.squadMoved = moved;
    if (moved > 1.5) og.assert.reachable("crowd squad navigates outpost");

    // A particle readback copies the full tank. Sample twice a second.
    if (time.tick > 0 && time.tick % 30 === 0) {
      st.fluidCount = must(og.physics.fluid3dParticles(world, named(world, "coolant-fluid"))).length;
      if (st.fluidCount > 0) og.assert.reachable("3D coolant fluid active");
    }
    const orig = world.resource(og.WorldOrigin);
    if (orig.ok) st.originShifts = orig.value.shifts;
  },
);

export const outpostCommands = {
  cam: (world: World, [mode = "fps"]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "cam", value: mode });
  },
  rally: (world: World, [form = "wedge"]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "rally", value: form });
  },
  vortex: (world: World, [mode = ""]: readonly string[]) => {
    og.input.intent(world, OutpostAction, { action: "vortex", value: mode });
  },
};

export function outpostFacts(world: World) {
  const st = must(world.resource(OutpostState));
  const brain = must(world.resource(og.CameraBrain));
  const live = world.nameOf(brain.live);
  let crowdRunning = 0;
  for (let i = CROWD_FROM; i < SQUAD_COUNT; i++) {
    if (must(world.get(named(world, `commando-${i}`), og.CrowdAnimation)).clip === st.runClip) crowdRunning++;
  }
  return {
    cameraMode: live === "fps-vcam" ? "fps" : live === "pan-vcam" ? "pan" : "",
    cameraBlend: brain.blend,
    crowdRunning,
    pointUnit: st.pointUnit,
    formation: st.formation,
    rallyCount: st.rallyCount,
    vortexOn: st.vortexOn,
    squadMoved: Number(st.squadMoved.toFixed(2)),
    fluidCount: st.fluidCount,
    originShifts: st.originShifts,
  };
}
