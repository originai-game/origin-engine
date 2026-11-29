import { file } from '@origingame/engine/author';
import base from '../../flourish/rays.particles.ts';
export default file.particles({ ...base.value,
  bursts: [{ time: 0, count: 4, cycles: 1, interval: 0 }], size: [8, 14], angularVelocity: [0, 0], heightOverLife: [[0, 6], [0.1, 34], [1, 34]], lifetime: [1.3, 1.6],
});
