import { file, ref } from '@origingame/engine/author';
import base from '../firework.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/shard.png'), size: [9, 18],
  align: { kind: 'velocity', stretch: 0.05 }, drag: 0.8,
  gravity: [0, -100, 0], lifetime: [1.4, 2.1],
});
