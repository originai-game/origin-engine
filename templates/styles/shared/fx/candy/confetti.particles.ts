import { file, ref } from '@origingame/engine/author';
import base from '../confetti.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [16, 30],
  heightOverLife: [[0, 1], [1, 1]], gravity: [0, -260, 0],
  angularVelocity: [-160, 160], lifetime: [2.2, 3.2],
});
