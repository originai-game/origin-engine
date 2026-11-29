import { file } from '@origingame/engine/author';
import base from '../../flourish/wash.particles.ts';
export default file.particles({ ...base.value,
  size: [900, 900], heightOverLife: [[0, 0.25], [1, 0.25]], lifetime: [0.3, 0.3],
});
