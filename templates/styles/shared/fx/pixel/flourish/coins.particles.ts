import { file } from '@origingame/engine/author';
import base from '../../flourish/coins.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  round: false, size: [10, 14], rotation: [0, 0], heightOverLife: [[0, 1], [1, 1]],
});
