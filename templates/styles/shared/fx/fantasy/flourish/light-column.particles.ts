import { file } from '@origingame/engine/author';
import base from '../../flourish/light-column.particles.ts';
export default file.particles({ ...base.value,
  size: [120, 120], heightOverLife: [[0, 0.6], [0.3, 6], [1, 6]], lifetime: [2.4, 2.4],
});
