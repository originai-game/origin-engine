# gnm

The human model `file.model`'s human item is shaped from: GNM Body, the v4.0
preview, and its OpenXR head's named expressions, from
https://github.com/google/GNM, Copyright Google LLC, under the Apache License
2.0. The tongue is adapted from work by Salvador Medina under the MIT License
(GNM names neither repository nor version; the closest match of that year is
https://github.com/salmedina/SpeechDrivenTongueAnimation, last changed at
`c578efe92d1ef2e2c5f89dcf2817d0592fea2741`). Both texts are in `LICENSE`, as
GNM's commit `69a73d4e70c0daacdb2af9e71cc8e52260868781` has them.

The data is not in this repository: `packages/engine/human.json` pins the pack
a cook downloads, and names the files it was made from. Changed: modes and
expressions the engine does not use are left out, the rest is quantised in
steps of 0.01 mm, and the named face `mei` is this project's own: GNM's head
fitted to generated pictures of a woman who does not exist. A text prompt
made the first (gpt-image-2.6-sunburst, the generator's default), that picture
alone the views round her, and gemini-nano-banana-3 their enlargements. GNM's
own predictors and head model, which Google learned from scans of people, are
the only other face data in the fit.
The skin's layers, `skin_melanin`, `skin_blood`, `skin_shade` and
`skin_relief`, are this project's own too: taken from the same pictures laid
over the head, with her tone, brows, hair and moles removed.
`crates/og-cook/src/cook/formats/human_model.rs` describes the pack's layout.
