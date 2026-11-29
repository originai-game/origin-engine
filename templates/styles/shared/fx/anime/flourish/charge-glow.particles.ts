import { file } from '@origingame/engine/author';
import base from '../../flourish/charge-glow.particles.ts';
export default file.particles({ ...base.value,
  size: [200, 200], rotation: [30, 30], heightOverLife: [[0, 0.2], [1, 1.8]],
});
