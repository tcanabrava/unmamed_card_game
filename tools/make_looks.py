#!/usr/bin/env python3
"""Turns drawings of the student into looks the game can recolour.

    python3 tools/make_looks.py             # every drawing in art/student
    python3 tools/make_looks.py suit-curls  # only these
    python3 tools/make_looks.py feminine-suit-curls
    python3 tools/make_looks.py --original  # the first student and the references

Needs Pillow, NumPy and SciPy. GARMENTS.md explains how to make the drawings.

A drawing uses key colours: green hair, magenta skin, yellow clothes, cyan
background. For each one this writes assets/battle/looks/<garment>-<hair>/ with
the pictures, look.json, and "tones" pictures: red, green and blue say how
light the skin, the hair and the cloth are at that pixel (0 = not that part).
The game paints the chosen colours from the tones.
It also writes a preview per look to target/looks/.
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

import make_pawns

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
DRAWINGS = ROOT / "art/student"
LOOKS = ASSETS / "battle/looks"
PREVIEWS = ROOT / "target/looks"
ORIGINAL = "hoodie-messy"
CATALOG = json.loads((LOOKS / "looks.json").read_text())

POSES = ["ready", "reach", "drink", "throw", "shout", "guard", "hurt", "cheer", "defeat"]
# Source bounds and the middle between the feet, as in battle_poses/frames.rs.
FRAMES = [
    [38, 5, 383, 367, 198], [457, 5, 781, 367, 623], [885, 5, 1201, 367, 1043],
    [40, 409, 386, 782, 208], [454, 411, 824, 782, 623], [881, 437, 1215, 782, 1050],
    [29, 830, 390, 1217, 225], [456, 819, 794, 1217, 628], [867, 900, 1202, 1216, 1035],
]
TIRED = [116, 100, 1069, 1179, 558]
# Where the first student's hair is: boots, cup and hair share one brown there.
HAIR = [
    [160, 5, 300, 105], [580, 5, 722, 110], [995, 5, 1135, 92],
    [140, 415, 262, 520], [575, 425, 715, 525], [1000, 455, 1145, 530],
    [70, 838, 188, 950], [535, 838, 650, 945], [1010, 915, 1145, 1035],
]
TIRED_HAIR = [600, 100, 985, 370]
# Everything the student wears below this share of the figure is boots.
BOOTS = 0.72
CELL = 440
GAP = 8


def hsv(rgb):
    out = np.asarray(Image.fromarray(rgb).convert("HSV")).astype(float)
    return out[..., 0] * 360 / 255, out[..., 1] / 255, out[..., 2] / 255


def tones(rgb, parts):
    """Lightness inside each part: 160 is its usual shade, 255 its highlights."""
    value = rgb.astype(float) @ [0.30, 0.59, 0.11]
    out = np.zeros(rgb.shape, "uint8")
    for channel, part in enumerate(parts):
        if part.sum() < 50:
            continue
        usual = np.median(value[part])
        bright = max(np.percentile(value[part], 99), usual + 12)
        tone = np.interp(value[part], [0, usual, bright], [1, 160, 255])
        out[..., channel][part] = tone.round()
    return out


def original_parts(rgba, frames, hair_boxes):
    """Tells the first student's skin, hair and cloth apart by colour and place."""
    h, s, v = hsv(rgba[..., :3])
    solid = rgba[..., 3] > 90
    body = np.zeros(solid.shape, bool)
    head = np.zeros(solid.shape, bool)
    for l, t, r, b, _ in frames:
        body[t : int(t + (b - t) * BOOTS), l:r] = True
    for l, t, r, b in hair_boxes:
        head[t:b, l:r] = True
    # Measured: hair is hue 15-27 and strong, its cup-brown twin sits lower,
    # folds in the cloth are hue 27 up and nearly pure.
    solid = solid & body
    cloth = solid & (v > 0.25) & (((h >= 36) & (h < 62) & (s > 0.6)) | ((h >= 27) & (h < 36) & (s > 0.88)))
    strong = np.where(v > 0.5, s > 0.75, s > 0.6)
    hair = solid & head & ~cloth & (h > np.where(v > 0.5, 13, 3)) & (h < 31) & strong & (v > 0.12)
    light = solid & ~cloth & ~hair & (h > 8) & (h < 36) & (s > 0.28) & (s <= 0.75)
    skin = light & (v > 0.72)
    # Specks in the hair, on the cup and on the books are not skin.
    skin, specks = split_by_size(skin, 0.0003 * solid.size / len(frames))
    in_hair = ndimage.uniform_filter(hair.astype(float), 11) > 0.35
    hair |= specks & in_hair
    # Folds, eye bags and the lines of an ear lie against the skin.
    near = ndimage.binary_dilation(skin, iterations=3)
    skin |= light & near & (v > 0.5) & (h > 12) & (s > 0.4)
    _, islets = split_by_size(hair, 0.0004 * solid.size / len(frames))
    islets &= ndimage.uniform_filter(skin.astype(float), 15) > 0.3
    return (skin | islets) & ~cloth, hair & ~islets, cloth


