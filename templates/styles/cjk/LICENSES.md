# The styles' Chinese companions: licences

The theme type dimensions (`templates/themes/dimensions/type`) name these as
their Chinese fallbacks: Simplified Chinese faces matched to each Latin voice.
The static faces are subsets made with fontTools (`pyftsubset`-equivalent:
GB2312, ASCII, CJK and fullwidth punctuation; the `kern`, `palt`, `halt`,
`liga`, `locl` and `ccmp` features; no hinting). The cook bakes only the CJK
punctuation into the atlas (`*.ttf.ogt`: `runtime true`); every other
character renders from the outlines when a game first shows it. Fusion Pixel
is also the pixel style's Latin face: its import cooks Latin-1 too, on its
12-pixel grid (`pixel 12`). An installed engine pins the two variable fonts
instead of carrying them: the cook installs one in the shared cache when a
game first names it.

| File | Licence | Origin |
|---|---|---|
| `NotoSansSC-Regular.ttf` | SIL OFL 1.1 (`OFL-NotoSansSC.txt`) | Noto Sans SC (google/fonts `ofl/notosanssc`), the variable font at wght 400, subset. Copyright 2014-2021 Adobe, with Reserved Font Name 'Source' |
| `NotoSansSC[wght].ttf` | SIL OFL 1.1 (`OFL-NotoSansSC.txt`) | Noto Sans SC, the variable font (wght 100–900) from google/fonts `ofl/notosanssc`; unmodified and unsubset (the cook subsets it per game). Copyright 2014-2021 Adobe, with Reserved Font Name 'Source' |
| `NotoSerifSC[wght].ttf` | SIL OFL 1.1 (`OFL-NotoSerifSC.txt`) | Noto Serif SC (google/fonts `ofl/notoserifsc`), the variable font (wght 200–900); unmodified and unsubset. Copyright 2012 Google Inc. |
| `ZCOOLKuaiLe-Regular.ttf` | SIL OFL 1.1 (`OFL-ZCOOLKuaiLe.txt`) | ZCOOL KuaiLe (google/fonts `ofl/zcoolkuaile`), subset (the face covers GB2312 level 1). Copyright 2018 The ZCOOL KuaiLe Project Authors |
| `FusionPixel12-zhHans.ttf` | SIL OFL 1.1 (`OFL-FusionPixel.txt`) | Fusion Pixel Font 12px proportional zh_hans (github.com/TakWolf/fusion-pixel-font, release 2026.10.25), subset. Copyright (c) 2022, TakWolf |
