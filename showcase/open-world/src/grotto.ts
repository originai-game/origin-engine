import { bool, defineResource, defineSystem, f32, math, og, u32, type Vector3, type World } from "@origingame/engine";
import { GROTTO_BLOWHOLE, GROTTO_CHAMBER, GROTTO_MOUTH } from "../lib/landmarks.ts";
import { groundAt, islandTerrain } from "./island.ts";
import { LAMP_INTENSITY, LAMP_LUMINANCE } from "../lib/lamp.ts";
import { traveller } from "./traveller.ts";

const CHAMBER_RADIUS = 9.5;
/** The hermit's behaviour's greeting state, by its index in base/ai/hermit. */
const GREET = 1;
/** Metres from the chamber within which the hermit is home. */
const HOME = 1;
/** Where the hermit starts: the shingle at the grotto's mouth. */
const SHORE = { x: GROTTO_MOUTH.x, z: GROTTO_MOUTH.z + 5 };

/**
 * The sea-grotto: whether the explorer has stood in its chamber, the stone fallen down its blowhole,
 * and the hermit walking in from the shore on the cooked navmesh (its path, how much of it runs under the rock).
 */
export const Grotto = defineResource("Grotto", {
  discovered: bool(false),
  blowholeOpen: bool(false),
  pathComplete: bool(false),
  pathBelow: u32(0),
  stoneY: f32(99),
  hermitToChamber: f32(99),
  /** The hermit's mind (base/ai/hermit): its state (0 home, 1 greeting the explorer), whether he sees the explorer, how far it is. */
  hermitState: u32(0),
  hermitSees: bool(false),
  hermitToExplorer: f32(99),
  greetings: u32(0),
});

