#!/usr/bin/env python3
"""Cuts the battle characters out as map standees: assets/ui/pawns/<id>.png.

    python3 tools/make_pawns.py          # needs Pillow

Every standee shares one 192x192 canvas with its feet centred on the bottom
edge, a dark contour and a cream die-cut border, like a cardboard game piece.
Also draws arrow.png, which points at the chosen destination.
Run it again after changing assets/battle/characters. The game
replaces the student's with the one of the chosen look (make_looks.py).
"""
from pathlib import Path

from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "assets/battle/characters"
TARGET = ROOT / "assets/ui/pawns"
CANVAS = 192
BORDER = 7  # cream edge, in canvas pixels
CREAM = (255, 246, 220)
INK = (16, 14, 34)


def grow(mask, radius):
    """Round dilation, so the die-cut edge has no square corners."""
    blurred = mask.filter(ImageFilter.GaussianBlur(radius / 1.6))
    return blurred.point(lambda a: 255 if a > 26 else 0)


def place(art):
    """Size and corner of a figure (cropped to its outline) on the canvas."""
    room = CANVAS - 2 * (BORDER + 3)
    scale = min(room / art.width, room / art.height)
    size = round(art.width * scale), round(art.height * scale)
    # Balance the piece on its feet, not on the middle of an outstretched arm.
    small = art.resize(size, Image.LANCZOS)
    feet = small.getchannel("A").crop((0, small.height * 9 // 10, small.width, small.height)).getbbox()
    left = round(CANVAS / 2 - (feet[0] + feet[2]) / 2)
    margin = BORDER + 3
    left = max(margin, min(left, CANVAS - margin - small.width))
    return small, (left, CANVAS - margin - small.height)


def outline(art):
    return art.getchannel("A").point(lambda a: 255 if a > 90 else 0).getbbox()


def cut(art):
    art = art.convert("RGBA")
    small, corner = place(art.crop(outline(art)))
    layer = Image.new("RGBA", (CANVAS, CANVAS))
    layer.paste(small, corner)
    mask = layer.getchannel("A").point(lambda a: 255 if a > 90 else 0)
    piece = Image.new("RGBA", (CANVAS, CANVAS), INK + (0,))
    piece.paste(INK + (255,), mask=grow(mask, BORDER + 3))
    piece.paste(CREAM + (255,), mask=grow(mask, BORDER))
    piece.alpha_composite(layer)
    return piece


def cut_with_tones(art, tones):
    """The same cut for a picture and its tones (see make_looks.py)."""
    import numpy as np

    box = outline(art)
    small, corner = place(art.crop(box))
    shades = np.asarray(Image.fromarray(tones).crop(box).resize(small.size, Image.BOX)).copy()
    # A pixel on a border belongs to the part that fills most of it.
    shades[shades < shades.max(axis=2, keepdims=True)] = 0
    shades[shades < 24] = 0
    layer = Image.new("RGB", (CANVAS, CANVAS))
    layer.paste(Image.fromarray(shades), corner)
    return cut(art), np.asarray(layer)


# The arrow over the chosen destination: K ink, G gold, H highlight.
ARROW = """
....KKKKK....
....KHGGK....
....KHGGK....
....KHGGK....
KKKKKHGGKKKKK
KHHHHHGGGGGGK
.KHGGGGGGGGK.
..KHGGGGGGK..
...KHGGGGK...
....KHGGK....
.....KGK.....
......K......
""".split()


def arrow():
    colors = {".": INK + (0,), "K": INK + (255,), "G": (255, 190, 38, 255), "H": CREAM + (255,)}
    image = Image.new("RGBA", (len(ARROW[0]), len(ARROW)))
    image.putdata([colors[c] for row in ARROW for c in row])
    return image.resize((image.width * 8, image.height * 8), Image.NEAREST)


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    arrow().save(TARGET / "arrow.png", optimize=True)
    for path in sorted(SOURCE.glob("*.png")):
        if path.stem.endswith(("-poses", "-exhausted")) or path.stem == "jury":
            continue
        cut(Image.open(path)).save(TARGET / path.name, optimize=True)
        print(TARGET / path.name)


if __name__ == "__main__":
    main()
