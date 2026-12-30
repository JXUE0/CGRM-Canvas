"""Rebuilds the font files embedded in the `cgrm-figure` crate.

    pip install fonttools
    python scripts/build_figure_fonts.py <folder with the original .ttf files>

Originals, from Google Fonts: Host Grotesk Regular, Italic and SemiBold, GFS Neohellenic Regular and Italic.
Only the outlines, widths and kerning of the characters a figure uses are kept. "GFS Neohellenic" is a
Reserved Font Name, so its reduced copies are called "CGRM Math", as the SIL Open Font License requires.
"""
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

OUT = Path(__file__).resolve().parent.parent / "figure" / "fonts"
LATIN = [*range(0x20, 0x7F), *range(0xA0, 0x180), *range(0x2010, 0x2027), 0x2030, 0x2032, 0x2033, 0x2070, *range(0x2074, 0x208A), 0x20AC, 0x2122, 0x2190, 0x2192, 0x2212, 0x221A, 0x221E, 0x2248, 0x2260, 0x2264, 0x2265]
GREEK = [*range(0x391, 0x3CA), 0x3D1, 0x3D5, 0x2126, 0xB5]
FILES = {
    "HostGrotesk-normal-400.ttf": ("text.ttf", None, LATIN),
    "HostGrotesk-normal-600.ttf": ("bold.ttf", None, LATIN),
    # GFS Neohellenic draws an italic "a" exactly like an alpha, so that letter comes from Host Grotesk.
    "HostGrotesk-italic-400.ttf": ("text-italic-a.ttf", None, [ord("a")]),
    "GFSNeohellenic-italic-400.ttf": ("math-italic.ttf", "CGRM Math", LATIN + GREEK),
    "GFSNeohellenic-normal-400.ttf": ("math.ttf", "CGRM Math", LATIN + GREEK),
}


def build(source: Path, target: Path, family: str | None, chars: list[int]) -> None:
    font = TTFont(source, recalcTimestamp=False)
    options = subset.Options(layout_features=["kern"], hinting=False, notdef_outline=False, name_IDs=[0, 1, 2, 3, 4, 5, 6, 13, 14], glyph_names=False)
    cut = subset.Subsetter(options)
    cut.populate(unicodes=chars)
    cut.subset(font)
    if family:
        style = font["name"].getDebugName(2) or "Regular"
        for record in font["name"].names:
            new = {1: family, 3: f"{family} {style}", 4: f"{family} {style}", 6: f"{family}-{style}".replace(" ", "")}.get(record.nameID)
            if new:
                record.string = new
    font.save(target)
    print(target.name, target.stat().st_size, "bytes,", len(font.getBestCmap()), "characters")


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    for name, (target, family, chars) in FILES.items():
        build(folder / name, OUT / target, family, chars)