def split_by_size(mask, least):
    """The big connected pieces, and the small ones."""
    labels, count = ndimage.label(mask, np.ones((3, 3)))
    big = (np.bincount(labels.ravel(), minlength=count + 1) >= least)[labels]
    return mask & big, mask & ~big


def keyed_parts(rgb, solid, frames):
    h, s, v = hsv(rgb)
    boots = np.zeros(solid.shape, bool)
    for l, t, r, b, _ in frames:
        boots[int(t + (b - t) * 0.8) : b, l:r] = True
    lit = solid & (v > 0.12)
    skin = lit & (h > 285) & (h < 338) & (s > 0.35)
    hair = lit & (h > 85) & (h < 150) & (s > 0.35)
    cloth = lit & ~boots & (h > 38) & (h < 70) & (s > 0.5)
    # Deep folds shade into ochre. Follow them from yellow fabric, keeping
    # similarly coloured coffee and leather outside the mask.
    fabric, _ = split_by_size(cloth, 0.0004 * solid.size / len(frames))
    gold = lit & ~boots & (h > 24) & (h < 70) & (s > 0.4)
    cloth |= ndimage.binary_propagation(fabric, mask=gold)
    # As in the original, a fleck of green inside an ear belongs to skin.
    _, flecks = split_by_size(hair, 0.0004 * solid.size / len(frames))
    ear = flecks & (ndimage.uniform_filter(skin.astype(float), 21) > 0.3)
    skin |= ear
    hair &= ~ear
    return skin, hair, cloth


def without_background(image):
    rgba = np.asarray(image.convert("RGBA")).copy()
    if (rgba[..., 3] < 20).mean() < 0.2:
        h, s, v = hsv(rgba[..., :3])
        cyan = (h > 165) & (h < 195) & (s > 0.55) & (v > 0.75)
        # The soft edge between the outline and the background goes, too.
        edge = ndimage.binary_dilation(cyan, iterations=2) & (h > 150) & (h < 210) & (s > 0.4)
        rgba[..., 3] = np.where(cyan | edge, 0, 255)
    rgba[..., 3] = np.where(rgba[..., 3] > 90, 255, 0)
    # Specks are noise. The real figure is one big outline.
    labels, count = ndimage.label(rgba[..., 3] > 0, np.ones((3, 3)))
    size = np.bincount(labels.ravel())
    rgba[(size < 40)[labels]] = 0
    return rgba


