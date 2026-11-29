import { file, ref } from '@origingame/engine/author';
import base from '../embers.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [16, 28],
  rate: 26, gravity: [0, 16, 0], speed: [24, 62], lifetime: [1.2, 1.9],
});
