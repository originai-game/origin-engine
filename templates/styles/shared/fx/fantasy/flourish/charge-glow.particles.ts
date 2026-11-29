import { file } from '@origingame/engine/author';
import base from '../../flourish/charge-glow.particles.ts';
export default file.particles({ ...base.value,
  size: [300, 300], sizeOverLife: [[0, 0.2], [1, 0.75]],
});
