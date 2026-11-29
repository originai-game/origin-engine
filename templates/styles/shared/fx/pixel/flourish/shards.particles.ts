import { file } from '@origingame/engine/author';
import base from '../../flourish/shards.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  round: false, size: [8, 12], rotation: [0, 0], angularVelocity: [0, 0], speed: [180, 400],
});
