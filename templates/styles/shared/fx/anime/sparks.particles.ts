import { file, ref } from '@origingame/engine/author';
import base from '../sparks.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ray.png'), size: [14, 28],
  align: { kind: 'velocity', stretch: 0.12 }, drag: 2.0,
  speed: [220, 620], lifetime: [0.6, 1.2],
});
