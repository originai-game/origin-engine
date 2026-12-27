# Cuts the two Chinese faces down to what the game draws, under names of its own
# (their licence keeps the original names for the original files):
#   uv run --with fonttools tools/fonts.py <LXGWWenKaiLite-Medium.ttf> <MaShanZheng-Regular.ttf>
# The hand holds GB 2312 whole, which the player may type; the brush only the
# characters of the game's own strings, so run this again when a heading changes.
import pathlib, sys
from fontTools import subset
from fontTools.ttLib import TTFont

root = pathlib.Path(__file__).resolve().parent.parent
latin = {chr(c) for c in range(32, 383)} | set("—–‘’“”…·✓→•")
gb = {bytes([h, l]).decode("gb2312", "ignore") for h in range(0xA1, 0xF8) for l in range(0xA1, 0xFF)} - {""}
said = {c for f in (root / "content/strings").glob("[cg]*.[ez]*.ts") for c in f.read_text()}
for source, name, chars in ((sys.argv[1], "RainHand", latin | gb), (sys.argv[2], "RainBrush", latin | said)):
    font = TTFont(source)
    cut = subset.Subsetter(subset.Options(layout_features=["*"], hinting=False))
    cut.populate(text="".join(chars))
    cut.subset(font)
    for record in list(font["name"].names):
        if record.nameID in (1, 3, 4, 6, 16):
            font["name"].setName(name, record.nameID, record.platformID, record.platEncID, record.langID)
    font.save(root / f"assets/fonts/hand/{name}.ttf")
