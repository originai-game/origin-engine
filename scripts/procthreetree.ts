// bun scripts/procthreetree.ts /path/to/ProcThreeTree 'Norway Spruce' 3 spruce.glb '{"height":13,"season":0,"habit":"snow"}'
// SamG-Coder/ProcThreeTree 621cec1bae31a1019d4b7c4ce9482cd0019d2f0e with three@0.187.0 installed there.
// Read the original growth grids before reduction: ordinary GLB export loses the branch and shoot attachments.
import { resolve } from "node:path";
import { encodePngBest } from "../packages/engine/src/node/png";
import { Gltf } from "./gltf";

const [root, species, seed, output, json = "{}", extra] = process.argv.slice(2);
const options = JSON.parse(json);
if (!root || !species || !Number.isSafeInteger(Number(seed)) || !output?.endsWith(".glb") || extra !== undefined ||
    !options || typeof options !== "object" || Array.isArray(options)) {
  throw Error("Expected ProcThreeTree checkout, species, integer seed, output.glb and optional JSON object");
}
const { height, season = 0, habit } = options;
if ((height !== undefined && (!Number.isFinite(height) || height <= 0)) ||
    !Number.isFinite(season) || season < 0 || season > 1 || (habit !== undefined && typeof habit !== "string")) {
  throw Error("Expected positive height in metres, season in 0..1 and habit as a string");
}
// Origin bakes crown occlusion. Skip only the pinned grower's final voxel AO
// multiply on leaves, in memory. If that pass changes, keep the original tint.
Bun.plugin({
  name: "origin-crown-occlusion",
  setup(build) {
    build.onLoad({ filter: /\/grow\.js$/ }, async ({ path }) => {
      if (path !== resolve(root, "src/grow.js")) return;
      const source = await Bun.file(path).text();
      const pass = `const ao = 0.18 + 0.82 * Math.exp(-vox[index(batch.pos, i)] * 1.28)
      for (let k = 0; k < 3; k++) batch.tint[i + k] *= ao`;
      const contents = source.replace(pass, `if (batch === foliage) continue\n      ${pass}`);
      if (contents === source) console.warn("Unknown canopy AO pass; preserving leaf tints");
      return { contents, loader: "js" };
    });
  },
});
const { createTree, createTreeColliders, createMeshLOD, planTreeLODs, getLeafTransforms, presets } = await import(resolve(root, "src/index.js"));
if (!Object.hasOwn(presets, species)) throw Error(`Unknown species: ${species}`);
const tree = createTree({ species, seed: Number(seed), resolution: 1024, ...(habit !== undefined && { habit }) });
const sourceHeight = tree.bounds.max.y - tree.bounds.min.y;
const scale = height === undefined ? 1 : height / sourceHeight;
const ogCapsules = createTreeColliders(tree, "branches").capsules.map(
  ({ start, end, radius }: { start: number[]; end: number[]; radius: number }) =>
    [...start, ...end, radius].map(x => x * scale),
);
const [bark, leaf] = tree.children;
const wood = bark.geometry, crown = leaf.geometry;
if (!wood.rigLinks || !crown.rigLinks || crown.userData.epiphytes) {
  throw Error("Expected a leafy tree with a branch rig and no attached plants");
}

// The renderer has one branch rotation below the trunk. A whole bough,
// including every twig and card below it, must turn about the same joint.
const pivots: number[][] = [];
const stems = new Float32Array(wood.attributes.position.count * 4);
let start = 0;
for (let i = 0; i < wood.lodGrids.length; i += 3) {
  const rows = wood.lodGrids[i], sides = wood.lodGrids[i + 1];
  const parent = wood.rigLinks[i];
  let pivot = [0, 0, 0, 1];
  if (parent > 0) pivot = pivots[parent]!;
  else if (i && parent === 0 && wood.lodGrids[i + 2] !== 4) {
    const first = start + wood.rigLinks[i + 2] * (sides + 1);
    const positions = wood.attributes.position.array;
    // Average the attachment ring without the repeated UV seam.
    for (let v = first; v < first + sides; v++) {
      for (let k = 0; k < 3; k++) pivot[k] += positions[3 * v + k] / sides;
    }
    const radius = Math.hypot(...pivot.slice(0, 3).map((x, k) => x - positions[3 * first + k]));
    pivot[3] = Math.min(0.9, 0.3 + 0.6 * radius / tree.parameters.radius);
  }
  pivots.push(pivot);
  const end = start + (rows + 1) * (sides + 1);
  for (; start < end; start++) stems.set(pivot, start * 4);
}
if (start !== stems.length / 4) throw Error("Incomplete bark grid");
// createMeshLOD copies every bark attribute at the retained grid samples.
wood.setAttribute("pivot", new wood.attributes.position.constructor(stems, 4));

