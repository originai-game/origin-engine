# Font packs: licences

Made by the original Python generator (now `bun make-packs.ts`) from google/fonts: each a Noto face at Regular (wght
400, wdth 100), every layout feature kept, no hinting. Copyright The Noto
Project Authors; the CJK faces Copyright 2014-2021 Adobe, with Reserved Font
Name 'Source'. The emoji face is Noto Color Emoji's COLRv1 build from
googlefonts/noto-emoji, Copyright 2013 Google LLC. Each pack carries its licence file, which `og add font` and
`og create --lang` install with it.

A pack's `<language>.hyph` files are hyphenation dictionaries for CSS
`hyphens: auto`: hyph-utf8's TeX patterns as compiled by hypher 0.1.8
(crates.io `hypher`, MIT or Apache-2.0, `LICENSE-hypher.txt`; the patterns
are under their own permissive licences, LPPL, MPL, MIT or BSD-3, listed in
hypher's `patterns/`; Slovak's are GPL alone and left out). The cook ships one only for a locale the game has
and only when its documents declare `hyphens: auto`.

| File | Languages | Holds | Licence | Source |
|---|---|---|---|---|
| `latin/NotoSans-Latin.ttf` | en, es, fr, de, it, pt, nl, sv, da, no, nb, nn, fi, is, pl, cs, sk, sl, hr, bs, ro, hu, tr, az, vi, id, ms, tl, fil, sw, et, lv, lt, sq, mt, ga, cy, eu, ca, gl, af, ha, yo, ig, zu, xh, uz, tk, la, eo | 1,040 characters, 125,928 bytes | SIL OFL 1.1 (`OFL-notosans.txt`) | google/fonts `ofl/notosans/NotoSans[wdth,wght].ttf` |
| `cyrillic-greek/NotoSans-CyrillicGreek.ttf` | ru, uk, be, bg, sr, mk, kk, ky, mn, tg, el | 658 characters, 91,692 bytes | SIL OFL 1.1 (`OFL-notosans.txt`) | google/fonts `ofl/notosans/NotoSans[wdth,wght].ttf` |
| `arabic/NotoSansArabic-Regular.ttf` | ar, fa, ur, ps, sd, ug, ckb | 1,561 characters, 176,436 bytes | SIL OFL 1.1 (`OFL-notosansarabic.txt`) | google/fonts `ofl/notosansarabic/NotoSansArabic[wdth,wght].ttf` |
| `hebrew/NotoSansHebrew-Regular.ttf` | he, iw, yi | 464 characters, 44,344 bytes | SIL OFL 1.1 (`OFL-notosanshebrew.txt`) | google/fonts `ofl/notosanshebrew/NotoSansHebrew[wdth,wght].ttf` |
| `devanagari/NotoSansDevanagari-Regular.ttf` | hi, mr, ne, sa | 551 characters, 201,236 bytes | SIL OFL 1.1 (`OFL-notosansdevanagari.txt`) | google/fonts `ofl/notosansdevanagari/NotoSansDevanagari[wdth,wght].ttf` |
| `thai/NotoSansThai-Regular.ttf` | th | 426 characters, 43,836 bytes | SIL OFL 1.1 (`OFL-notosansthai.txt`) | google/fonts `ofl/notosansthai/NotoSansThai[wdth,wght].ttf` |
| `japanese/NotoSansJP-Regular.ttf` | ja | 3,541 characters, 1,347,888 bytes | SIL OFL 1.1 (`OFL-notosansjp.txt`) | google/fonts `ofl/notosansjp/NotoSansJP[wght].ttf` |
| `korean/NotoSansKR-Regular.ttf` | ko | 3,355 characters, 742,336 bytes | SIL OFL 1.1 (`OFL-notosanskr.txt`) | google/fonts `ofl/notosanskr/NotoSansKR[wght].ttf` |
| `chinese-traditional/NotoSansTC-Regular.ttf` | zh-Hant, zh-TW, zh-HK, zh-MO | 5,952 characters, 2,038,800 bytes | SIL OFL 1.1 (`OFL-notosanstc.txt`) | google/fonts `ofl/notosanstc/NotoSansTC[wght].ttf` |
| `chinese-simplified/NotoSansSC-Regular.ttf` | zh, zh-Hans, zh-CN, zh-SG | 7,497 characters, 2,434,928 bytes | SIL OFL 1.1 (`OFL-notosanssc.txt`) | google/fonts `ofl/notosanssc/NotoSansSC[wght].ttf` |
| `emoji/Noto-COLRv1.ttf` | any (emoji) | 1,508 characters, 5,052,748 bytes | SIL OFL 1.1 (`OFL-notoemoji.txt`) | googlefonts/noto-emoji `2D/fonts/Noto-COLRv1.ttf` |
