import { file } from '@origingame/engine/author';
import base from '../sparks.particles.ts';
const { texture: _texture, ...particles } = base.value;
export default file.particles({ ...particles,
  align: { kind: 'camera' }, size: [8, 16], round: false,
  speed: [160, 400], drag: 1.8, sizeOverLife: [[0, 1], [0.7, 1], [1, 0]],
});
