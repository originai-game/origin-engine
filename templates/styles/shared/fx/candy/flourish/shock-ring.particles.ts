import { file } from '@origingame/engine/author';
import base from '../../flourish/shock-ring.particles.ts';
export default file.particles({ ...base.value,
  size: [340, 340], lifetime: [0.85, 0.85], sizeOverLife: [[0, 0.2], [0.45, 0.9], [0.65, 0.8], [1, 1.1]],
});
