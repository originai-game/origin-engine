import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/wash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/pixel/flourish-ring.svg'),
  size: [144, 144], rotation: [0, 0], lifetime: [0.18, 0.18],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.5, [1, 1, 1, 1]], [0.51, [1, 1, 1, 0]]],
});
