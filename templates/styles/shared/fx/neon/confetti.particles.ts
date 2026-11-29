import { file, ref } from '@origingame/engine/author';
import base from '../confetti.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/glint.png'), size: [7, 12],
  heightOverLife: [[0, 3], [1, 3]], angularVelocity: [0, 0],
  rotation: [0, 0], gravity: [0, -220, 0], speed: [120, 220],
});
