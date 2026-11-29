import { file } from '@origingame/engine/author';
import base from '../../flourish/coins.particles.ts';
export default file.particles({ ...base.value,
  size: [24, 32], heightOverLife: [[0, 1], [0.3, 0.6], [0.6, 1], [1, 0.6]],
});
