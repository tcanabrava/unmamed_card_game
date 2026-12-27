# Drawing the feminine body type

This file is written for an image-generating AI, or for the agent that runs
one. Follow it from top to bottom. No game code has to change: the choice
"Body type" appears in the game as soon as the first look is in place.

The player chooses a body type and, separately, a sex. Neither changes the
rules, and neither says anything about the other. So draw **a body, not a
stereotype**: the same student, with the same attitude and the same clothes.

## What is needed

The student has 16 looks: 4 garments with 4 hairstyles. All 16 exist with a
masculine body. Each needs a twin with a feminine body, two pictures each:

| Make this file | By editing this one |
|---|---|
| `art/student/feminine-hoodie-messy.png` | `art/student/reference.png` |
| `art/student/feminine-hoodie-messy-tired.png` | `art/student/reference-tired.png` |
| `art/student/feminine-<garment>-<hair>.png` | `art/student/<garment>-<hair>.png` |
| `art/student/feminine-<garment>-<hair>-tired.png` | `art/student/<garment>-<hair>-tired.png` |

- Garments: `hoodie`, `suit`, `coat`, `sweater`
- Hair: `messy`, `neat`, `curls`, `long`

**Always edit the existing picture (image to image).** It already has the
right clothes, hair, poses, places and colours. Only the body changes.

Work in this order:

1. `feminine-hoodie-messy`. This is the **model sheet**: every other picture
   copies its face and body. Repeat it until it is good.
2. `feminine-hoodie-messy-tired`
3. `feminine-hoodie-neat`, `-curls`, `-long`
4. `feminine-suit-messy`, `feminine-coat-messy`, `feminine-sweater-messy`
5. All others. The game offers whatever exists.

## Prompt for the model sheet

Input: `art/student/reference.png`.

```text
Edit the reference image. It shows the same university student in nine poses. Redraw the student with a FEMININE BODY TYPE. Change nothing else.

THE BODY: an adult in their early twenties with an ordinary, healthy build and the same height as in the reference. Slightly narrower shoulders, a slimmer neck and wrists, a visible waist, somewhat wider hips and thighs, a modest bust under loose, thick clothes. Legs and boots of the same length. Smaller hands. No exaggeration, no pin-up pose, no bare skin except face, ears, neck and hands.

THE FACE: a softer jaw and chin, slightly fuller lips, slightly larger eyes. No make-up, no jewellery, no long eyelashes. The same determined, cheeky expression as in the reference, pose by pose.

THE CLOTHES: the same yellow hoodie with white drawstrings and the same blue jeans with rolled cuffs and brown boots, all fitted to this body: the hoodie drapes over the bust and gathers a little at the waist. Keep it loose and practical.

KEEP EXACTLY: the 3 by 3 layout, all nine poses, their positions and their sizes. The hairstyle. The teal backpack with books, the paper coffee cup, the stack of papers, the blue folder. The student always faces RIGHT.

THE NINE POSES, left to right, top to bottom: 1 holding out a coffee cup; 2 pulling the cup closer; 3 drinking with closed eyes; 4 throwing a stack of papers; 5 shouting with an open hand stretched out; 6 crouching behind a blue folder; 7 knocked back, coffee splashing; 8 cheering with one fist up; 9 kneeling, defeated, head down over the backpack.

COLOUR RULES, very important: these are flat key colours that software will replace later. ALL skin is bright magenta #FF28FF with darker and lighter magenta shading. This includes the lips. ALL hair is bright green #1EE632 with darker and lighter green shading. The main cloth of the garment is golden yellow #FFD21E with darker and lighter yellow shading. The background is perfectly flat cyan #00FFFF. Do not use magenta, green or cyan for anything else. Do not use natural skin or hair colours.

STYLE: crisp 16-bit pixel art, chunky pixels, thick near-black outline around the whole figure and between skin, hair and cloth, cel shading in three steps, no soft edges, no blur, no glow, no drop shadow, no ground.

LAYOUT: square image, nine separate full-body figures, clear cyan space between them. No figure, hair, coat or prop touches another figure or the edge of the image. The same face, body, hairstyle and garment in all nine poses.

No text, no letters, no logos, no watermark, no frames, no grid lines.
```

## Prompt for every other sheet

Inputs, in this order:

1. the existing sheet of the same look, for example `art/student/suit-curls.png`
2. the finished model sheet, `art/student/feminine-hoodie-messy.png`

Replace `{FIT}` with the line for the garment from the table below.

