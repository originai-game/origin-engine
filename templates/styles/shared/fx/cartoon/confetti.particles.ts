import { file } from '@origingame/engine/author';
import base from '../confetti.particles.ts';
export default file.particles({ ...base.value,
  size: [12, 20], angularVelocity: [-300, 300],
  heightOverLife: [[0, 0.45], [1, 0.45]], gravity: [0, -420, 0],
});
