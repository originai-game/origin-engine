import { ref } from "@origingame/engine/author";
import type { meshes } from "./mesh.ts";

// What each mesh of a house or a prop is made of.
const wear = { grime: 0.5, grimeHeight: 0.7, grimeColor: [0.05, 0.042, 0.03] as [number, number, number], stains: 0.4 };
const MATERIALS = {
  timber: { map: "assets/textures/timber.jpg", normalMap: "assets/textures/timber-normal.png", roughness: 0.85, ...wear, grime: 0.3 },
  earth: { map: "assets/textures/rammed-earth.jpg", normalMap: "assets/textures/rammed-earth-normal.png", roughness: 0.95, ...wear, stains: 0.55, grimeHeight: 1.4 },
  stone: { surface: ref("base/textures/rock"), color: [1.15, 1.12, 1.05] as [number, number, number], ...wear },
  tile: { surface: ref("base/textures/roof-tile"), doubleSided: true },
  dark: { color: [0.012, 0.01, 0.008] as [number, number, number], roughness: 1 },
  paper: { color: [0.34, 0.31, 0.25] as [number, number, number], roughness: 0.9 },
  lamplight: { color: [0.6, 0.45, 0.25] as [number, number, number], roughness: 0.9, emissive: [1, 0.52, 0.18] as [number, number, number], emissiveIntensity: 1.2 },
  "red-paper": { color: [0.42, 0.03, 0.02] as [number, number, number], roughness: 0.85 },
  maize: { color: [0.75, 0.38, 0.045] as [number, number, number], roughness: 0.5 },
  husk: { color: [0.52, 0.42, 0.24] as [number, number, number], roughness: 0.9 },
  chilli: { color: [0.42, 0.018, 0.01] as [number, number, number], roughness: 0.35 },
  "log-end": { map: "assets/textures/log-end.jpg", roughness: 0.9 },
  couplet: { map: "assets/textures/couplet.jpg", roughness: 0.88 },
  lantern: { color: [0.55, 0.02, 0.012] as [number, number, number], roughness: 0.7, emissive: [1, 0.06, 0.02] as [number, number, number], emissiveIntensity: 0.25 },
  leaf: { color: [0.06, 0.13, 0.03] as [number, number, number], roughness: 0.7, translucency: 0.4 },
  clay: { color: [0.09, 0.05, 0.03] as [number, number, number], roughness: 0.35 },
  cloth: { color: [0.6, 0.6, 0.58] as [number, number, number], roughness: 0.95, doubleSided: true },
  grain: { color: [0.72, 0.47, 0.13] as [number, number, number], roughness: 0.6, translucency: 0.3 },
  "reed-blade": { color: [0.36, 0.29, 0.12] as [number, number, number], roughness: 0.85, translucency: 0.4, doubleSided: true },
  plume: { color: [0.66, 0.57, 0.44] as [number, number, number], roughness: 0.95, translucency: 0.6, doubleSided: true },
  straw: { color: [0.55, 0.42, 0.2] as [number, number, number], roughness: 0.95 },
};

/** The items of a file.model made of these meshes. */
export const items = (made: ReturnType<typeof meshes>["made"]) => Object.entries(made).flatMap(([name, mesh]) => [
  { name: `m-${name}`, input: { kind: "material" as const, desc: MATERIALS[name as keyof typeof MATERIALS] } },
  { name, input: { kind: "part" as const, desc: { material: `m-${name}`, geometry: mesh.geometry() } } },
]);
