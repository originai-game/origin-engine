import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/charge-glow.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/pixel/flourish-ring.svg'),
  size: [144, 144], rotation: [0, 0], sizeOverLife: [[0, 1], [1, 0.6]],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.8, [1, 1, 1, 1]], [0.81, [1, 1, 1, 0]]],
});
