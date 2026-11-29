import { file, ref } from '@origingame/engine/author';
import base from '../../flourish/rays.particles.ts';
export default file.particles({ ...base.value,
  texture: ref('@styles/shared/fx/pixel/flourish-rays.svg'),
  bursts: [{ time: 0, count: 1, cycles: 1, interval: 0 }],
  rotation: [0, 0], angularVelocity: [0, 0], size: [224, 224],
  heightOverLife: [[0, 1], [1, 1]], sizeOverLife: [[0, 1], [1, 1]],
  colorOverLife: [[0, [1, 1, 1, 1]], [0.7, [1, 1, 1, 1]], [0.71, [1, 1, 1, 0]]],
});
