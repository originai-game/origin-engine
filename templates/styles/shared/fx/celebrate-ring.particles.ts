import { file, ref } from '@origingame/engine/author';

export default file.particles({
  bursts: [{ time: 0, count: 1, cycles: 1, interval: 0 }],
  duration: 0.1, looping: false, maxParticles: 2, rate: 0,
  shape: { kind: 'point' }, lifetime: [0.55, 0.55], speed: [0, 0],
  size: [620, 620], sizeOverLife: [[0, 0.18], [0.5, 0.75], [1, 1]],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.3, [1, 1, 1, 0.9]], [1, [1, 1, 1, 0]]],
  texture: ref('@styles/shared/fx/ring.png'),
  look: { kind: 'emissive' },
});
