import { file, ref } from '@origingame/engine/author';

export default file.import({ kind: 'model', source: 'assets/anim/tripo/standing_relax.glb', animation: { rig: ref('base/anim/tripo/rig') } });
