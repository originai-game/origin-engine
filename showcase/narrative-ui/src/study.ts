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
 * Builds the 3D Archivist's Study backdrop: textured stone floor and wainscoted walls,
 * carved oak desk with brass banker lamp and open ledger, rear library bookcases,
 * vaulted alcove with antique reliquary and crimson wax seal, and illuminated codex.
 */
export function buildStudy(world: World): void {
  const cam = world.resource(og.Camera);
  if (cam.ok) {
    cam.value.position = { x: 0.4, y: 2.1, z: 4.4 };
    cam.value.fov = 44;
  }

  const woodWallTex = og.load.texture(world, "base/textures/study-wood-wall");
  const stoneFloorTex = og.load.texture(world, "base/textures/study-stone-floor");

  const stoneFloorMat = og.render.standardMaterial(world, {
    color: { r: 0.72, g: 0.68, b: 0.64 },
    roughness: 0.86,
    metalness: 0.05,
    map: stoneFloorTex.ok ? stoneFloorTex.value : null,
    mapRepeat: { x: 5, y: 5 },
  });
  const wallMat = og.render.standardMaterial(world, {
    color: { r: 0.78, g: 0.72, b: 0.66 },
    roughness: 0.82,
    metalness: 0.04,
    map: woodWallTex.ok ? woodWallTex.value : null,
    mapRepeat: { x: 4, y: 2 },
  });

  if (!stoneFloorMat.ok || !wallMat.ok) {
    return;
  }

  // Room shell: flagstone floor, panelled oak back wall, and flanking walls.
  const floorGeo = og.render.boxGeometry(world, { width: 10, height: 0.2, depth: 9 });
  const backWallGeo = og.render.boxGeometry(world, { width: 10, height: 4.8, depth: 0.3 });
  const sideWallGeo = og.render.boxGeometry(world, { width: 0.3, height: 4.8, depth: 9 });
  if (floorGeo.ok) spawnMesh(world, "study-floor", floorGeo.value, stoneFloorMat.value, 0, -0.1, -0.5, false);
  if (backWallGeo.ok) spawnMesh(world, "study-wall-back", backWallGeo.value, wallMat.value, 0, 2.3, -3.4, false);
  if (sideWallGeo.ok) {
    spawnMesh(world, "study-wall-left", sideWallGeo.value, wallMat.value, -4.6, 2.3, -0.5, false);
    spawnMesh(world, "study-wall-right", sideWallGeo.value, wallMat.value, 4.6, 2.3, -0.5, false);
  }

  // Central archivist's carved oak desk (pivot: bottom, height: 0.88m).
  const desktopY = 0.88;
  const deskAsset = og.load.gltf(world, "base/models/oak-desk");
  if (deskAsset.ok) {
    world.instantiate(deskAsset.value, {
      name: "oak-desk",
      position: { x: 0, y: 0, z: -0.55 },
      scale: { x: 1.55, y: 1.0, z: 1.25 },
    });
  }

  // Antique brass banker desk lamp resting cleanly on the right desktop (pivot: bottom, height: 0.46m).
  const lampAsset = og.load.gltf(world, "base/models/brass-lamp");
  if (lampAsset.ok) {
    world.instantiate(lampAsset.value, {
      name: "desk-lamp",
      position: { x: 0.62, y: desktopY, z: -0.62 },
    });
  }
  const lampLight = world.spawn({ name: "desk-lamp-light", position: { x: 0.62, y: desktopY + 0.36, z: -0.52 } });
  if (lampLight.ok) {
    world.insert(lampLight.value, og.PointLight, {
      color: { r: 1.0, g: 0.78, b: 0.44 },
      intensity: 9.0,
      distance: 10.0,
      radius: 0.18,
      castShadow: true,
    });
  }

  // Antique gilded reliquary resting cleanly on the left desktop (pivot: bottom, height: 0.36m).
  const reliquaryAsset = og.load.gltf(world, "base/models/reliquary");
  if (reliquaryAsset.ok) {
    world.instantiate(reliquaryAsset.value, {
      name: "vault-reliquary",
      position: { x: -0.58, y: desktopY, z: -0.58 },
      quaternion: { x: 0, y: Math.sin(0.24), z: 0, w: Math.cos(0.24) },
    });
  }

  // Warm ambient chandelier fill from above-center so bookcases and wood paneling read richly.
  const studyFill = world.spawn({ name: "study-fill-light", position: { x: -0.4, y: 3.1, z: 1.2 } });
  if (studyFill.ok) {
    world.insert(studyFill.value, og.PointLight, {
      color: { r: 0.96, g: 0.82, b: 0.62 },
      intensity: 11.0,
      distance: 14.0,
      radius: 0.4,
      castShadow: false,
    });
  }

  // Three tall antique carved library bookcases lining the rear oak wall (pivot: bottom, height: 3.1m).
  const shelfAsset = og.load.gltf(world, "base/models/bookshelf");
  if (shelfAsset.ok) {
    for (const [idx, sx] of [-2.45, 0.0, 2.45].entries()) {
      world.instantiate(shelfAsset.value, {
        name: `bookshelf-${idx}`,
        position: { x: sx, y: 0, z: -2.95 },
      });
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
