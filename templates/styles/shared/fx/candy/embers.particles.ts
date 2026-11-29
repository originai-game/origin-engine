import { file, ref } from '@origingame/engine/author';
import base from '../embers.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ring.png'), size: [18, 32],
  speed: [24, 65], rate: 26, gravity: [0, 14, 0],
});
