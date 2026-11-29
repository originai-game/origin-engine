import { file } from '@origingame/engine/author';
import base from '../confetti.particles.ts';
export default file.particles({ ...base.value,
  size: [8, 12], round: false, angularVelocity: [0, 0], rotation: [0, 0],
  heightOverLife: [[0, 1], [1, 1]], gravity: [0, -320, 0],
});