/** Draw and collide with the same rock the navmesh was baked against. */
export function startGrotto(world: World): void {
  const island = islandTerrain(world);
  const state = world.resource(Grotto);
  if (island === null || !state.ok) return;
  const model = og.load.gltf(world, "base/models/grotto");
  if (!model.ok) throw new Error(model.reason);
  const info = og.load.gltfInfo(world, model.value);
  if (!info.ok) throw new Error(info.reason);
  const geometry = info.value.parts[0]!.geometry;
  const shaft = og.terrain.sample(world, { data: island.data, origin: { x: 0, y: 0, z: 0 }, ...GROTTO_BLOWHOLE });
  if (!shaft.ok) throw new Error(shaft.reason);
  state.value.blowholeOpen = shaft.value.hole;
  const cave = world.spawn({ name: "coastal-grotto" });
  if (!cave.ok) return;
  world.insert(cave.value, og.TerrainStamp, { data: island.data, geometry, blend: 1.5 });
  world.insert(cave.value, og.Collider, { shape: "trimesh", mesh: geometry, layers: 1 });
  // Local reflection probe inside the cave so the chamber's sea mirrors rock and hearth light rather than open sky.
  const probe = world.spawn({ name: "grotto-probe", position: { x: -36, y: 4.5, z: 108 } });
  if (probe.ok) {
    world.insert(probe.value, og.ReflectionProbe, { mode: "baked", resolution: 128, intensity: 1 });
    world.insert(probe.value, og.Volume, { size: { x: 20, y: 12, z: 24 }, fade: 4 });
  }
  const lamp = world.spawn({ name: "grotto-lamp", position: { x: GROTTO_CHAMBER.x + 2.2, y: GROTTO_CHAMBER.y + 1.5, z: GROTTO_CHAMBER.z - 2.2 } });
  if (lamp.ok) world.insert(lamp.value, og.PointLight, { color: { r: 1.0, g: 0.68, b: 0.32 }, intensity: LAMP_INTENSITY * 18, distance: 22 });
  // Grounded boulder pedestal + warm hearth lantern on the right-back rock ledge, clear of the hermit's navmesh hearth.
  const hearthPos = { x: GROTTO_CHAMBER.x + 2.6, y: GROTTO_CHAMBER.y - 0.05, z: GROTTO_CHAMBER.z - 2.4 };
  const boulder = og.load.gltf(world, "base/models/boulder");
  if (boulder.ok) world.instantiate(boulder.value, { name: "grotto-hearth/rock", position: hearthPos, scale: { x: 0.75, y: 0.75, z: 0.75 } });
  const lantern = og.load.gltf(world, "base/models/lantern");
  if (lantern.ok) world.instantiate(lantern.value, { name: "grotto-hearth/lantern", position: { x: hearthPos.x, y: hearthPos.y + 0.32, z: hearthPos.z }, scale: { x: 1.35, y: 1.35, z: 1.35 } });
  const emberGeo = og.render.sphereGeometry(world, { radius: 0.075 });
  const emberMat = og.render.standardMaterial(world, { color: { r: 1, g: 0.82, b: 0.45 }, emissive: { r: 1, g: 0.68, b: 0.28 }, emissiveIntensity: LAMP_LUMINANCE * 1.5, roughness: 0.25 });
  const ember = world.spawn({ name: "grotto-hearth/glow", position: { x: hearthPos.x, y: hearthPos.y + 0.52, z: hearthPos.z } });
  if (ember.ok && emberGeo.ok && emberMat.ok) world.insert(ember.value, og.Mesh, { geometry: emberGeo.value, material: emberMat.value, castShadow: false, receiveShadow: false });
  // Subtle cool daylight spilling down the blowhole shaft (calibrated to physical cave scale).
  const skyShaftLight = world.spawn({ name: "grotto-blowhole/light", position: { x: GROTTO_BLOWHOLE.x, y: 9.5, z: GROTTO_BLOWHOLE.z } });
  if (skyShaftLight.ok) world.insert(skyShaftLight.value, og.PointLight, { color: { r: 0.65, g: 0.84, b: 1.0 }, intensity: LAMP_INTENSITY * 12, distance: 18 });
  const skyShaft = world.spawn({ name: "grotto-blowhole/beam", position: { x: GROTTO_BLOWHOLE.x, y: 13.5, z: GROTTO_BLOWHOLE.z } });
  if (skyShaft.ok) {
    world.insert(skyShaft.value, og.Beam, {
      end: { x: GROTTO_BLOWHOLE.x, y: GROTTO_CHAMBER.y - 0.6, z: GROTTO_BLOWHOLE.z },
      width: 1.45,
      color: { r: 0.65 * LAMP_INTENSITY * 6, g: 0.86 * LAMP_INTENSITY * 6, b: 1.0 * LAMP_INTENSITY * 6 },
      opacity: 0.24,
      look: "emissive",
    });
  }

  // A loose stone at the blowhole's lip drops down the shaft onto the chamber's floor.
  const top = groundAt(world, GROTTO_BLOWHOLE.x, GROTTO_BLOWHOLE.z);
  const stone = world.spawn({ name: "blowhole-stone", position: { x: GROTTO_BLOWHOLE.x, y: top + 4, z: GROTTO_BLOWHOLE.z } });
  const ball = og.render.sphereGeometry(world, { radius: 0.4 });
  const flint = og.render.standardMaterial(world, { color: { r: 0.42, g: 0.4, b: 0.37 }, roughness: 0.8 });
  if (stone.ok && ball.ok && flint.ok) {
    world.insert(stone.value, og.RigidBody, { kind: "dynamic", ccd: true, linearDamping: 0.3 });
    world.insert(stone.value, og.Collider, { shape: "sphere", radius: 0.4, friction: 0.9, layers: 1 });
    world.insert(stone.value, og.Velocity, {});
    world.insert(stone.value, og.Mesh, { geometry: ball.value, material: flint.value, castShadow: true });
  }

  // The hermit walks from the shore up the tunnel into the chamber on base/nav/grotto, baked over the island and the grotto's rock.
  const nav = og.nav.load(world, "base/nav/grotto");
  if (!nav.ok) throw new Error(nav.reason);
  const floor = (p: Vector3) => og.nav.nearest(world, nav.value.mesh, p, { x: 1.5, y: 6, z: 1.5 });
  const start = floor({ x: SHORE.x, y: groundAt(world, SHORE.x, SHORE.z), z: SHORE.z });
  const target = floor(GROTTO_CHAMBER);
  if (start === null || target === null) throw new Error("the grotto's navmesh has no floor at the shore or in the chamber");
  const path = og.nav.findPath(world, { nav: nav.value.mesh, from: start, to: target });
  if (!path.ok) throw new Error(path.reason);
  state.value.pathComplete = path.value.complete;
  // Corners under the island's surface (over a hole, the surface it was cut from): the path runs inside the rock.
  for (const p of path.value.points) {
    const surface = og.terrain.sample(world, { data: island.data, origin: { x: 0, y: 0, z: 0 }, x: p.x, z: p.z });
    if (surface.ok && p.y < surface.value.height - 2) state.value.pathBelow += 1;
  }
  const hermit = world.spawn({ name: "hermit", position: start });
  const mind = og.ai.load(world, "base/ai/hermit");
  if (!mind.ok) throw new Error(mind.reason);
  if (!hermit.ok) return;
  // His behaviour walks him to his hearth and to the explorer when he sees it; the rock (layer 1) hides it from him.
  world.insert(hermit.value, og.NavAgent, { nav: nav.value.mesh, speed: 3, acceleration: 30, stopDistance: 0.5 });
  world.insert(hermit.value, og.Crowd, { horizon: 1.2 });
  world.insert(hermit.value, og.CoverPusher, { radius: 0.5, height: 1.6, strength: 0.7 });
  // The hermit watches the way in from the mouth.
  const inX = GROTTO_MOUTH.x - GROTTO_CHAMBER.x;
  const inZ = GROTTO_MOUTH.z - GROTTO_CHAMBER.z;
  const inLength = math.sqrt(inX * inX + inZ * inZ);
  const forward = { x: inX / inLength, y: 0, z: inZ / inLength };
  world.insert(hermit.value, og.Perception, { sight: 12, fov: 140, eyeHeight: 1.5, team: 2, hearing: 0, memory: 1, occluderMask: 1, forward });
  world.insert(hermit.value, og.AiAgent, { behaviour: mind.value.behaviour, thinkEveryTicks: 2 });
  og.ai.set(world, hermit.value, "hearth", target);
  traveller(world, hermit.value, "hermit/body", 0.9);
  const torch = world.spawn({ name: "hermit/torch", parent: hermit.value, position: { x: 0.3, y: 1.3, z: 0.3 } });
  if (torch.ok) world.insert(torch.value, og.PointLight, { color: { r: 1, g: 0.6, b: 0.3 }, intensity: LAMP_INTENSITY, distance: 9 });
}

