import { file } from '@origingame/engine/author';
import base from '../../flourish/rays.particles.ts';
export default file.particles({ ...base.value,
  bursts: [{ time: 0, count: 8, cycles: 1, interval: 0 }], size: [18, 28], angularVelocity: [6, 12], heightOverLife: [[0, 3], [0.3, 14], [1, 14]], lifetime: [2.2, 2.6],
});
