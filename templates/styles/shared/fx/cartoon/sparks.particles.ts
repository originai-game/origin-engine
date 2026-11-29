import { file, ref } from '@origingame/engine/author';
import base from '../sparks.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), align: { kind: 'camera' },
  size: [18, 32], angularVelocity: [-240, 240], drag: 1.6,
  speed: [160, 480], lifetime: [0.9, 1.5],
});
