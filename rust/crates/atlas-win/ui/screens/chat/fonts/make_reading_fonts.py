"""Makes "Atlas Reading": Newsreader with the reply's line spacing built in.

Why: Atlas's replies are Newsreader at 17 px with lines 1.6 apart (style.css `.reply`, `--lead-read`). Slint's
`StyledText` (the element that draws bold, italics, inline code and links) has no line-height property: it spaces
lines by the font's own "natural" line height, which for Newsreader is exactly 1.0 em (ascent 1470 + descent 530 on a
2000-unit em, no line gap). Replies would read cramped. So this script copies the three faces a reply uses and sets
their line gap to 0.6 em; Slint's text layout (parley) then gives every line 1.6 em, split half above and half below
the letters as CSS does. The glyphs are untouched.

The terminal's lines are the same story in Geist Mono (13 px, lines 1.55 apart in hud.css `.hud-term-out`; its natural
height is 1.3 em): "Atlas Reading Mono" is Geist Mono with that spacing.

The copies are renamed "Atlas Reading", as the SIL Open Font License asks of modified fonts, and keep that licence.
The semibold face is declared as weight 700 so that **bold** in a reply (which asks for 700) picks it exactly instead
of having Skia thicken it further: the Electron app draws `strong` at 600.

Run from this folder: python3 make_reading_fonts.py (needs fontTools). Inputs: ../../../fonts/newsreader_*.ttf.
"""

from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SRC = HERE.parents[2] / "fonts"
FACES = [
    # (source, output, family, subfamily, weight class, italic, line height in em)
    ("newsreader_regular.ttf", "atlas_reading_regular.ttf", "Atlas Reading", "Regular", 400, False, 1.6),
    ("newsreader_italic.ttf", "atlas_reading_italic.ttf", "Atlas Reading", "Italic", 400, True, 1.6),
    ("newsreader_semibold.ttf", "atlas_reading_bold.ttf", "Atlas Reading", "Bold", 700, False, 1.6),
    ("geist_mono.ttf", "atlas_reading_mono.ttf", "Atlas Reading Mono", "Regular", 400, False, 1.55),
]


def main() -> None:
    for src, out, family, sub, weight, italic, lead in FACES:
        font = TTFont(SRC / src)
        upm = font["head"].unitsPerEm
        hhea, os2 = font["hhea"], font["OS/2"]
        gap = round(upm * lead) - (hhea.ascent - hhea.descent)
        hhea.lineGap = gap
        os2.sTypoLineGap = gap
        os2.usWeightClass = weight
        # fsSelection: bit 0 italic, bit 5 bold, bit 6 regular, bit 7 use typo metrics (kept)
        sel = os2.fsSelection & ~0b1100001
        sel |= 1 if italic else 0
        sel |= 1 << 5 if weight >= 700 else 0
        sel |= 1 << 6 if (not italic and weight < 700) else 0
        os2.fsSelection = sel
        font["head"].macStyle = (1 if weight >= 700 else 0) | (2 if italic else 0)
        names = font["name"]
        ps = family.replace(" ", "") + "-" + sub
        for rec in list(names.names):
            if rec.nameID in (1, 16):
                names.setName(family, rec.nameID, rec.platformID, rec.platEncID, rec.langID)
            elif rec.nameID in (2, 17):
                names.setName(sub, rec.nameID, rec.platformID, rec.platEncID, rec.langID)
            elif rec.nameID == 4:
                names.setName(f"{family} {sub}", rec.nameID, rec.platformID, rec.platEncID, rec.langID)
            elif rec.nameID == 6:
                names.setName(ps, rec.nameID, rec.platformID, rec.platEncID, rec.langID)
            elif rec.nameID == 3:
                names.setName(f"{ps};Atlas", rec.nameID, rec.platformID, rec.platEncID, rec.langID)
        font.save(HERE / out)
        print(f"{out}: line gap {gap} of {upm} (lines {lead} em apart), weight {weight}")


if __name__ == "__main__":
    main()
