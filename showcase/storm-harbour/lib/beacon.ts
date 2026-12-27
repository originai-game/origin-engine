// The light on a breakwater's head: a banded iron post and its lamp, 5 m up.
export const LAMP_HEIGHT = 5.1;

export const beacon = (color: [number, number, number]) => ({
  kind: "geometry",
  desc: {
    items: [
      { name: "post", input: { kind: "material", desc: { color, roughness: 0.6, stains: 0.5 } } },
      { name: "stone", input: { kind: "material", desc: { color: [0.2, 0.19, 0.18], roughness: 0.9 } } },
      { name: "lamp", input: { kind: "material", desc: { color, roughness: 0.3, emissive: color, emissiveIntensity: 0.05 } } },
      { name: "base", input: { kind: "part", desc: { material: "stone", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 1.3, radiusBottom: 1.6, height: 2.4, radialSegments: 16 } } } } },
      { name: "column", input: { kind: "part", desc: { material: "post", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.32, radiusBottom: 0.45, height: 3.6, radialSegments: 16 } }, placements: [{ transform: { position: [0, 3, 0] } }] } } },
      { name: "light", input: { kind: "part", desc: { material: "lamp", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.22, radiusBottom: 0.22, height: 0.5, radialSegments: 16 } }, placements: [{ transform: { position: [0, LAMP_HEIGHT, 0] } }] } } },
    ],
  },
}) as const;
