import { file } from '@origingame/engine/author';
import base from '../../flourish/wash.particles.ts';
export default file.particles({ ...base.value,
  size: [1000, 1000], heightOverLife: [[0, 0.35], [1, 0.6]], rotation: [20, 20],
});
