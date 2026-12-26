#!/usr/bin/env python3
"""Draws the map's place badges: assets/ui/places/<kind>.png.

    python3 tools/make_badges.py         # needs Pillow

Each badge is a pin with its tip on the bottom edge: an ink contour, a cream
die-cut edge like the pawns, a colour per kind of place and a 13x13 icon.
W cream, Y yellow, K ink, D the badge colour darkened, R red, B blue.

Stores add a small round tag to the badge: a card to buy or to get rid of.
Hospitals add the H of their road sign.
"""
from pathlib import Path

from PIL import Image

TARGET = Path(__file__).resolve().parent.parent / "assets/ui/places"
INK, CREAM = (16, 14, 34), (255, 246, 220)
PALETTE = {"W": CREAM, "Y": (255, 200, 50), "K": INK, "R": (226, 62, 74), "B": (120, 205, 255)}
WIDTH, HEIGHT, SCALE = 23, 28, 6

BADGES = {
    "bar": ((139, 70, 190), """
.............
..WWWWWWW....
.WWWWWWWWW...
.WWWWWWWWW...
.KYYWYYWYKKK.
.KYYWYYWYK.K.
.KYYWYYWYK.K.
.KYYWYYWYK.K.
.KYYWYYWYKKK.
.KYYWYYWYK...
.KYYYYYYYK...
.KKKKKKKKK...
............."""),
    "restaurant": ((226, 104, 38), """
.............
..W.W.W..WW..
..W.W.W.WWW..
..W.W.W.WWW..
..W.W.W.WWW..
..WWWWW.WWW..
...WWW..WWW..
....W....WW..
....W....W...
....W....W...
....W....W...
....W....W...
............."""),
    "job": ((52, 108, 150), """
.............
....KKKKK....
....K...K....
.KKKKKKKKKKK.
.KWWWWWWWWWK.
.KWWWWWWWWWK.
.KWWWWYWWWWK.
.KKKKKYKKKKK.
.KWWWWYWWWWK.
.KWWWWWWWWWK.
.KWWWWWWWWWK.
.KKKKKKKKKKK.
............."""),
    "university": ((38, 98, 214), """
.............
......W......
....WWWWW....
..WWWWWWWWW..
WWWWWWWWWWWWW
..WWWWWWWWWY.
...DWWWWWD.Y.
...WDDWDDW.Y.
...WWWDWWW.Y.
...WWWWWWWYYY
....WWWWW.YYY
...........Y.
............."""),
    "residence": ((20, 142, 140), """
.............
......W......
.....WWW.....
....WWWWW....
...WWWWWWW...
..WWWWWWWWW..
.WWWWWWWWWWW.
..WYYWWWYYW..
..WYYWWWYYW..
..WWWWKWWWW..
..WWWKKKWWW..
..WWWKKKWWW..
............."""),
    "cheap_residence": ((16, 104, 104), """
.............
.............
.W...........
.W...........
.W.WW........
.WWWWWYYYYYY.
.WWWWYYYYYYY.
.WYYYYYYYYYY.
.WWWWWWWWWWW.
.W.........W.
.W.........W.
.............
............."""),
    "friend": ((40, 150, 76), """
.............
..RRR...RRR..
.RRRRR.RRRRR.
.RWRRRRRRRRR.
.RWRRRRRRRRR.
.RRRRRRRRRRR.
..RRRRRRRRR..
...RRRRRRR...
....RRRRR....
.....RRR.....
......R......
.............
............."""),
    "hub": ((64, 74, 148), """
......K......
....KKKKK....
..WWWWWWWWW..
..WBBBWBBBW..
..WBBBWBBBW..
..WBBBWBBBW..
..WWWWWWWWW..
..WRRRRRRRW..
..WYWWWWWYW..
..WWWWWWWWW..
...K.....K...
..KK.....KK..
............."""),
    "bridge": ((190, 48, 56), """
.............
.............
.W.W.W.W.W.W.
WWWWWWWWWWWWW
WWWWWWWWWWWWW
WWW..WWW..WWW
WW....W....WW
WW....W....WW
WW....W....WW
WW....W....WW
BBBBBBBBBBBBB
.BB.BBB.BBB..
............."""),
    "abandoned": ((108, 92, 80), """
.............
......W......
.....WWW.....
....WWWDW....
...WWWWWDW...
..WWWWWWWWW..
.WYYWWWWWYYW.
..WWYYWYYWW..
..WWWWYWWWW..
..WWYYWYYWW..
..YYWWWWWYY..
..WWWDDDWWW..
............."""),
    "street": ((92, 96, 112), """
.............
.............
......W......
.....WWW.....
....WWWWW....
...WWWWWWW...
..WWWWWWWWW..
...WWWWWWW...
....WWWWW....
.....WWW.....
......W......
.............
............."""),
    "unknown": ((44, 48, 70), """
.............
....WWWWW....
...WWWWWWW...
...WW...WW...
........WW...
.......WWW...
......WWW....
......WW.....
......WW.....
.............
......WW.....
......WW.....
............."""),
    "home": ((228, 160, 20), """
.............
......W......
.....WWW.....
....WWWWW....
...WWWWWWW...
..WWWWWWWWW..
.WWWWWWWWWWW.
..WRRWWWRRW..
..WRRRRRRRW..
..WWRRRRRWW..
..WWWRRRWWW..
..WWWWRWWWW..
............."""),
    "goal": ((214, 36, 84), """
.............
......Y......
......Y......
.....YYY.....
.....YYY.....
.YYYYYYYYYYY.
..YYYYYYYYY..
...YYYYYYY...
...YYYYYYY...
..YYYYYYYYY..
..YYYY.YYYY..
..YY.....YY..
............."""),
}


