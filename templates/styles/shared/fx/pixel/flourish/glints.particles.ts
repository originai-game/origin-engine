import { file } from '@origingame/engine/author';
import base from '../../flourish/glints.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  round: false, size: [6, 10], rotation: [0, 0], angularVelocity: [0, 0], sizeOverLife: [[0, 1], [0.7, 1], [1, 0]], speed: [140, 340],
});
