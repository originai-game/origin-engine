import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/flash.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/pixel/flourish-ring.svg'),
  size: [128, 128], rotation: [0, 0], lifetime: [0.2, 0.2], sizeOverLife: [[0, 0.8], [1, 1]],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.8, [1, 1, 1, 1]], [0.81, [1, 1, 1, 0]]],
});
