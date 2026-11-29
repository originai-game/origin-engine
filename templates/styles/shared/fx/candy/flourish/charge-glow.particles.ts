import { file } from '@origingame/engine/author';
import base from '../../flourish/charge-glow.particles.ts';
export default file.particles({ ...base.value,
  size: [260, 260], sizeOverLife: [[0, 0.2], [0.7, 0.7], [1, 1]],
});
