#!/usr/bin/env python3
"""Draws what makes a card official: assets/ui/rarity/{uncommon,rare}.png.

    python3 tools/make_rarity.py         # needs Pillow

Rarity is told by shape, never by colour alone. A common card is a bare
photocopy. An uncommon one carries a perforated fiscal stamp, a rare one the
wax seal and ribbons of a notary.
"""
from pathlib import Path

from PIL import Image

TARGET = Path(__file__).resolve().parent.parent / "assets/ui/rarity"
SCALE = 6
INK, CREAM = (16, 14, 34), (255, 246, 220)
KEYS = {"K": INK, "W": CREAM, "R": (206, 44, 62), "L": (246, 104, 104), "D": (132, 20, 44),
        "B": (120, 196, 244), "G": (176, 164, 150)}

# The lion of the city, more or less.
LION = """
.........
.RR...R..
RRRR..RR.
RKRR...R.
.RRRRR.R.
..RRRRRR.
.RRRRRRR.
RR.RR.RR.
...R...R.
..RR..RR.
........."""

SEAL = """
......DDDDD......
...DDDLLLLLDDD...
..DLLLRRRRRRRRD..
.DLRRRRRRRRRRRRD.
.DLRRRDDDDDRRRRD.
DLRRRDLLLLLDRRRRD
DLRRDLRRKRRLDRRRD
DLRRDLRKKKRLDRRRD
DLRRDLKKKKKLDRRRD
DLRRDLRRKRRLDRRRD
DLRRDLRKKKRLDRRRD
DRRRRDLLLLLDRRRRD
.DRRRRDDDDDRRRRD.
.DRRRRRRRRRRRRRD.
..DRRRRRRRRRRRD..
...DDDRRRRRDDD...
......DDDDD......"""


def paint(image, art, left, top):
    for y, row in enumerate(art.split()):
        for x, key in enumerate(row):
            if key != ".":
                image.putpixel((left + x, top + y), KEYS[key] + (255,))


def outlined(image):
    """An ink contour, so the shape stands out on any illustration."""
    result = image.copy()
    for x in range(image.width):
        for y in range(image.height):
            if image.getpixel((x, y))[3]:
                continue
            near = ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1))
            if any(0 <= a < image.width and 0 <= b < image.height and image.getpixel((a, b))[3]
                   for a, b in near):
                result.putpixel((x, y), INK + (255,))
    return result


def stamp():
    image = Image.new("RGBA", (21, 25), (0, 0, 0, 0))
    for x in range(1, 20):
        for y in range(1, 24):
            edge = x in (1, 19) or y in (1, 23)
            # Teeth: every other pixel of the rim is torn away.
            if not edge or (x + y) % 2 == 0:
                image.putpixel((x, y), CREAM + (255,))
    for x in range(4, 17):
        for y in range(4, 21):
            if x in (4, 16) or y in (4, 20):
                image.putpixel((x, y), KEYS["B"] + (255,))
    paint(image, LION, 6, 6)
    # Cancelled by a bored official: three wavy lines across the lower corner.
    for line in (15, 18, 21):
        for x in range(2, 19):
            y = line + (1 if x // 3 % 2 else 0)
            if y < 23:
                image.putpixel((x, y), INK + (255,))
    return outlined(image)


def seal():
    image = Image.new("RGBA", (21, 31), (0, 0, 0, 0))
    # Two ribbon tails in the national colours, cut like a swallow's.
    for left, lean in ((4, -1), (11, 1)):
        for y in range(14, 30):
            shift = lean * ((y - 14) // 6)
            for i, key in enumerate("RRWWBB"):
                if y >= 27 and i in ((2, 3) if y == 27 else (1, 2, 3, 4)):
                    continue
                image.putpixel((left + shift + i, y), KEYS[key] + (255,))
    paint(image, SEAL, 2, 1)
    return outlined(image)


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    for name, image in (("uncommon", stamp()), ("rare", seal())):
        size = (image.width * SCALE, image.height * SCALE)
        image.resize(size, Image.NEAREST).save(TARGET / f"{name}.png", optimize=True)


if __name__ == "__main__":
    main()
