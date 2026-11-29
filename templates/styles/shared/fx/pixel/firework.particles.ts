import { file } from '@origingame/engine/author';
import base from '../firework.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  round: false, size: [6, 12], speed: [130, 280], drag: 0.9,
  sizeOverLife: [[0, 1], [0.75, 1], [1, 0]],
});
