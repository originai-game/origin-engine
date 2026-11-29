import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/shock-ring.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/pixel/flourish-ring.svg'),
  size: [160, 160], rotation: [0, 0], lifetime: [0.45, 0.45],
});