TAGS = {
    "store_buy": ((236, 150, 24), """
.WWWWWWW.
.WWWWWWW.
.WWWKWWW.
.WWWKWWW.
.WKKKKKW.
.WWWKWWW.
.WWWKWWW.
.WWWWWWW.
.WWWWWWW."""),
    "store_remove": ((28, 132, 148), """
.WWWWWWW.
.WWWWWWW.
.WWWWWWW.
.WWWWWWW.
.WKKKKKW.
.WKKKKKW.
.WWWWWWW.
.WWWWWWW.
.WWWWWWW."""),
    "clothes": ((150, 60, 140), """
.........
.WW...WW.
WWWW.WWWW
WWWWWWWWW
W.WWWWW.W
..WWWWW..
..WWWWW..
..WWWWW..
..WWWWW.."""),
    "hospital": ((36, 92, 176), """
.........
.WW...WW.
.WW...WW.
.WW...WW.
.WWWWWWW.
.WWWWWWW.
.WW...WW.
.WW...WW.
.WW...WW."""),
}


def shape():
    """Pixels of the coloured pin: a chunky circle with a tip."""
    centre = (WIDTH - 1) / 2
    disc = {(x, y) for x in range(WIDTH) for y in range(HEIGHT)
            if (x - centre) ** 2 + (y - centre) ** 2 <= 9.2 ** 2}
    tip = {(x, y) for y in range(18, HEIGHT - 2) for x in range(WIDTH)
           if abs(x - centre) <= (HEIGHT - 3 - y) * 0.95}
    return disc | tip


def grow(pixels):
    return pixels | {(x + dx, y + dy) for x, y in pixels for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))}


def badge(color, icon):
    dark = tuple(c * 62 // 100 for c in color)
    light = tuple(min(255, c * 5 // 4 + 24) for c in color)
    image = Image.new("RGBA", (WIDTH + 2, HEIGHT + 1), INK + (0,))
    body = shape()
    edge = grow(body)
    for pixels, paint in ((grow(edge), INK), (edge, CREAM), (body, color)):
        for x, y in pixels:
            if 0 <= x + 1 < image.width and 0 <= y + 1 < image.height:
                image.putpixel((x + 1, y + 1), paint + (255,))
    for x, y in body:
        # Lit from the upper left, like the cards.
        if (x - 1, y - 1) not in body:
            image.putpixel((x + 1, y + 1), light + (255,))
        elif (x + 1, y + 1) not in body or y > 19:
            image.putpixel((x + 1, y + 1), dark + (255,))
    for y, row in enumerate(icon.split()):
        assert len(row) == 13, row
        for x, key in enumerate(row):
            if key != ".":
                image.putpixel((x + 6, y + 6), (dark if key == "D" else PALETTE[key]) + (255,))
    return image.resize((image.width * SCALE, image.height * SCALE), Image.NEAREST)


def tag(color, icon):
    size = 19
    image = Image.new("RGBA", (size, size), INK + (0,))
    centre = (size - 1) / 2
    for radius, paint in ((9.4, INK), (8.4, CREAM), (7.4, color)):
        for x in range(size):
            for y in range(size):
                if (x - centre) ** 2 + (y - centre) ** 2 <= radius ** 2:
                    image.putpixel((x, y), paint + (255,))
    for y, row in enumerate(icon.split()):
        for x, key in enumerate(row):
            if key != ".":
                image.putpixel((x + 5, y + 5), PALETTE[key] + (255,))
    return image.resize((size * SCALE, size * SCALE), Image.NEAREST)


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    for kind, (color, icon) in BADGES.items():
        badge(color, icon).save(TARGET / f"{kind}.png", optimize=True)
    for name, (color, icon) in TAGS.items():
        tag(color, icon).save(TARGET / f"{name}.png", optimize=True)


if __name__ == "__main__":
    main()
