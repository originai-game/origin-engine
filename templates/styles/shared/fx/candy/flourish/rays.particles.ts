import { file } from '@origingame/engine/author';
import base from '../../flourish/rays.particles.ts';
export default file.particles({ ...base.value,
  bursts: [{ time: 0, count: 8, cycles: 1, interval: 0 }], angularVelocity: [10, 18], size: [28, 36], heightOverLife: [[0, 2], [0.3, 8], [1, 8]],
});