/** The explorer finds the chamber; the stone and the hermit, as the grotto's facts read them. */
export const GrottoWatch = defineSystem(
  "GrottoWatch",
  { reads: [og.Velocity, og.NavAgent, og.AiAgent, og.Perception], writes: [Grotto, og.Transform, og.AnimationGraph] },
  (_q, time, world) => {
    const grotto = world.resource(Grotto);
    if (!grotto.ok) return;
    const g = grotto.value;
    const stone = world.find("blowhole-stone");
    const fallen = stone === null ? null : world.get(stone, og.Transform);
    if (fallen?.ok) {
      g.stoneY = fallen.value.position.y;
      og.assert.always(g.stoneY > GROTTO_CHAMBER.y - 1.5, "the stone never falls through the grotto's floor", { y: g.stoneY });
    }
    const hermit = world.find("hermit");
    const body = world.find("hermit/body");
    const agent = hermit === null ? null : world.get(hermit, og.NavAgent);
    if (body !== null && agent?.ok) {
      const v = agent.value.velocity;
      const graph = world.get(body, og.AnimationGraph);
      const pose = world.get(body, og.Transform);
      if (graph.ok && pose.ok) og.anim.setParams(world, body, { speed: og.anim.gaitSpeed(graph.value.params[0] ?? 0, v, time.scaledDt, 30, pose.value.scale.x) });
      // Turn the mesh without turning the hermit's lookout away from the cave mouth.
      if (pose.ok && Math.hypot(v.x, v.z) > 0.05) world.set(body, og.Transform, { quaternion: og.anim.turn(pose.value.quaternion, math.atan2(v.x, v.z), time.scaledDt, 16) });
    }
    const at = hermit === null ? null : world.get(hermit, og.Transform);
    if (at?.ok) {
      const p = at.value.position;
      g.hermitToChamber = math.sqrt((p.x - GROTTO_CHAMBER.x) ** 2 + (p.z - GROTTO_CHAMBER.z) ** 2);
      // Home, the hermit's move-to the hearth stops within the navmesh agent's stop distance.
      og.assert.sometimes(g.hermitToChamber < HOME, "the hermit reaches the chamber");
    }
    const explorer = world.find("explorer");
    const ex = explorer === null ? null : world.get(explorer, og.Transform);
    const mind = hermit === null ? null : world.get(hermit, og.AiAgent);
    const eyes = hermit === null ? null : world.get(hermit, og.Perception);
    if (mind?.ok && eyes?.ok && at?.ok && ex?.ok) {
      const greeting = mind.value.state === GREET;
      if (greeting && g.hermitState !== GREET) {
        g.greetings += 1;
        og.assert.reachable("the hermit sees the explorer and comes to greet it");
      }
      og.assert.always(!greeting || eyes.value.target === explorer, "the hermit greets only the explorer");
      g.hermitState = mind.value.state;
      g.hermitSees = eyes.value.sees && eyes.value.target === explorer;
      const p = at.value.position;
      const q = ex.value.position;
      g.hermitToExplorer = math.sqrt((p.x - q.x) ** 2 + (p.z - q.z) ** 2);
    }
    if (!g.discovered && ex?.ok) {
      const p = ex.value.position;
      if (math.sqrt((p.x - GROTTO_CHAMBER.x) ** 2 + (p.z - GROTTO_CHAMBER.z) ** 2) <= CHAMBER_RADIUS) g.discovered = true;
    }
  },
);

export function grottoFacts(world: World) {
  const grotto = world.resource(Grotto);
  const g = grotto.ok ? grotto.value : null;
  return {
    grottoDiscovered: g?.discovered ? 1 : 0,
    blowholeOpen: g?.blowholeOpen ? 1 : 0,
    pathComplete: g?.pathComplete ? 1 : 0,
    pathBelow: g?.pathBelow ?? 0,
    stoneY: g === null ? 99 : Math.round(g.stoneY * 100) / 100,
    hermitToChamber: g === null ? 99 : Math.round(g.hermitToChamber * 10) / 10,
    hermitState: g?.hermitState ?? 0,
    hermitSees: g?.hermitSees ? 1 : 0,
    hermitToExplorer: g === null ? 99 : Math.round(g.hermitToExplorer * 10) / 10,
    greetings: g?.greetings ?? 0,
  };
}
