import { file, ref } from '@origingame/engine/author';
import base from '../firework.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [16, 30],
  gravity: [0, -100, 0], speed: [100, 250], angularVelocity: [-90, 90],
});
