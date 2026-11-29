import { file, ref } from '@origingame/engine/author';
import base from '../firework.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [14, 26],
  drag: 0.9, speed: [140, 340], gravity: [0, -40, 0],
  bursts: [{ time: 0, count: 112, cycles: 1, interval: 0 }],
});
