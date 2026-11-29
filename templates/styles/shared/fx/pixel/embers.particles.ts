import { file } from '@origingame/engine/author';
import base from '../embers.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  round: false, size: [6, 10], speed: [35, 70], rate: 28,
  sizeOverLife: [[0, 1], [0.8, 1], [1, 0]],
});
