# Rive import

Rive files converted at cook time into retained UI artboards
([UI](../../../docs/ui.md)). Asset-only: no standalone game.

`assets/` holds nine files from rive-runtime's unit tests
(`tests/unit_tests/assets`, revision `4f864426617a`, MIT, `LICENSE`), of
format 7:

| File | What it exercises |
|---|---|
| `shapetest.riv` | a shape of four cubic vertices on an artboard background; a paint with no colour of its own |
| `two_artboards.riv` | two artboards; checked import settings choose one and set its role, name, fit and align |
| `nested_artboard_opacity.riv` | a nested artboard drawn at its container's opacity |
| `cubic_value_test.riv` | a linear animation over a work area, keyed by cubic ease and value interpolators, played by a one-state machine |
| `custom_image_name.riv` | an embedded 15×15 PNG image, cooked to its own texture |
| `hosted_image_file.riv` | an image hosted on Rive's CDN: a cook error naming the asset |
| `light_switch.riv` | a state machine with a bool input, exercising unsupported-feature diagnostics |
| `hello_world.riv` | a text of one run, "Hello World!", at 60 px in an embedded font: its font cooks with the run's characters |
| `text_style_keyed_font.riv` (7.4) | a style's font keyed from Bodoni to a Twemoji subset that has none of the run's "hi": converted with the keyed font, refused by the cook naming the font and the characters |

Cook import tests read these files with checked settings; cooked UI tests
draw their artboards and text. Install the pinned assets before those tests.
