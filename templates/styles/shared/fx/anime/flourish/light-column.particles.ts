import { file } from '@origingame/engine/author';
import base from '../../flourish/light-column.particles.ts';
export default file.particles({ ...base.value,
  size: [100, 100], rotation: [24, 24], heightOverLife: [[0, 0.4], [0.2, 6], [1, 6]],
});
