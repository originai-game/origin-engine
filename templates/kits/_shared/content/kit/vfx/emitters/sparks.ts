import { file } from "@origingame/engine/author";

// White-hot streaks thrown out of an impact: velocity-stretched, cooling as
// they slow, bouncing off whatever the camera sees. Neutral colour so the
// instance tint carries the hue; exposureWeight keeps them from blowing out
// to white at night while their HDR core still blooms by day.
export default file.particles({
  look: { kind: "emissive", exposureWeight: 0.7 },
  align: { kind: "velocity", stretch: 0.03 },
  bursts: [{ count: 14, time: 0 }],
  collision: { against: "depth", bounce: 0.35, friction: 0.4 },
  color: [1, 1, 1, 1],
  colorOverLife: [
    [0, [10, 9.5, 9, 1]],
    [0.25, [4.5, 4, 3.5, 1]],
    [0.7, [1.6, 1.3, 1, 0.7]],
    [1, [0.5, 0.35, 0.25, 0]],
  ],
  randomColorOverLife: [
    [0, [6, 5.6, 5.2, 1]],
    [0.4, [2, 1.7, 1.4, 0.8]],
    [1, [0.4, 0.3, 0.2, 0]],
  ],
  drag: 2.2,
  duration: 0.05,
  gravity: [0, -9, 0],
  lifetime: [0.18, 0.42],
  looping: false,
  maxParticles: 16,
  rate: 0,
  shape: { kind: "sphere", radius: 0.06, surface: false },
  size: [0.025, 0.05],
  sizeOverLife: [[0, 1], [0.6, 0.8], [1, 0.2]],
  speed: [3.5, 8],
  spread: 180,
});
