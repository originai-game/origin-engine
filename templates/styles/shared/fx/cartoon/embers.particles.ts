import { file, ref } from '@origingame/engine/author';
import base from '../embers.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [20, 32],
  angularVelocity: [-80, 80], speed: [45, 90], rate: 28,
});