```text
Edit the FIRST image. It shows a university student in nine poses. Give the student the body and the face of the student in the SECOND image, pose by pose. Take only body and face from the second image, not its clothes or hair.

KEEP EXACTLY from the first image: the clothing design, the hairstyle, the 3 by 3 layout, all nine poses, their positions and sizes, the teal backpack with books, the blue jeans with rolled cuffs, the brown boots, the paper coffee cup, the stack of papers, the blue folder. The student always faces RIGHT.

FIT OF THE CLOTHES: {FIT}

THE BODY: an adult in their early twenties with an ordinary build: slightly narrower shoulders, a visible waist, somewhat wider hips, a modest bust under the clothes. No exaggeration, no make-up, no jewellery, no bare skin except face, ears, neck and hands.

COLOUR RULES, very important: these are flat key colours that software will replace later. ALL skin, lips included, is bright magenta #FF28FF with darker and lighter magenta shading. ALL hair is bright green #1EE632 with darker and lighter green shading. The main cloth of the garment is golden yellow #FFD21E with darker and lighter yellow shading. The background is perfectly flat cyan #00FFFF. Do not use magenta, green or cyan for anything else. Do not use natural skin or hair colours.

STYLE: crisp 16-bit pixel art, chunky pixels, thick near-black outline around the whole figure and between skin, hair and cloth, cel shading in three steps, no soft edges, no blur, no glow, no drop shadow, no ground.

LAYOUT: square image, nine separate full-body figures, clear cyan space between them. Nothing touches another figure or the edge of the image. The same face, body, hairstyle and garment in all nine poses.

No text, no letters, no logos, no watermark, no frames, no grid lines.
```

## Prompt for every tired picture

Inputs, in this order:

1. the existing tired picture of the same look, for example
   `art/student/suit-curls-tired.png` (for `hoodie-messy`: `reference-tired.png`)
2. the finished feminine sheet of the **same look**, for example
   `art/student/feminine-suit-curls.png`

```text
Edit the FIRST image. It shows one exhausted university student. Give the student the body and the face of the student in the SECOND image. The clothes and the hair must match the second image, too, a little worse for wear: creased cloth, a few loose strands.

KEEP EXACTLY from the first image: the pose, position and size of the figure. The exhausted expression with bags under the eyes, open mouth and one drop of sweat, one hand on the knee, the other holding a paper coffee cup, the teal backpack with books, the blue jeans with rolled cuffs, the brown boots. The student faces RIGHT.

COLOUR RULES, very important: these are flat key colours that software will replace later. ALL skin, lips included, is bright magenta #FF28FF with darker and lighter magenta shading. ALL hair is bright green #1EE632 with darker and lighter green shading. The main cloth of the garment is golden yellow #FFD21E with darker and lighter yellow shading. The background is perfectly flat cyan #00FFFF. Do not use magenta, green or cyan for anything else. Do not use natural skin or hair colours.

STYLE: crisp 16-bit pixel art, chunky pixels, thick near-black outline around the whole figure and between skin, hair and cloth, cel shading in three steps, no soft edges, no blur, no glow, no drop shadow, no ground.

Square image, one full-body figure that does not touch the edges. No text, no letters, no logos, no watermark, no frame.
```

## `{FIT}`

| Garment | Description to paste |
|---|---|
| `hoodie` | `the same loose yellow hoodie with white drawstrings, draped over the bust and gathered a little at the waist` |
| `suit` | `the same second-hand golden yellow jacket, still one size too big, with padded shoulders that stick out past the student's own and sleeves slightly too long. One button closed at the waist, so the jacket follows the hips a little. White shirt with an open collar that shows no more than the neck, loose dark red tie, blue jeans. No skirt` |
| `coat` | `the same puffy golden yellow winter jacket, zipped up, hip length, with thick horizontal padding, drawn in slightly at the waist, dark grey cuffs and the chunky dark red scarf. The padding hides most of the figure` |
| `sweater` | `the same thick golden yellow college sweater with two white stripes on each upper arm and the plain white shield patch on the chest, loose over the bust, the ribbed hem resting on the hips, a white shirt collar at the neck` |

## Before you save a picture

Check each one, and generate it again if any answer is no:

- Are there exactly nine figures, each in the right place, all facing right?
- Is it the same person as in the model sheet, nine times?
- Is it as tall as in the picture you edited?
- Are the garment and the hairstyle those of the picture you edited?
- Is every face, lip, ear, neck and hand magenta, all hair green, the garment yellow?
- Is there cyan all around every figure?

Save as PNG, square, at least 1254 × 1254, under the exact name. Do not
resize, blur or compress the pictures (no JPEG). Do not change the existing
pictures without `feminine-` in their name.

## Put them in the game

From the project folder (needs Python with Pillow, NumPy and SciPy):

```sh
python3 tools/make_looks.py feminine-suit-curls   # or without a name, for all
cargo test --release -p ht_gui student_look
cargo run --release      # New Game, "Who are you?"
```

The first command writes `assets/battle/looks/feminine-suit-curls/`; do not
edit that folder by hand. Then open `target/looks/feminine-suit-curls.png`: it
shows the look in four colourings. Skin, hair and cloth must have changed
everywhere, and nothing else. [GARMENTS.md](GARMENTS.md) lists what to do about
error messages.
