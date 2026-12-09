import { file } from '@origingame/engine/author';

// The loose crops and props packed into one sheet, a cell each (src/art.ts holds their sizes).
export default file.flipbook({
  align: 'feet', crop: 'each', padding: 1, filter: 'nearest',
  sources: [
    'parsnip_0', 'parsnip_1', 'parsnip_2', 'tomato', 'pumpkin', 'cauliflower',
    'wheat_a', 'wheat_b', 'sunflower', 'bush_a', 'bush_b', 'rock', 'stump',
    'fence_h', 'fence_post', 'lamp', 'crate', 'barrel', 'chest', 'scarecrow',
    'sign', 'mailbox', 'flowers_a', 'flowers_b', 'flowers_c', 'hay', 'well',
  ].map(name => ({ source: `assets/props/${name}.png` })),
});
