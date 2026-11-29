import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/light-column.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/pixel/flourish-rays.svg'),
  size: [224, 224], heightOverLife: [[0, 1], [1, 1]],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.7, [1, 1, 1, 1]], [0.71, [1, 1, 1, 0]]],
});
