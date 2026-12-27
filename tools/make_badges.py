#!/usr/bin/env python3
"""Draws the map's place badges: assets/ui/places/<kind>.png.

    python3 tools/make_badges.py         # needs Pillow, NumPy and SciPy

Each badge is a smooth pin with its tip on the bottom edge: an ink contour, a
cream die-cut edge like the pawns, a colour per kind of place and an icon.
Stores add a small round tag to the badge: a card to buy or to get rid of, a
shirt, or the H of a hospital's road sign.

The icons come from two drawn sheets of nine, art/places/sheet-1.png and
sheet-2.png (ICONS.md explains how to make them), or from a single
art/places/<kind>.png, which wins. Until one is drawn, the 13x13 icon below
stands in: W cream, Y yellow, K ink, D the badge colour darkened, R red, B blue.

It also writes target/places.png: every badge large, and at its size in the game.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "assets/ui/places"
DRAWINGS = ROOT / "art/places"
INK, CREAM = (16, 14, 34), (255, 246, 220)
PALETTE = {"W": CREAM, "Y": (255, 200, 50), "K": INK, "R": (226, 62, 74), "B": (120, 205, 255)}
# Pixels per unit in the finished picture, and how much finer it is drawn.
SCALE, FINE = 12, 4
# In units. The game stretches a badge to 25x29 and a tag to 19x19.
PIN, TAG = (25, 29), (19, 19)
# The icon's square inside the round part.
PIN_ICON, TAG_ICON = 14.5, 9.5
# Left to right, top to bottom, as ICONS.md asks for them.
SHEETS = {
    "sheet-1": ["bar", "restaurant", "job", "university", "residence", "cheap_residence",
                "friend", "hub", "bridge"],
    "sheet-2": ["abandoned", "street", "unknown", "home", "goal", "store_buy",
                "store_remove", "clothes", "hospital"],
}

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


def blank(size):
    image = Image.new("L", tuple(n * SCALE * FINE for n in size))
    return image, ImageDraw.Draw(image)


def pin():
    """A circle with a tip, in units: the middle of the circle is 12.5, 12.5."""
    image, draw = blank(PIN)
    u = SCALE * FINE
    draw.ellipse([(12.5 - 9.6) * u, (12.5 - 9.6) * u, (12.5 + 9.6) * u, (12.5 + 9.6) * u], fill=255)
    draw.polygon([(4.6 * u, 18 * u), (20.4 * u, 18 * u), (12.5 * u, 26.2 * u)], fill=255)
    return np.asarray(image) > 0


def disc():
    image, draw = blank(TAG)
    u = SCALE * FINE
    draw.ellipse([(9.5 - 7.1) * u, (9.5 - 7.1) * u, (9.5 + 7.1) * u, (9.5 + 7.1) * u], fill=255)
    return np.asarray(image) > 0


def plate(body, color, icon, middle, room):
    """The coloured shape with its two edges, lit from the upper left like the cards."""
    u = SCALE * FINE
    away = ndimage.distance_transform_edt(~body) / u
    out = np.zeros(body.shape + (4,), "uint8")
    out[..., :3] = INK
    dark = tuple(c * 66 // 100 for c in color)
    light = tuple(min(255, c * 9 // 8 + 20) for c in color)
    shift = lambda by: ndimage.shift(body, (by * u, by * u), order=0, cval=False)
    for where, paint in (
        (away <= 2.1, INK), (away <= 1.1, CREAM), (body, color),
        (body & ~shift(0.9), light), (body & ~shift(-1.5), dark),
    ):
        out[where] = paint + (255,)
    picture = Image.fromarray(shrink(out))
    side = round(room * SCALE)
    icon = fit(icon, side)
    corner = (round(middle[0] * SCALE - icon.width / 2), round(middle[1] * SCALE - icon.height / 2))
    picture.alpha_composite(icon, corner)
    return picture


def shrink(rgba):
    """To the finished size. Clear pixels lend no colour to the edge."""
    h, w = rgba.shape[0] // FINE, rgba.shape[1] // FINE
    blocks = rgba.reshape(h, FINE, w, FINE, 4).astype(float)
    alpha = blocks[..., 3:]
    total = alpha.sum((1, 3))
    color = (blocks[..., :3] * alpha).sum((1, 3)) / np.maximum(total, 1)
    color[total[..., 0] == 0] = INK
    return np.dstack([color, total / FINE**2]).round().astype("uint8")


def fit(icon, side):
    """As large as the square allows. Block icons keep whole blocks."""
    if icon.width <= 13:
        return icon.resize((icon.width * (side // icon.width), icon.height * (side // icon.width)), Image.NEAREST)
    scale = side / max(icon.size)
    size = tuple(max(1, round(n * scale)) for n in icon.size)
    # Premultiplied, or the clear pixels would tint the outline.
    return icon.convert("RGBa").resize(size, Image.LANCZOS).convert("RGBA")


def blocks(rows, color):
    rows = rows.split()
    image = Image.new("RGBA", (len(rows[0]), len(rows)))
    for y, row in enumerate(rows):
        assert len(row) == len(rows[0]), row
        for x, key in enumerate(row):
            if key != ".":
                paint = tuple(c * 62 // 100 for c in color) if key == "D" else PALETTE[key]
                image.putpixel((x, y), paint + (255,))
    return image


def without_magenta(image):
    """Clears the flat magenta background and takes its glow off the outline."""
    rgba = np.asarray(image.convert("RGBA")).astype(float)
    if (rgba[..., 3] < 20).mean() > 0.2:
        return rgba.astype("uint8")
    r, g, b = rgba[..., 0], rgba[..., 1], rgba[..., 2]
    # Icons hold no magenta or purple, so what there is comes from behind.
    behind = np.clip((np.minimum(r, b) - g) / 255, 0, 1)
    behind[behind < 0.12] = 0
    alpha = np.where(behind > 0.85, 0, 1 - behind)
    seen = np.maximum(alpha, 0.05)[..., None]
    color = np.clip((rgba[..., :3] - (1 - alpha)[..., None] * [255, 0, 255]) / seen, 0, 255)
    return np.dstack([color, alpha * 255]).round().astype("uint8")


def trimmed(rgba, name):
    solid = rgba[..., 3] > 90
    # Specks are noise.
    labels, _ = ndimage.label(solid, np.ones((3, 3)))
    size = np.bincount(labels.ravel())
    size[0] = 0
    if size.max() < 400:
        raise SystemExit(f"FAILED {name}: nothing drawn there")
    keep = ndimage.binary_dilation((size >= 40)[labels], iterations=2)
    rgba = np.where(keep[..., None], rgba, 0).astype("uint8")
    ys, xs = np.nonzero(rgba[..., 3] > 20)
    return Image.fromarray(rgba[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1])


def drawn_icons():
    icons = {}
    for sheet, names in SHEETS.items():
        path = DRAWINGS / f"{sheet}.png"
        if not path.exists():
            continue
        rgba = without_magenta(Image.open(path))
        height, width = rgba.shape[:2]
        solid = rgba[..., 3] > 90
        labels, count = ndimage.label(solid, np.ones((3, 3)))
        # A loose part belongs to the cell its middle is in.
        middles = ndimage.center_of_mass(solid, labels, np.arange(1, count + 1))
        cells = [-1] + [min(int(y * 3 / height), 2) * 3 + min(int(x * 3 / width), 2) for y, x in middles]
        owner = np.array(cells)[labels]
        # The soft edge goes with the nearest part.
        near = ndimage.distance_transform_edt(~solid, return_distances=False, return_indices=True)
        owner = owner[tuple(near)]
        for cell, name in enumerate(names):
            icons[name] = trimmed(np.where((owner == cell)[..., None], rgba, 0).astype("uint8"), name)
    for name in [*BADGES, *TAGS]:
        path = DRAWINGS / f"{name}.png"
        if path.exists():
            icons[name] = trimmed(without_magenta(Image.open(path)), name)
    return icons


def preview(pictures):
    """Large, then as big as in the game, on the green of the map."""
    page = Image.new("RGBA", (9 * 160, 2 * 250), (124, 190, 92, 255))
    for i, (name, picture) in enumerate(pictures.items()):
        x, y = i % 9 * 160 + 5, i // 9 * 250 + 5
        height = 174 if name in BADGES else 114
        for size, top in ((height, 0), (height * 54 // 174, 185)):
            small = picture.convert("RGBa").resize((picture.width * size // picture.height, size), Image.BOX)
            page.alpha_composite(small.convert("RGBA"), (x, y + top))
    path = ROOT / "target/places.png"
    path.parent.mkdir(exist_ok=True)
    page.convert("RGB").save(path)


def main():
    TARGET.mkdir(parents=True, exist_ok=True)
    icons = drawn_icons()
    pictures = {}
    for kind, (color, rows) in BADGES.items():
        icon = icons.get(kind) or blocks(rows, color)
        pictures[kind] = plate(pin(), color, icon, (12.5, 12.5), PIN_ICON)
    for name, (color, rows) in TAGS.items():
        icon = icons.get(name) or blocks(rows, color)
        pictures[name] = plate(disc(), color, icon, (9.5, 9.5), TAG_ICON)
    for name, picture in pictures.items():
        picture.save(TARGET / f"{name}.png", optimize=True)
    preview(pictures)
    missing = [name for name in pictures if name not in icons]
    print(f"{len(pictures)} badges: look at target/places.png")
    if missing:
        print(f"  not drawn yet, block icons stand in: {', '.join(missing)}")


if __name__ == "__main__":
    main()
