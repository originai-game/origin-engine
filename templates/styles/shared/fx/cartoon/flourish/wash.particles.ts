import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/wash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/sparkle.png'), size: [800, 800], rotation: [15, 15],
});