function leafBindings(model: typeof tree) {
  const g = model.children[1].geometry;
  const shoots = getLeafTransforms(model, { includeOrgans: true });
  const { position: { count }, wind } = g.attributes;
  const stride = g.userData.bladeStride ?? count / shoots.length;
  if (!shoots.length || shoots.length !== model.stats.leaves || !Number.isInteger(stride)) {
    throw Error("Incomplete leaf grid");
  }
  const branches = new Float32Array(count * 4), anchors = new Float32Array(count * 4);
  function bind(slot: number, first: number, end: number) {
    // Reduced shoots may move to a surviving fork, but keep their original rig ID.
    const { id, position } = shoots[slot];
    const pivot = pivots[crown.rigLinks[id * 2]]!;
    const anchor = [...position, 0];
    for (let v = first; v < end; v++) {
      branches.set(pivot, 4 * v);
      anchor[3] = wind.getX(v) * (0.055 + 0.13 * wind.getZ(v)) / 0.185;
      anchors.set(anchor, 4 * v);
    }
  }
  for (let i = 0; i < shoots.length; i++) bind(i, i * stride, (i + 1) * stride);
  const details = g.rigDetails;
  for (let i = 0; i < (details?.length ?? 0); i += 2) bind(details[i + 1], details[i], details[i + 2] ?? count);
  return { branches, anchors };
}

const glb = new Gltf();
const images: { bufferView: number; mimeType: string }[] = [];
const materials = [bark, leaf].map(({ name, material, geometry }, index) => {
  // ProcThreeTree's linear vertex tints can exceed glTF's 0..1 range.
  // Move the gain into the sRGB albedo, leaving alpha and data maps alone.
  const colors: Float32Array = geometry.attributes.color.array;
  const gain = colors.reduce((a, b) => Math.max(a, b), 1);
  for (let i = 0; i < colors.length; i++) colors[i] /= gain;
  function texture(channel: string) {
    const { width, height, data } = tree.maps[name][channel].image;
    if (channel === "albedo" && gain > 1) {
      const c = material.color.clone();
      const lut = Uint8ClampedArray.from({ length: 256 }, (_, i) =>
        255 * c.setScalar(i / 255).convertSRGBToLinear().multiplyScalar(gain).convertLinearToSRGB().r);
      for (let i = 0; i < data.length; i++) if (i % 4 !== 3) data[i] = lut[data[i]];
    }
    const bufferView = glb.bytes(encodePngBest({ width, height, rgba: data }));
    return { index: images.push({ bufferView, mimeType: "image/png" }) - 1 };
  }
  const orm = texture("orm");
  return {
    name, doubleSided: true,
    pbrMetallicRoughness: { baseColorTexture: texture("albedo"), metallicFactor: 0, metallicRoughnessTexture: orm },
    normalTexture: texture("normal"), occlusionTexture: orm,
    ...(index && {
      alphaMode: "MASK", alphaCutoff: material.alphaTest,
      extras: { ogFoliage: { season }, ogLeafAtlas: 2 },
      extensions: { KHR_materials_diffuse_transmission: { diffuseTransmissionFactor: tree.parameters.transmission ?? 1 } },
    }),
  };
});
function primitive(g: typeof wood, material: number, pivot: Float32Array, anchor: Float32Array, ogLevelError: number) {
  g.computeBoundingBox();
  const { position, normal, uv, color } = g.attributes;
  // Scale only the exported coordinates. The next reduction still needs
  // the unscaled tree, and the fourth components are dimensionless.
  const attr = (data: Float32Array, size: number, spatial = false) => {
    const values = spatial ? Array.from(data, (x, i) => i % size === 3 ? x : x * scale) : Array.from(data);
    const bounds = spatial && size === 3 ? [g.boundingBox.min, g.boundingBox.max].map(v => v.clone().multiplyScalar(scale).toArray()) : null;
    return glb.add(values, "f", position.count, 5126, `VEC${size}`, bounds, 34962);
  };
  return {
    material, extras: { ogFoliage: { leaves: !!material }, ogLevelError, ...(g === wood && { ogCapsules }) },
    indices: glb.add(Array.from(g.index.array), "I", g.index.count, 5125, "SCALAR", null, 34963),
    attributes: {
      POSITION: attr(position.array, 3, true),
      NORMAL: attr(normal.array, 3), TEXCOORD_0: attr(uv.array, 2), COLOR_0: attr(color.array, 3),
      _OG_PIVOT: attr(pivot, 4, true), _OG_ANCHOR: attr(anchor, 4, true),
    },
  };
}
const levels: { factor: number; below?: number }[] = planTreeLODs(tree, { system: "none" }).levels;
const meshes = levels.map(({ factor, below }) => {
  // Convert the upstream screen-height percentage to one pixel in metres at 1080p.
  const error = below ? sourceHeight * scale / (1080 * below / 100) : 0;
  const model = factor === 1 ? tree : createMeshLOD(tree, factor);
  const trunk = model.children[0].geometry;
  const pivot = trunk.attributes.pivot.array;
  const { branches, anchors } = leafBindings(model);
  const primitives = [
    primitive(trunk, 0, pivot, new Float32Array(pivot.length), error),
    primitive(model.children[1].geometry, 1, branches, anchors, error),
  ];
  if (model !== tree) model.dispose();
  return { name: species, primitives };
});
const ids = meshes.slice(1).map((_, i) => i + 1);
glb.write(output, {
  asset: { version: "2.0", generator: "ProcThreeTree + Origin Engine" },
  extensionsUsed: ["KHR_materials_diffuse_transmission", "MSFT_lod"], images, textures: images.map((_, source) => ({ source })),
  materials, meshes, nodes: [{ mesh: 0, extensions: { MSFT_lod: { ids } } }, ...ids.map((mesh: number) => ({ mesh }))],
  scenes: [{ nodes: [0] }], scene: 0,
});
