import { file, ref } from "@origingame/engine/author";

const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

// Lightning torn out of the hand and held on what stands 7 m away. The origin is the hand, about
// 1.3 m up, and it strikes along +Z (og.Vfx.beamTarget puts the far end on an enemy). Let go
// with `world.set(e, og.Vfx, { stopTick: world.tick })`.
const END: [number, number, number] = [0, -0.35, 7];
const BLUE: [number, number, number] = [0.42, 0.62, 1];

export default file.vfx({
  duration: 2.4,
  events: [{ time: 0, name: "draw" }, { time: 0.4, name: "hold" }, { time: 1.4, name: "release" }],
  sustain: [0.4, 1.4],
  elements: [
    // Draw: small arcs crawl over the hand, the light comes up.
    { at: "draw", until: "hold", node: { kind: "light", color: BLUE, distance: 6, intensity: curve([0, 0], [0.3, 6], [0.4, 2], [1, 16]) } },
    { at: "draw", life: 0.28, node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 190, maxParticles: 60, shape: { kind: "sphere", radius: 1.1 }, speed: [0, 0.2], seek: 0.05, lifetime: [0.12, 0.26], size: [0.008, 0.02], align: { kind: "velocity", stretch: 0.035 }, color: [2, 4, 12, 1] } } },
    { at: "draw", until: "hold", node: { kind: "glow", color: [0.03, 0.07, 0.26, 1], size: curve([0, 0], [1, 1.5]) } },
    ...([[0.5, 0.35, 0.25], [-0.45, 0.4, 0.3], [0.2, -0.5, 0.35], [-0.35, -0.3, 0.5]] as [number, number, number][]).map((to, i) => (
      { at: ["draw", 0.05 + i * 0.05] as [string, number], until: "release", node: { kind: "beam" as const, to, width: 0.02, jitter: 0.2, jitterRate: 13, segments: 12, color: [3, 5, 12, 1] as [number, number, number, number], look: { kind: "emissive" as const } } })),
    // Hold: a hot core with branches, a second strand round it, and the air glowing along both.
    { at: "hold", until: "release", node: { kind: "beam", to: END, width: 0.075, jitter: 0.32, jitterRate: 16, segments: 48, forks: 7, color: [3.4, 5.6, 14, 1], look: { kind: "emissive" } } },
    { at: "hold", until: "release", node: { kind: "beam", to: END, width: 0.03, jitter: 0.6, jitterRate: 11, segments: 40, forks: 3, color: [1, 2, 8, 1], look: { kind: "emissive" } } },
    { at: "hold", until: "release", node: { kind: "beam", to: END, width: 1.3, look: { kind: "emissive" }, effect: { color: [0.1, 0.2, 0.6, 1], mask: { texture: ref("base/textures/soft"), channel: "red" }, erosion: 0.35, erosionSoftness: 0.6, noise: { uv: { tile: [3, 1], scroll: [-3, 0.4] } } } } },
    { at: "hold", until: "release", node: { kind: "glow", color: [0.03, 0.07, 0.26, 1], size: curve([0, 1.5], [0.2, 1.9], [0.35, 1.4], [0.6, 1.8], [0.8, 1.3], [1, 1.5]) } },
    { at: "hold", until: "release", offset: [0, 0, 0.5], node: { kind: "light", color: BLUE, distance: 7, intensity: curve([0, 16], [0.15, 26], [0.3, 13], [0.55, 24], [0.75, 12], [0.9, 22], [1, 16]) } },
    // Where it lands: light, a burnt patch, hot metal thrown off, smoke.
    { at: "hold", until: "release", offset: END, node: { kind: "light", color: BLUE, distance: 9, intensity: curve([0, 34], [0.12, 60], [0.3, 28], [0.5, 55], [0.7, 25], [0.85, 48], [1, 34]) } },
    { at: "hold", until: "release", offset: END, node: { kind: "glow", color: [0.05, 0.1, 0.34, 1], size: curve([0, 2.4], [0.15, 3], [0.35, 2.2], [0.55, 2.9], [0.8, 2.2], [1, 2.4]) } },
    { at: "hold", until: "release", offset: END, rotate: [-60, 0, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive" }, rate: 130, maxParticles: 120, shape: { kind: "cone", angleDegrees: 70, radius: 0.05 }, speed: [2, 10], drag: 1.6, gravity: [0, -9.8, 0],
      lifetime: [0.2, 0.8], size: [0.008, 0.024], align: { kind: "velocity", stretch: 0.026 }, collision: { against: "depth", bounce: 0.4 },
      color: [12, 7, 3.5, 1], colorOverLife: [[0, [0.7, 1.2, 3, 1]], [0.3, [1, 0.8, 0.5, 1]], [1, [0.4, 0.1, 0.03, 0]]],
    } } },
    { at: "hold", until: "release", offset: END, node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 16, maxParticles: 30, shape: { kind: "sphere", radius: 0.45 }, speed: [0.3, 1.3], drag: 1, gravity: [0, 0.9, 0], lifetime: [0.8, 1.6], size: [1, 1.8], sizeOverLife: [[0, 0.4], [1, 2]],
      rotation: [0, 360], angularVelocity: [-20, 20], texture: ref("base/textures/dust_smoke"), sheet: { columns: 6, rows: 6, mode: { kind: "life" }, blend: true },
      color: [0.16, 0.16, 0.175, 0.42], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: "hold", until: "release", offset: END, node: { kind: "mesh", faceCamera: true, shape: { kind: "quad" }, size: [2.6, 2.6, 1], spin: [0, 0, 720], scale: curve([0, 0.8], [0.12, 1.1], [0.3, 0.7], [0.5, 1.05], [0.7, 0.65], [0.85, 1], [1, 0.8]),
      effect: { look: { kind: "emissive" }, color: [2.2, 3.8, 10, 1], main: { texture: ref("base/textures/star"), channel: "red" } } } },
    // Arcs that jump from there to the ground, and the patch they burn.
    ...([[1.1, -0.95, 0.3], [-0.8, -0.95, -0.7], [-0.3, -0.95, 1.2]] as [number, number, number][]).map((to, i) => (
      { at: "hold", until: "release", offset: END, node: { kind: "beam" as const, to, width: 0.03, jitter: 0.24, jitterRate: 9 + i * 3, segments: 16, forks: 2, look: { kind: "emissive" as const }, color: [1.6, 3, 10, 1] as [number, number, number, number] } })),
    // Release: one last thin arc, the lights die, the target smokes.
    { at: "release", life: 0.16, node: { kind: "beam", to: END, width: 0.05, jitter: 0.5, jitterRate: 20, segments: 40, forks: 4, look: { kind: "emissive" }, effect: { color: [3, 5, 13, 1], alpha: curve([0, 1], [0.4, 0.2], [0.55, 0.8], [1, 0]) } } },
    { at: "release", life: 0.35, offset: END, node: { kind: "light", color: BLUE, distance: 8, intensity: curve([0, 34], [0.3, 8], [0.4, 20], [1, 0]) } },
    { at: "release", life: 0.12, node: { kind: "glow", color: [0.03, 0.07, 0.26, 1], size: curve([0, 1.5], [1, 0]) } },
    ...([[0.7, -0.95, 0.4], [-0.6, -0.95, -0.2]] as [number, number, number][]).map((to, i) => (
      { at: ["release", 0.14 + i * 0.13] as [string, number], life: 0.13, offset: END, node: { kind: "beam" as const, to, width: 0.022, jitter: 0.2, jitterRate: 20, segments: 14, look: { kind: "emissive" as const }, color: [1.6, 3, 10, 1] as [number, number, number, number] } })),
    { at: "release", life: 0.5, offset: END, node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 14, maxParticles: 12, shape: { kind: "sphere", radius: 0.25 }, speed: [0.2, 0.7], drag: 0.8, gravity: [0, 0.8, 0], lifetime: [1, 1.8], size: [0.9, 1.6], sizeOverLife: [[0, 0.5], [1, 2]], rotation: [0, 360], angularVelocity: [-20, 20],
      texture: ref("base/textures/dust_smoke"), sheet: { columns: 6, rows: 6, mode: { kind: "life" }, blend: true }, color: [0.26, 0.26, 0.28, 0.5], colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
    { at: "release", life: 0.3, node: { kind: "emitter", asset: {
      look: { kind: "medium" }, rate: 26, maxParticles: 12, shape: { kind: "sphere", radius: 0.08 }, speed: [0.1, 0.4], gravity: [0, 0.6, 0], drag: 1, lifetime: [0.6, 1.1], size: [0.25, 0.4], sizeOverLife: [[0, 0.5], [1, 2]],
      rotation: [0, 360], texture: ref("base/textures/dust_smoke"), sheet: { columns: 6, rows: 6, mode: { kind: "life" }, blend: true }, color: [0.4, 0.4, 0.42, 0.35],
      colorOverLife: [[0, [1, 1, 1, 0]], [0.2, [1, 1, 1, 1]], [1, [1, 1, 1, 0]]],
    } } },
  ],
});
