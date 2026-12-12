import type { BoxGeometryDesc, CylinderGeometryDesc, TorusGeometryDesc } from "@origingame/engine";

type Geometry = { kind: "boxGeometry"; desc: BoxGeometryDesc }
  | { kind: "cylinderGeometry"; desc: CylinderGeometryDesc }
  | { kind: "torusGeometry"; desc: TorusGeometryDesc };
type Piece = { geometry: Geometry; transform: { position: Point; quaternion: Rotation } };
type Point = [number, number, number];
type Rotation = [number, number, number, number];

const planks = { map: "assets/textures/planks.color.jpg", normalMap: "assets/textures/planks.normal.jpg", normalScale: 0.45 };
const palette = {
  lime: { map: "assets/textures/village-plaster-diff.jpg", color: [0.82, 0.77, 0.64], roughness: 0.87, grime: 0.5 },
  oak: { ...planks, color: [0.87, 0.56, 0.32], roughness: 0.44 },
  tar: { ...planks, color: [0.24, 0.15, 0.105], roughness: 0.66 },
  wet: { ...planks, color: [0.32, 0.31, 0.3], normalScale: 0.18, roughness: 0.2, clearcoat: 0.85, clearcoatRoughness: 0.09 },
  paint: { color: [0.026, 0.129, 0.133], roughness: 0.38 },
  iron: { color: [0.048, 0.055, 0.066], metalness: 0.65, roughness: 0.36 },
  copper: { color: [0.87, 0.33, 0.13], metalness: 0.84, roughness: 0.31 },
  brass: { color: [0.91, 0.61, 0.23], metalness: 0.8, roughness: 0.24 },
  ivory: { color: [0.86, 0.75, 0.52], roughness: 0.5 },
  light: { color: [1, 0.8, 0.48], emissive: [1, 0.46, 0.12], emissiveIntensity: 4 },
} as const;
type Finish = keyof typeof palette;

export const face: Rotation = [Math.SQRT1_2, 0, 0, Math.SQRT1_2];
export const turn = (a: number): Rotation => [0, 0, Math.sin(a / 2), Math.cos(a / 2)];

// Dimensions and centres in metres. Merge by finish before unwrapping each static model.
export function model() {
  const groups = new Map<Finish, Piece[]>();
  function add(finish: Finish, position: Point, geometry: Piece["geometry"], quaternion: Rotation = [0, 0, 0, 1]) {
    const parts = groups.get(finish) ?? [];
    parts.push({ geometry, transform: { position, quaternion } });
    groups.set(finish, parts);
  }
  function box(finish: Finish, position: Point, [width, height, depth]: Point, rotation?: Rotation) {
    const uvRepeat = { x: Math.max(1, width / 2), y: Math.max(1, height / 2, depth / 2) };
    add(finish, position, { kind: "boxGeometry", desc: { width, height, depth, uvRepeat } }, rotation);
  }
  function drum(finish: Finish, position: Point, radiusBottom: number, height: number, rotation?: Rotation, radiusTop = radiusBottom) {
    add(finish, position, { kind: "cylinderGeometry", desc: { radiusBottom, radiusTop, height, radialSegments: radiusBottom > 0.1 ? 36 : 14 } }, rotation);
  }
  function ring(finish: Finish, position: Point, radius: number, tube: number, rotation?: Rotation) {
    add(finish, position, { kind: "torusGeometry", desc: { radius, tube, radialSegments: 6, tubularSegments: 36 } }, rotation);
  }
  function items() {
    const result = [];
    for (const [material, parts] of groups) {
      result.push({ name: material, input: { kind: "material", desc: palette[material] } } as const);
      result.push({ name: `${material}-work`, input: { kind: "part", desc: { material, geometry: { kind: "mergeGeometries", desc: { parts } } } } } as const);
    }
    return result;
  }
  return { box, drum, ring, items };
}
