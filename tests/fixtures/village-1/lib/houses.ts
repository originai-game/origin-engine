import type { House } from "./house.ts";

/** The village's four kinds of house, by the model that draws each (content/models/<name>.ts). */
export const HOUSES: Record<string, House> = {
  // Earth below, planks above with a gallery along the front.
  "house-a": { seed: 3, w: 12.6, d: 7.2, storeys: [{ h: 2.75, wall: "earth" }, { h: 2.45, wall: "plank" }], gallery: 1.15, porch: 0, plinth: 0.5, pitch: 0.52, corn: 7, chillies: 4, wood: true, lanterns: false, lit: 0.3 },
  // Two storeys of rammed earth, small windows above.
  "house-b": { seed: 8, w: 11, d: 7, storeys: [{ h: 2.7, wall: "earth" }, { h: 2.3, wall: "earth" }], gallery: 0, porch: 0, plinth: 0.68, pitch: 0.5, corn: 4, chillies: 3, wood: true, lanterns: false, lit: 0.2 },
  // All of fir planks on a high plinth, a porch before it.
  "house-c": { seed: 14, w: 12.6, d: 7.2, storeys: [{ h: 3.1, wall: "plank" }, { h: 1.2, wall: "plank" }], gallery: 0, porch: 1.7, plinth: 0.68, pitch: 0.55, corn: 5, chillies: 2, wood: false, lanterns: true, lit: 0.4 },
  // A low cottage of earth with a porch.
  "house-d": { seed: 25, w: 10, d: 6.6, storeys: [{ h: 2.9, wall: "earth" }], gallery: 0, porch: 1.5, plinth: 0.34, pitch: 0.54, corn: 3, chillies: 3, wood: true, lanterns: false, lit: 0.3 },
};
