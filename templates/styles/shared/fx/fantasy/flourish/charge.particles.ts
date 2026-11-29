import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [8, 12], rotation: [45, 45],
});
