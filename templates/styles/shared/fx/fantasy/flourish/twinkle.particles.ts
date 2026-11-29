import { file } from '@origingame/engine/author';
import base from '../../flourish/twinkle.particles.ts';
export default file.particles({ ...base.value,
  size: [8, 14], rate: 3, lifetime: [1, 1.4],
});