def figure(rgba, owner, cell):
    """Bounds and the middle between the feet of the figure in one cell."""
    ys, xs = np.nonzero(owner == cell)
    if len(ys) < 2000:
        return None
    l, t, r, b = xs.min(), ys.min(), xs.max() + 1, ys.max() + 1
    feet = xs[ys > b - (b - t) * 0.08]
    return int(l), int(t), int(r), int(b), int((feet.min() + feet.max()) // 2)


def stand(rgba, box, scale, keep):
    """One figure cut out and scaled; `keep` marks its own pixels."""
    l, t, r, b, pivot = box
    art = rgba[t:b, l:r].copy()
    art[~keep[t:b, l:r]] = 0
    size = max(1, round((r - l) * scale)), max(1, round((b - t) * scale))
    return Image.fromarray(art).resize(size, Image.NEAREST if scale >= 1 else Image.BOX), round((pivot - l) * scale)


def lay_out(rgba, name):
    """Puts nine figures on an even sheet, at the first student's size."""
    height, width = rgba.shape[:2]
    labels, count = ndimage.label(rgba[..., 3] > 0, np.ones((3, 3)))
    # A splash or a sheet of paper belongs to the cell its middle is in.
    middles = ndimage.center_of_mass(rgba[..., 3] > 0, labels, np.arange(1, count + 1))
    cells = [-1] + [min(int(y * 3 / height), 2) * 3 + min(int(x * 3 / width), 2) for y, x in middles]
    owner = np.array(cells)[labels]
    boxes = [figure(rgba, owner, cell) for cell in range(9)]
    missing = [POSES[i] for i, box in enumerate(boxes) if box is None]
    if missing:
        raise ValueError(f"{name}: no separate figure for {', '.join(missing)}. The poses must not touch.")
    # One size for all nine, or the student would grow and shrink.
    scale = float(np.median([(f[3] - f[1]) / (b[3] - b[1]) for f, b in zip(FRAMES, boxes)]))
    figures = [stand(rgba, box, scale, owner == i) for i, box in enumerate(boxes)]
    cell = max(CELL, max(max(art.size) for art, _ in figures) + 2 * GAP)
    sheet = Image.new("RGBA", (cell * 3, cell * 3))
    frames = []
    for i, (art, pivot) in enumerate(figures):
        l = (i % 3) * cell + (cell - art.width) // 2
        t = (i // 3 + 1) * cell - GAP - art.height
        sheet.paste(art, (l, t))
        frames.append([l, t, l + art.width, t + art.height, l + pivot])
    for i, (new, old) in enumerate(zip(frames, FRAMES)):
        ratio = (new[3] - new[1]) / (old[3] - old[1])
        if not 0.8 < ratio < 1.25:
            print(f"  look at '{POSES[i]}': it is {ratio:.0%} of the usual height")
    return np.asarray(sheet), frames


def paint(rgba, tone, colours):
    """What the game does with the tones; keep in step with student_art.rs."""
    out = rgba.copy()
    for channel, ramp in enumerate(colours):
        here = tone[..., channel] > 0
        stops = np.array([[14, 10, 24]] + [[int(c[i : i + 2], 16) for i in (1, 3, 5)] for c in ramp])
        for i in range(3):
            out[..., i][here] = np.interp(tone[..., channel][here], [0, 80, 160, 255], stops[:, i])
    return out


def save(path, array):
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(array).save(path)


def opaque(tone):
    return np.dstack([tone, np.full(tone.shape[:2], 255, "uint8")])


def write_look(name, sheet, frames, parts, tired=None, copy=True):
    folder = LOOKS / name
    look = {"frames": frames}

    def picture(key, rgba, parts, path=None):
        tone = tones(rgba[..., :3], parts)
        if path is None:
            path = f"battle/looks/{name}/{key}.png"
            save(ASSETS / path, rgba)
        save(folder / f"{key}-tones.png", opaque(tone))
        look[key] = {"picture": path, "tones": f"battle/looks/{name}/{key}-tones.png"}
        return tone

    tone = picture("poses", sheet, parts, None if copy else "battle/characters/student-poses.png")
    if tired:
        rgba, box, parts = tired
        picture("tired", rgba, parts, None if copy else "battle/characters/student-exhausted.png")
        look["tired"]["frame"] = box

    # The piece on the map: the ready pose, cut out like everybody else's.
    l, t, r, b, _ = frames[0]
    ready, shade = sheet[t:b, l:r].copy(), tone[t:b, l:r].copy()
    piece, tone_piece = make_pawns.cut_with_tones(Image.fromarray(ready), shade)
    save(folder / "pawn.png", np.asarray(piece))
    save(folder / "pawn-tones.png", opaque(tone_piece))
    look["pawn"] = {k: f"battle/looks/{name}/{f}" for k, f in [("picture", "pawn.png"), ("tones", "pawn-tones.png")]}
    text = json.dumps(look, indent=2)
    (folder / "look.json").write_text(text + "\n")
    preview(name, sheet, tone, frames)


def preview(name, sheet, tone, frames):
    """Four colourings, one above the other, on a middle grey."""
    c = CATALOG
    small = tuple(n * 800 // sheet.shape[1] for n in (sheet.shape[1], sheet.shape[0]))
    sheet, tone = (np.asarray(Image.fromarray(a).resize(small, Image.NEAREST)) for a in (sheet, tone))
    rows = []
    for i in range(4):
        colours = [c[k][(i * step + first) % len(c[k])]["ramp"] for k, step, first in
                   (("skin", 2, 0), ("hair_colors", 3, 0), ("garment_colors", 3, 0))]
        rows.append(paint(sheet, tone, colours))
    wide = Image.new("RGBA", (sheet.shape[1] * 2, sheet.shape[0] * 2), (120, 124, 134, 255))
    for i, row in enumerate(rows):
        wide.alpha_composite(Image.fromarray(row), ((i % 2) * sheet.shape[1], (i // 2) * sheet.shape[0]))
    PREVIEWS.mkdir(parents=True, exist_ok=True)
    wide.convert("RGB").save(PREVIEWS / f"{name}.png")
    print(f"{name}: look at target/looks/{name}.png")


def reference(rgba, parts, path):
    """The first student in key colours, for the image generator to follow."""
    tone = tones(rgba[..., :3], parts)
    keys = [["#7a0a7a", "#ff28ff", "#ff9cff"], ["#0a6a14", "#1ee632", "#96ff96"], ["#a87400", "#ffd21e", "#ffee8c"]]
    out = paint(rgba, tone, keys)
    out[rgba[..., 3] <= 90] = [0, 255, 255, 255]
    out[..., 3] = 255
    save(path, out)


def make_original():
    read = lambda name: np.asarray(Image.open(ASSETS / f"battle/characters/{name}.png").convert("RGBA"))
    poses, tired = read("student-poses"), read("student-exhausted")
    parts = original_parts(poses, FRAMES, HAIR)
    tired_parts = original_parts(tired, [TIRED], [TIRED_HAIR])
    reference(poses, parts, DRAWINGS / "reference.png")
    reference(tired, tired_parts, DRAWINGS / "reference-tired.png")
    write_look(ORIGINAL, poses, FRAMES, parts, (tired, TIRED, tired_parts), copy=False)


def make_look(name):
    # The first body has no prefix: it was there before there was a choice.
    body, _, rest = name.partition("-")
    garment, _, hair = (rest if body in CATALOG["bodies"][1:] else name).partition("-")
    if garment not in CATALOG["garments"] or hair not in CATALOG["hairs"]:
        raise ValueError(
            f"{name}: the file must be named <garment>-<hair>.png or "
            f"{CATALOG['bodies'][1]}-<garment>-<hair>.png, with a garment of "
            f"{', '.join(CATALOG['garments'])} and a hair of {', '.join(CATALOG['hairs'])}"
        )
    if name == ORIGINAL:
        raise ValueError(f"{name} is the first student, made with --original")
    sheet, frames = lay_out(without_background(Image.open(DRAWINGS / f"{name}.png")), name)
    parts = keyed_parts(sheet[..., :3], sheet[..., 3] > 0, frames)
    solid = (sheet[..., 3] > 0).sum()
    for part, least, what in zip(parts, (0.03, 0.02, 0.08), ("magenta skin", "green hair", "yellow clothes")):
        if part.sum() < least * solid:
            print(f"  {name}: hardly any {what}; that part will not change colour")
    tired = None
    path = DRAWINGS / f"{name}-tired.png"
    if path.exists():
        rgba = without_background(Image.open(path))
        box = figure(rgba, np.where(rgba[..., 3] > 0, 0, -1), 0)
        if box is None:
            raise ValueError(f"{name}-tired: no figure found")
        l, t, r, b, pivot = box
        rgba = rgba[t:b, l:r]
        box = [0, 0, r - l, b - t, pivot - l]
        tired = rgba, box, keyed_parts(rgba[..., :3], rgba[..., 3] > 0, [box])
    else:
        print(f"  {name}: no {path.name}; the ready pose stands in when the student is nearly beaten")
    write_look(name, sheet, frames, parts, tired)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*", metavar="[body-]garment-hair")
    parser.add_argument("--original", action="store_true")
    args = parser.parse_args()
    if args.original:
        make_original()
    names = args.names or ([] if args.original else sorted(
        p.stem for p in DRAWINGS.glob("*.png") if not p.stem.startswith("reference") and not p.stem.endswith("-tired")
    ))
    if not names and not args.original:
        print(f"No drawings in {DRAWINGS.relative_to(ROOT)}. GARMENTS.md says how to make them.")
    failed = False
    for name in names:
        try:
            make_look(name)
        except (ValueError, FileNotFoundError) as error:
            failed = True
            print(f"FAILED {error}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
