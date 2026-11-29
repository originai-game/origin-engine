import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge-glow.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/ring.png'), size: [200, 200], rotation: [0, 0],
});
