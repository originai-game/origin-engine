// The screens the captures take, one per screen and locale: each is set up
// at time 0 (WebGPU captures replay only time-zero setup) and shot at 1.5 s,
// once its entrance motion has settled. project.ts declares them;
// tests/ui.og.ts checks that each one's text fits.
export const SCREENS: Record<string, string> = {
  "title": "0:shell_show:title;1.5:screenshot",
  "menu": "0:shell_show:menu;1.5:screenshot",
  "play": "0:play;1.5:screenshot",
  "dialogue": "0:play:dialogue;1.5:screenshot",
  "inventory": "0:play:bag;1.5:screenshot",
  "shop": "0:play:shop;1.5:screenshot",
  "pause": "0:play:pause;1.5:screenshot",
  "settings": "0:shell_show:settings;1.5:screenshot",
  "controls": "0:shell_show:controls;1.5:screenshot",
  "restyled": "0:style:tactical:azure;0:play:shop;1.5:screenshot",
  "restyled-settings": "0:style:tactical:azure;0:shell_show:settings;0:settings_page:display;1.5:screenshot",
  "title-zh": "0:lang:zh;0:shell_show:title;1.5:screenshot",
  "menu-zh": "0:lang:zh;0:shell_show:menu;1.5:screenshot",
  "play-zh": "0:lang:zh;0:play;1.5:screenshot",
  "dialogue-zh": "0:lang:zh;0:play:dialogue;1.5:screenshot",
  "inventory-zh": "0:lang:zh;0:play:bag;1.5:screenshot",
  "shop-zh": "0:lang:zh;0:play:shop;1.5:screenshot",
  "pause-zh": "0:lang:zh;0:play:pause;1.5:screenshot",
  "settings-zh": "0:lang:zh;0:shell_show:settings;1.5:screenshot",
  "controls-zh": "0:lang:zh;0:shell_show:controls;1.5:screenshot",
  "restyled-zh": "0:lang:zh;0:style:tactical:azure;0:play:shop;1.5:screenshot",
  "restyled-settings-zh": "0:lang:zh;0:style:tactical:azure;0:shell_show:settings;0:settings_page:display;1.5:screenshot",
};
