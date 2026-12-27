import { og, type Result, type World } from "@origingame/engine";

function must<T>(result: Result<T>): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

const at = (x: number, y: number, z = 0) => ({ x, y, z });

// Beyond the pile's floor so a missed contact cannot be hidden by the floor.
export function interactions(world: World, flat: boolean) {
  const spawn = (name: string, x: number, y: number, z = 0) => must(world.spawn({ name, position: at(x, y, z) }));
  const sheet = { columns: 4, rows: 4, pins: 0 };
  must(world.insert(spawn("support", 120, 0), og.SoftBody, { pinTop: 2 }));
  must(world.insert(spawn("upper", 120, 2), og.SoftBody));
  must(world.insert(spawn("raft", 130, -0.5), og.SoftBody, { shape: "box", size: at(8, 1, 4), pinTop: 2 }));
  must(world.insert(spawn("fabric", 128, 1.5), og.Cloth, sheet));
  const drop = (name: string, x: number, group = 0) => {
    const e = spawn(name, x, 1);
    if (flat) must(world.insert(e, og.Fluid2D, { count: 1, group, size: { x: 0.1, y: 0.1 } }));
    else must(world.insert(e, og.Fluid3D, { count: 1, group, size: at(0.1, 0.1, 0.1) }));
    return e;
  };
  drop("drop", 132);
  must(world.insert(spawn("cord", 278, 0), og.Rope, { end: spawn("end", 282, 0), length: 4, mass: 0 }));
  drop("on-cord", 280);
  must(world.insert(spawn("curtain", 290, 0), og.Cloth, { ...sheet, pins: 1 }));
  drop("on-curtain", 290);
  must(world.insert(spawn("line", 138, 0), og.Rope, { end: spawn("hook", 142, 0), length: 4, coupling: true }));
  must(world.insert(spawn("drape", 140, 1), og.Cloth, sheet));
  const ghost = spawn("ghost", 150, 2);
  must(world.insert(ghost, og.SoftBody));
  const plate = spawn("plate", 150, 1);
  must(world.insert(plate, og.Collider, { size: at(4, 0.1, 4), mask: 2 }));
  const reverse = spawn("reverse", 150, 0);
  must(world.insert(reverse, og.Collider, { size: at(4, 0.1, 4) }));
  must(world.insert(reverse, og.ContactHook, { oneWay: at(0, -1) }));
  const ignored = spawn("ignored", 150, -1);
  must(world.insert(ignored, og.Collider, { size: at(4, 0.1, 4) }));
  must(world.insert(ignored, og.ContactHook, { ignore: [ghost] }));
  const belt = spawn("belt", 260, -0.5);
  must(world.insert(belt, og.RigidBody, { kind: "fixed" }));
  const child = must(world.spawn({ parent: belt }));
  must(world.insert(child, og.Collider, { size: at(20, 1, 8) }));
  const drops = [254, 257, 260, 263].map(x => drop(`water-${x}`, x, 1));
  must(world.insert(belt, og.ContactHook, { surfaceVelocity: at(2, 0), ignore: [drops[0]!] }));
  must(world.insert(drops[1]!, og.ContactHook, { ignore: [belt] }));
  must(world.insert(drops[2]!, og.ContactHook, { ignore: [child] }));
  const pool = spawn("pool", 170, 0.45);
  if (flat) must(world.insert(pool, og.WaterLine, { width: 16, columns: 32 }));
  else must(world.insert(pool, og.WaterSurface, { size: 16, resolution: 16 }));
  must(world.insert(spawn("road", 170, -0.5), og.Collider, { size: at(20, 1, 20) }));
  const car = spawn("car", 170, 1);
  must(world.insert(car, og.RigidBody, { mass: 800, inertia: at(900, 1200, 800) }));
  must(world.insert(car, og.Collider, { size: flat ? at(4, 0.6, 1) : at(1.8, 0.6, 4) }));
  must(world.insert(car, og.Vehicle, { throttle: 0.6 }));
  const arm = spawn("arm", 190, 0);
  must(world.insert(arm, og.Collider, { size: at(0.2, 0.2, 0.2) }));
  must(world.insert(arm, og.RigidBody, { kind: "kinematic", useTarget: true, targetPosition: at(190, 2) }));
  const size = { x: 17, y: 1, z: 1 };
  const grid = must(og.voxels.create(world, { size, cells: new Uint8Array(17).fill(3) }));
  must(world.insert(spawn("ground", 200, 0), og.Collider, { shape: "voxels", mesh: grid }));
  if (!flat) {
    const model = must(og.load.gltf(world, "base/models/walker"));
    const anim = must(og.load.animation(world, "base/models/walker"));
    const e = must(world.instantiate(model, { name: "garment", position: at(230, 1) }));
    must(world.insert(e, og.Skeleton, { asset: anim.skeleton, rootMotion: "off" }));
    must(world.insert(e, og.Garment, { radius: 0.04, maxDistance: 6, pinTop: 0 }));
    must(world.insert(spawn("mesh-filter", 230, 0.75), og.Collider, { size: at(6, 0.1, 6), solverMask: 2 }));
    must(world.insert(spawn("mat", 230, -0.5), og.SoftBody, { shape: "box", size: at(6, 1, 6), pinTop: 2 }));
  }
}

export function sampleInteractions(world: World, flat: boolean) {
  const id = (name: string) => world.find(name)!;
  const upper = must(world.get(id("upper"), og.SoftBody)).center.y;
  const ghost = must(world.get(id("ghost"), og.SoftBody)).center.y;
  const fabric = must(og.physics.clothPoints(world, id("fabric")))[0]!.y;
  const drape = Math.max(...must(og.physics.clothPoints(world, id("drape"))).map(p => p.y));
  const particle = (name: string) => flat ? must(og.physics.fluidParticles(world, id(name)))[0]! : must(og.physics.fluid3dParticles(world, id(name)))[0]!;
  const belt = [254, 257, 260, 263].map(x => particle(`water-${x}`));
  const motion = must(og.physics.castMotion(world, { shape: { shape: "sphere", radius: 0.1 }, position: at(192, 0), pivot: at(-2, 0), angular: at(0, 0, Math.PI) }));
  const ray = must(og.physics.castRay(world, { origin: at(191, 2), direction: at(-1, 0) }));
  const car = id("car");
  const mass = must(og.physics.massProperties(world, car));
  const pid = must(og.physics.pidCorrection(world, car, { position: at(170, 1), dt: 1 / 60, kp: 3, ki: 2, kd: 0.5, linearIntegral: at(1, 0) }));
  const wheels = must(og.physics.vehicleWheels(world, car));
  const pool = must(og.physics.water(world, at(170, 0.1)));
  const ground = must(og.physics.castRay(world, { origin: at(216.5, 2, 0.5), direction: at(0, -1) }));
  const garment = flat ? [] : must(og.physics.garmentPoints(world, id("garment")));
  const drops = ["drop", "on-cord", "on-curtain"].map(name => particle(name).y);
  return { upper, ghost, fabric, drape, drops, belt, motion, ray, pid, mass, wheels, pool, ground, garment };
}
