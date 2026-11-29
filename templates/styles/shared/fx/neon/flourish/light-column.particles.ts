import { file } from '@origingame/engine/author';
import base from '../../flourish/light-column.particles.ts';
export default file.particles({ ...base.value,
  size: [60, 60], heightOverLife: [[0, 2], [0.1, 12], [1, 12]], lifetime: [1.3, 1.3],
});
