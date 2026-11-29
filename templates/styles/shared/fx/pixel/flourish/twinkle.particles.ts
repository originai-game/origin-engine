import { file } from '@origingame/engine/author';
import base from '../../flourish/twinkle.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  round: false, size: [4, 8], rotation: [0, 0], rate: 4, sizeOverLife: [[0, 1], [0.7, 1], [1, 0]],
});
