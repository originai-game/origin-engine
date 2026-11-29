import { file, ref } from '@origingame/engine/author';
import base from '../sparks.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), align: { kind: 'camera' },
  size: [18, 34], angularVelocity: [-140, 140],
  speed: [130, 420], drag: 1.5, lifetime: [1.1, 1.8],
});
