import { defineResource, defineSystem, og, u32, type Entity, type Geometry, type Material, type World } from "@origingame/engine";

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
 * Builds the 3D Archivist's Study: stone floor and panelled walls, the oak desk with its brass
 * lamp and reliquary, and the bookcases on the back wall.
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

  // Central archivist's carved oak desk (pivot: bottom, height: 0.88m; flat blotter at y = 0.772m).
  const desktopY = 0.772;
  const deskAsset = og.load.gltf(world, "base/models/oak-desk");
  if (deskAsset.ok) {
    world.instantiate(deskAsset.value, {
      name: "oak-desk",
      position: { x: 0, y: 0, z: -0.55 },
      scale: { x: 1.55, y: 1.0, z: 1.25 },
    });
  }

  // Illuminated manuscript spread projected onto the open ledger's curved pages (kept strictly above the 0.772m blotter).
  const ledgerTex = og.load.texture(world, "base/textures/ledger-pages");
  const ledger = world.spawn({
    name: "ledger-pages",
    position: { x: 0, y: 0.854, z: -0.538 },
    quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2),
    scale: { x: 0.89, y: 0.45, z: 0.095 },
  });
  if (ledger.ok && ledgerTex.ok) {
    world.insert(ledger.value, og.Decal, {
      texture: ledgerTex.value,
      color: { r: 1, g: 1, b: 1 },
      opacity: 0.96,
      roughness: 0.94,
      metallic: 0.0,
      wet: false,
      angleFade: 55,
    });
  }

  // Antique brass banker desk lamp resting cleanly on the right desktop (pivot: bottom, height: 0.46m).
  const lampAsset = og.load.gltf(world, "base/models/brass-lamp");
  if (lampAsset.ok) {
    world.instantiate(lampAsset.value, {
      name: "desk-lamp",
      position: { x: 0.69, y: desktopY, z: -0.60 },
    });
  }
  const lampLight = world.spawn({ name: "desk-lamp-light", position: { x: 0.66, y: desktopY + 0.34, z: -0.50 } });
  if (lampLight.ok) {
    world.insert(lampLight.value, og.PointLight, {
      color: { r: 1.0, g: 0.78, b: 0.44 },
      intensity: 5.5,
      distance: 10.0,
      radius: 0.22,
      castShadow: true,
    });
  }

  // Antique gilded reliquary resting cleanly on the left desktop (pivot: bottom, height: 0.25m).
  const reliquaryAsset = og.load.gltf(world, "base/models/reliquary");
  if (reliquaryAsset.ok) {
    world.instantiate(reliquaryAsset.value, {
      name: "vault-reliquary",
      position: { x: -0.71, y: desktopY, z: -0.58 },
      quaternion: og.transform.fromHeading(0.48),
    });
  }

  // Warm ambient chandelier fill from above-center so bookcases and wood paneling read richly.
  const studyFill = world.spawn({ name: "study-fill-light", position: { x: -0.4, y: 3.1, z: 1.2 } });
  if (studyFill.ok) {
    world.insert(studyFill.value, og.PointLight, {
      color: { r: 0.96, g: 0.82, b: 0.62 },
      intensity: 10.0,
      distance: 14.0,
      radius: 0.4,
      castShadow: false,
    });
  }

  // Three tall antique carved library bookcases lining the rear oak wall, each its own arrangement
  // of books (pivot: bottom, height: 3.1m).
  const shelves = [
    [-2.45, og.load.gltf(world, "base/models/bookshelf-vault")],
    [0.0, og.load.gltf(world, "base/models/bookshelf")],
    [2.45, og.load.gltf(world, "base/models/bookshelf-scriptorium")],
  ] as const;
  for (const [idx, [sx, shelfAsset]] of shelves.entries()) {
    if (shelfAsset.ok) world.instantiate(shelfAsset.value, { name: `bookshelf-${idx}`, position: { x: sx, y: 0, z: -2.95 } });
  }
}

/** Prop motion counted for tests: tweens finished and whether the study is dimmed for the verdict. */
export const PropMotion = defineResource("PropMotion", { finished: u32(0), dimmed: u32(0) });

/** The fill light's intensity in the study and while the verdict is heard. */
const FILL_LIT = 10;
const FILL_DIMMED = 5.5;

/**
 * Moves the study's props with the story: the brass lamp hops as each clue is filed, the
 * study dims around the desk for the verdict and brightens when the case reopens.
 */
export const StudyMotion = defineSystem(
  "StudyMotion",
  { reads: [og.StoryEvent, og.FlowSegment, og.TweenCompleted], writes: [og.Transform, og.PointLight], access: { resourcesWrite: [PropMotion] } },
  (_q, _t, world) => {
    const motion = world.resource(PropMotion);
    if (!motion.ok) return;

    const lamp = world.find("desk-lamp");
    const clueFiled = world.events(og.StoryEvent).some((e) => e.name === "evidence");
    if (lamp !== null && clueFiled) {
      og.tween.cancelEntity(world, lamp);
      og.tween.sequence(world, [
        { entity: lamp, field: "position.y", to: 0.06, relative: true, duration: 0.14, ease: "power2.out" },
        { entity: lamp, field: "position.y", to: -0.06, relative: true, duration: 0.26, ease: "bounce.out" },
      ], { tag: 1 });
      og.tween.squash(world, { entity: lamp, impact: { x: 1.12, y: 0.82, z: 1.12 }, duration: 0.3 });
    }

    const fill = world.find("study-fill-light");
    for (const seg of world.events(og.FlowSegment)) {
      if (fill === null) break;
      if (seg.node.startsWith("reckoning") && motion.value.dimmed === 0) {
        og.tween.cancelEntity(world, fill);
        og.tween.timeline(world, { tag: 2 })
          .to(fill, { component: og.PointLight, field: "intensity", to: FILL_DIMMED, duration: 1.2, ease: "power2.inOut" })
          .to(fill, { field: "position.y", to: 2.4, duration: 1.2, ease: "power2.inOut" }, 0)
          .play();
        motion.value.dimmed = 1;
      } else if (seg.node === "arrival" && motion.value.dimmed === 1) {
        og.tween.cancelEntity(world, fill);
        og.tween.parallel(world, [
          { entity: fill, component: og.PointLight, field: "intensity", to: FILL_LIT, duration: 0.8 },
          { entity: fill, field: "position.y", to: 3.1, duration: 0.8 },
        ], { tag: 3 });
        motion.value.dimmed = 0;
      }
    }

    for (const done of world.events(og.TweenCompleted)) {
      if (done.tag === 0) continue;
      motion.value.finished += 1;
      og.assert.each(done.tag, true, "the study's prop tweens finish");
    }
  },
);

/** Prop facts for tests. */
export function studyFacts(world: World) {
  const motion = world.resource(PropMotion);
  const fill = world.find("study-fill-light");
  const light = fill === null ? null : world.get(fill, og.PointLight);
  return {
    propTweensDone: motion.ok ? motion.value.finished : 0,
    studyDimmed: motion.ok ? motion.value.dimmed : 0,
    fillIntensity: light && light.ok ? Math.round(light.value.intensity * 10) / 10 : 0,
  };
}
