import { defineSystem, math, og, type Entity, type Geometry, type Material, type World } from "@origingame/engine";
import { StudyProp } from "./state.ts";

function spawnMesh(
  world: World,
  name: string,
  geo: Geometry,
  mat: Material,
  x: number,
  y: number,
  z: number,
  castShadow = true,
): Entity | null {
  const res = world.spawn({ name, position: { x, y, z } });
  if (!res.ok) return null;
  world.insert(res.value, og.Mesh, { geometry: geo, material: mat, castShadow, receiveShadow: true });
  return res.value;
}

/**
 * Builds the procedural 3D Archivist's Study backdrop: warm oak desk, ledger,
 * bookshelves, vaulted alcove with wax-sealed reliquary, and glowing codex.
 */
export function buildStudy(world: World): void {
  const cam = world.resource(og.Camera);
  if (cam.ok) {
    cam.value.position = { x: 0.4, y: 2.1, z: 4.4 };
    cam.value.fov = 44;
  }

  const stoneFloorMat = og.render.standardMaterial(world, { color: { r: 0.14, g: 0.12, b: 0.11 }, roughness: 0.85, metalness: 0.05 });
  const wallMat = og.render.standardMaterial(world, { color: { r: 0.18, g: 0.15, b: 0.13 }, roughness: 0.9 });
  const oakMat = og.render.standardMaterial(world, { color: { r: 0.28, g: 0.17, b: 0.1 }, roughness: 0.68, metalness: 0.04 });
  const brassMat = og.render.standardMaterial(world, { color: { r: 0.78, g: 0.58, b: 0.24 }, roughness: 0.3, metalness: 0.85 });
  const parchmentMat = og.render.standardMaterial(world, { color: { r: 0.86, g: 0.79, b: 0.64 }, roughness: 0.8 });
  const waxMat = og.render.standardMaterial(world, {
    color: { r: 0.72, g: 0.14, b: 0.14 },
    roughness: 0.42,
    emissive: { r: 0.5, g: 0.08, b: 0.05 },
    emissiveIntensity: 0.45,
  });
  const codexGlowMat = og.render.standardMaterial(world, {
    color: { r: 0.95, g: 0.74, b: 0.36 },
    roughness: 0.35,
    emissive: { r: 1.0, g: 0.68, b: 0.24 },
    emissiveIntensity: 1.4,
  });
  const bookWarmMat = og.render.standardMaterial(world, { color: { r: 0.44, g: 0.18, b: 0.14 }, roughness: 0.78 });
  const bookSlateMat = og.render.standardMaterial(world, { color: { r: 0.16, g: 0.23, b: 0.32 }, roughness: 0.78 });

  if (
    !stoneFloorMat.ok || !wallMat.ok || !oakMat.ok || !brassMat.ok ||
    !parchmentMat.ok || !waxMat.ok || !codexGlowMat.ok || !bookWarmMat.ok || !bookSlateMat.ok
  ) {
    return;
  }

  // Room shell: stone floor, panelled back wall, and flanking walls.
  const floorGeo = og.render.boxGeometry(world, { width: 10, height: 0.2, depth: 9 });
  const backWallGeo = og.render.boxGeometry(world, { width: 10, height: 4.8, depth: 0.3 });
  const sideWallGeo = og.render.boxGeometry(world, { width: 0.3, height: 4.8, depth: 9 });
  if (floorGeo.ok) spawnMesh(world, "study-floor", floorGeo.value, stoneFloorMat.value, 0, -0.1, -0.5, false);
  if (backWallGeo.ok) spawnMesh(world, "study-wall-back", backWallGeo.value, wallMat.value, 0, 2.3, -3.4, false);
  if (sideWallGeo.ok) {
    spawnMesh(world, "study-wall-left", sideWallGeo.value, wallMat.value, -4.6, 2.3, -0.5, false);
    spawnMesh(world, "study-wall-right", sideWallGeo.value, wallMat.value, 4.6, 2.3, -0.5, false);
  }

  // Central archivist's oak desk & open ledger (framed by ledger.ts camera).
  const deskTopGeo = og.render.boxGeometry(world, { width: 2.3, height: 0.1, depth: 1.1 });
  const deskLegGeo = og.render.boxGeometry(world, { width: 0.14, height: 0.86, depth: 0.92 });
  const ledgerGeo = og.render.boxGeometry(world, { width: 0.62, height: 0.06, depth: 0.44 });
  const lampBaseGeo = og.render.cylinderGeometry(world, { radiusTop: 0.07, radiusBottom: 0.12, height: 0.36 });
  const lampOrbGeo = og.render.sphereGeometry(world, { radius: 0.11 });

  if (deskTopGeo.ok) spawnMesh(world, "desk-top", deskTopGeo.value, oakMat.value, 0, 0.88, -0.45);
  if (deskLegGeo.ok) {
    spawnMesh(world, "desk-leg-l", deskLegGeo.value, oakMat.value, -0.96, 0.43, -0.45);
    spawnMesh(world, "desk-leg-r", deskLegGeo.value, oakMat.value, 0.96, 0.43, -0.45);
  }
  if (ledgerGeo.ok) spawnMesh(world, "open-ledger", ledgerGeo.value, parchmentMat.value, -0.1, 0.96, -0.42);
  if (lampBaseGeo.ok) spawnMesh(world, "desk-lamp-base", lampBaseGeo.value, brassMat.value, 0.62, 1.1, -0.55);
  if (lampOrbGeo.ok) {
    const bulb = spawnMesh(world, "desk-lamp-bulb", lampOrbGeo.value, codexGlowMat.value, 0.62, 1.38, -0.55, false);
    if (bulb !== null) {
      world.insert(bulb, StudyProp, { baseY: 1.38, bobAmp: 0.015, bobSpeed: 2.2, spinSpeed: 0, phase: 0.4 });
    }
  }

  // Illuminated floating codex over the back-left lectern.
  const lecternGeo = og.render.boxGeometry(world, { width: 0.56, height: 1.18, depth: 0.48 });
  const codexGeo = og.render.boxGeometry(world, { width: 0.34, height: 0.08, depth: 0.26 });
  if (lecternGeo.ok) spawnMesh(world, "study-lectern", lecternGeo.value, oakMat.value, -1.65, 0.59, -1.9);
  if (codexGeo.ok) {
    const codex = spawnMesh(world, "illuminated-codex", codexGeo.value, codexGlowMat.value, -1.65, 1.38, -1.9);
    if (codex !== null) {
      world.insert(codex, StudyProp, { baseY: 1.38, bobAmp: 0.05, bobSpeed: 1.6, spinSpeed: 0.45, phase: 0 });
    }
  }

  // Right-side vaulted alcove & crimson wax-sealed reliquary (framed by seal.ts camera).
  const plinthGeo = og.render.boxGeometry(world, { width: 0.9, height: 1.05, depth: 0.72 });
  const chestGeo = og.render.boxGeometry(world, { width: 0.54, height: 0.34, depth: 0.4 });
  const sealGeo = og.render.cylinderGeometry(world, { radiusTop: 0.09, radiusBottom: 0.09, height: 0.04 });
  if (plinthGeo.ok) spawnMesh(world, "vault-plinth", plinthGeo.value, stoneFloorMat.value, 2.4, 0.52, -2.0);
  if (chestGeo.ok) spawnMesh(world, "vault-reliquary", chestGeo.value, brassMat.value, 2.4, 1.22, -2.0);
  if (sealGeo.ok) {
    const seal = spawnMesh(world, "vault-wax-seal", sealGeo.value, waxMat.value, 2.4, 1.44, -1.82);
    if (seal !== null) {
      world.insert(seal, StudyProp, { baseY: 1.44, bobAmp: 0.025, bobSpeed: 2.0, spinSpeed: 0.7, phase: 1.5 });
    }
  }

  // Tall bookshelves lining the rear sanctum wall with warm and slate book stacks.
  const shelfGeo = og.render.boxGeometry(world, { width: 1.7, height: 3.1, depth: 0.42 });
  const bookRowGeo = og.render.boxGeometry(world, { width: 1.42, height: 0.28, depth: 0.26 });
  for (const [idx, sx] of [-2.4, 0.0, 2.4].entries()) {
    if (shelfGeo.ok) spawnMesh(world, `bookshelf-${idx}`, shelfGeo.value, oakMat.value, sx, 1.55, -3.05);
    if (bookRowGeo.ok) {
      for (let row = 0; row < 4; row++) {
        const mat = (idx + row) % 2 === 0 ? bookWarmMat.value : bookSlateMat.value;
        spawnMesh(world, `books-${idx}-${row}`, bookRowGeo.value, mat, sx, 0.75 + row * 0.58, -2.92, false);
      }
    }
  }
}

/** Deterministic subtle ambient motion for illuminated study artifacts. */
export const StudyAmbience = defineSystem(
  "StudyAmbience",
  {
    queries: {
      props: {
        all: [StudyProp, og.Transform],
        write: [og.Transform],
      },
    },
    access: {
      read: [StudyProp, og.Transform],
      write: [og.Transform],
    },
  },
  (q, time, world) => {
    const elapsed = time.elapsed;
    for (const arch of q.archetypes()) {
      for (let i = 0; i < arch.count; i++) {
        const e = arch.entity(i);
        const propRes = world.get(e, StudyProp);
        const tfRes = world.get(e, og.Transform);
        if (!propRes.ok || !tfRes.ok) continue;
        const p = propRes.value;
        const y = p.baseY + math.sin(elapsed * p.bobSpeed + p.phase) * p.bobAmp;
        const angle = elapsed * p.spinSpeed;
        world.set(e, og.Transform, {
          position: { x: tfRes.value.position.x, y, z: tfRes.value.position.z },
          quaternion: { x: 0, y: math.sin(angle * 0.5), z: 0, w: math.cos(angle * 0.5) },
        });
      }
    }
  },
);
