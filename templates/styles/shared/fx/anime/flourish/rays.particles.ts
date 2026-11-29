import { file } from '@origingame/engine/author';
import base from '../../flourish/rays.particles.ts';
export default file.particles({ ...base.value,
  bursts: [{ time: 0, count: 4, cycles: 1, interval: 0 }], rotation: [30, 55], angularVelocity: [4, 8], size: [18, 28], heightOverLife: [[0, 3], [0.2, 16], [1, 16]],
});
