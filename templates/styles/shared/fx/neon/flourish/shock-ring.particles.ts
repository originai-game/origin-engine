import { file } from '@origingame/engine/author';
import base from '../../flourish/shock-ring.particles.ts';
export default file.particles({ ...base.value,
  size: [380, 380], lifetime: [0.4, 0.4], sizeOverLife: [[0, 0.2], [0.5, 0.9], [1, 1]],
});
