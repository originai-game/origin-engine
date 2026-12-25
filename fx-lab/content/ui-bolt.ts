import { file } from "@origingame/engine/author";

// For the UI, whose units are its own and not metres: lightning in a ring.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, offset: [-150, 0, 0], node: { kind: "beam", to: [300, 0, 0], width: 5, color: [1.6, 2.6, 5, 1], jitter: 26, jitterRate: 14, forks: 5 } },
  { life: 1.5, node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.95 } }, scale: 158, effect: { look: { kind: "emissive" }, doubleSided: true, color: [1, 0.75, 0.3, 1] } } },
] });
