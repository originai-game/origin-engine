import { file } from '@origingame/engine/author';
import base from '../../flourish/rays.particles.ts';
export default file.particles({ ...base.value,
  bursts: [{ time: 0, count: 10, cycles: 1, interval: 0 }], size: [20, 40], angularVelocity: [0, 0], heightOverLife: [[0, 2], [0.15, 10], [1, 10]],
});
