import { file } from '@origingame/engine/author';
import base from '../../flourish/light-column.particles.ts';
export default file.particles({ ...base.value,
  size: [180, 180], rotation: [-12, -12], heightOverLife: [[0, 1], [0.15, 4], [1, 4]],
});
